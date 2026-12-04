use serde::Deserialize;
use serde_json::{Value, json};

use crate::adapter::sse::{self, SseEvent, SseParser};
use crate::model::{self, Message, ModelError, ModelRequest, StopReason, StreamEvent, Usage};

pub(crate) fn body(req: &ModelRequest) -> Value {
    let mut body = json!({ "contents": req.messages.iter().map(content).collect::<Vec<_>>() });
    if let Some(prompt) = &req.system_prompt {
        body["systemInstruction"] = json!({ "parts": [{ "text": prompt }] });
    }
    if !req.tools.is_empty() {
        let declarations: Vec<Value> = req
            .tools
            .iter()
            .map(|t| json!({ "name": t.name, "description": t.description, "parameters": t.parameters }))
            .collect();
        body["tools"] = json!([{ "functionDeclarations": declarations }]);
    }
    body
}

fn content(message: &Message) -> Value {
    match message {
        Message::User { content } => json!({ "role": "user", "parts": [{ "text": model::text_of(content) }] }),
        Message::Assistant { content, .. } => {
            let mut parts: Vec<Value> = message
                .tool_calls()
                .map(|c| json!({ "functionCall": { "name": c.name, "args": c.arguments } }))
                .collect();
            let text = model::text_of(content);
            if parts.is_empty() || !text.is_empty() {
                parts.insert(0, json!({ "text": text }));
            }
            json!({ "role": "model", "parts": parts })
        }
        Message::ToolResult { tool_name, content, .. } => {
            let text = model::text_of(content);
            let response = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "text": text }));
            json!({ "role": "user", "parts": [{ "functionResponse": { "name": tool_name, "response": response } }] })
        }
    }
}

/// Function calls get ids `call_0`, `call_1`, ... in stream order; any call turns the finish reason
/// into `ToolUse`.
#[derive(Default)]
pub(crate) struct Parser {
    usage: Option<Usage>,
    stop: StopReason,
    calls: u64,
}

impl SseParser for Parser {
    fn parse_line(&mut self, data: &str) -> Result<Vec<SseEvent>, ModelError> {
        let chunk: Chunk = serde_json::from_str(data).map_err(|e| ModelError::new(format!("bad chunk: {e}")))?;
        if let Some(u) = chunk.usage_metadata {
            self.usage =
                Some(Usage { input: u.prompt_token_count.unwrap_or(0), output: u.candidates_token_count.unwrap_or(0) });
        }
        let mut events = Vec::new();
        let candidate = chunk.candidates.into_iter().next().unwrap_or_default();
        for part in candidate.content.map(|c| c.parts).unwrap_or_default() {
            self.part(part, &mut events);
        }
        if let Some(reason) = candidate.finish_reason {
            self.stop = match reason.as_str() {
                _ if self.calls > 0 => StopReason::ToolUse,
                "MAX_TOKENS" => StopReason::Length,
                _ => StopReason::Stop,
            };
        }
        Ok(events)
    }

    fn finish(&mut self) -> Vec<SseEvent> {
        vec![StreamEvent::Done { stop_reason: self.stop, usage: self.usage.take() }.into()]
    }
}

impl Parser {
    fn part(&mut self, part: Part, events: &mut Vec<SseEvent>) {
        if let Some(signature) = part.thought_signature {
            events.push(SseEvent::ThinkingSignature(signature));
        }
        let text = part.text.filter(|t| !t.is_empty());
        if part.thought {
            events.extend(text.map(|delta| StreamEvent::ThinkingDelta { delta }.into()));
        } else if let Some(call) = part.function_call {
            let id = format!("call_{}", self.calls);
            self.calls += 1;
            events.push(StreamEvent::ToolCallStart { id: id.clone(), name: call.name.clone() }.into());
            events.push(sse::tool_end(id, call.name, call.args));
        } else {
            events.extend(text.map(|delta| StreamEvent::TextDelta { delta }.into()));
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chunk {
    #[serde(default)]
    candidates: Vec<Candidate>,
    usage_metadata: Option<UsageMeta>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    content: Option<Content>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Content {
    #[serde(default)]
    parts: Vec<Part>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    text: Option<String>,
    #[serde(default)]
    thought: bool,
    thought_signature: Option<String>,
    function_call: Option<FunctionCall>,
}

#[derive(Deserialize)]
struct FunctionCall {
    name: String,
    #[serde(default)]
    args: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsageMeta {
    prompt_token_count: Option<i64>,
    candidates_token_count: Option<i64>,
}
