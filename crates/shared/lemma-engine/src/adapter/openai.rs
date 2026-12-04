use std::mem;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::adapter::sse::{self, SseEvent, SseParser};
use crate::model::{self, Message, ModelError, ModelRequest, StopReason, StreamEvent, Usage};

pub(crate) fn body(req: &ModelRequest) -> Value {
    let system = req.system_prompt.as_ref().map(|prompt| json!({ "role": "system", "content": prompt }));
    let messages: Vec<Value> = system.into_iter().chain(req.messages.iter().map(message)).collect();
    let mut body = json!({
        "model": req.model,
        "messages": messages,
        "stream": true,
        "stream_options": { "include_usage": true },
    });
    if !req.tools.is_empty() {
        body["tools"] = req
            .tools
            .iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "function": { "name": t.name, "description": t.description, "parameters": t.parameters },
                })
            })
            .collect();
    }
    body
}

fn message(message: &Message) -> Value {
    match message {
        Message::User { content } => json!({ "role": "user", "content": model::text_of(content) }),
        Message::Assistant { content, .. } => {
            let mut value = json!({ "role": "assistant", "content": model::text_of(content) });
            let calls: Vec<Value> = message
                .tool_calls()
                .map(|c| {
                    json!({
                        "id": c.id,
                        "type": "function",
                        "function": { "name": c.name, "arguments": c.arguments.to_string() },
                    })
                })
                .collect();
            if !calls.is_empty() {
                value["tool_calls"] = calls.into();
            }
            value
        }
        Message::ToolResult { tool_call_id, content, .. } => {
            json!({ "role": "tool", "tool_call_id": tool_call_id, "content": model::text_of(content) })
        }
    }
}

#[derive(Default)]
pub(crate) struct Parser {
    usage: Option<Usage>,
    stop: StopReason,
    tools: Vec<ToolAcc>,
}

#[derive(Default)]
struct ToolAcc {
    id: String,
    name: String,
    args: String,
    started: bool,
    ended: bool,
}

impl SseParser for Parser {
    fn parse_line(&mut self, data: &str) -> Result<Vec<SseEvent>, ModelError> {
        if data == "[DONE]" {
            return Ok(self.finish());
        }
        let chunk: StreamChunk = serde_json::from_str(data).map_err(|e| ModelError::new(format!("bad chunk: {e}")))?;
        if let Some(u) = chunk.usage {
            self.usage = Some(Usage { input: u.prompt_tokens, output: u.completion_tokens });
        }
        let mut events = Vec::new();
        let Some(choice) = chunk.choices.into_iter().next() else {
            return Ok(events);
        };
        if let Some(reason) = choice.finish_reason.as_deref() {
            self.stop = match reason {
                "length" => StopReason::Length,
                "tool_calls" => StopReason::ToolUse,
                _ => StopReason::Stop,
            };
            if reason == "tool_calls" {
                self.end_tools(&mut events);
            }
        }
        let Some(delta) = choice.delta else {
            return Ok(events);
        };
        if let Some(reasoning) = delta.reasoning_content.or(delta.reasoning).filter(|t| !t.is_empty()) {
            events.push(StreamEvent::ThinkingDelta { delta: reasoning }.into());
        }
        if let Some(content) = delta.content.filter(|t| !t.is_empty()) {
            events.push(StreamEvent::TextDelta { delta: content }.into());
        }
        for call in delta.tool_calls {
            self.tool_call(call, &mut events);
        }
        Ok(events)
    }

    fn finish(&mut self) -> Vec<SseEvent> {
        let stop_reason = if self.stop == StopReason::Stop && self.tools.iter().any(|t| t.started) {
            StopReason::ToolUse
        } else {
            self.stop
        };
        let mut events = Vec::new();
        self.end_tools(&mut events);
        events.push(StreamEvent::Done { stop_reason, usage: self.usage.take() }.into());
        events
    }
}

impl Parser {
    fn tool_call(&mut self, call: RawToolCall, events: &mut Vec<SseEvent>) {
        let index = call.index.unwrap_or(0);
        if self.tools.len() <= index {
            self.tools.resize_with(index + 1, ToolAcc::default);
        }
        let acc = &mut self.tools[index];
        if let Some(id) = call.id {
            acc.id = id;
        }
        let function = call.function.unwrap_or_default();
        if let Some(name) = function.name {
            acc.name = name;
        }
        if !acc.started && !acc.id.is_empty() && !acc.name.is_empty() {
            acc.started = true;
            events.push(StreamEvent::ToolCallStart { id: acc.id.clone(), name: acc.name.clone() }.into());
        }
        if let Some(fragment) = function.arguments.filter(|a| !a.is_empty()) {
            acc.args.push_str(&fragment);
            if acc.started {
                events.push(StreamEvent::ToolCallDelta { delta: fragment }.into());
            }
        }
    }

    fn end_tools(&mut self, events: &mut Vec<SseEvent>) {
        for acc in self.tools.iter_mut().filter(|acc| acc.started && !acc.ended) {
            acc.ended = true;
            let arguments = sse::arguments(mem::take(&mut acc.args));
            events.push(sse::tool_end(mem::take(&mut acc.id), mem::take(&mut acc.name), arguments));
        }
    }
}

#[derive(Deserialize)]
struct StreamChunk {
    #[serde(default)]
    choices: Vec<StreamChoice>,
    usage: Option<RawUsage>,
}

#[derive(Deserialize)]
struct StreamChoice {
    delta: Option<StreamDelta>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct StreamDelta {
    content: Option<String>,
    reasoning_content: Option<String>,
    reasoning: Option<String>,
    #[serde(default)]
    tool_calls: Vec<RawToolCall>,
}

#[derive(Deserialize)]
struct RawToolCall {
    index: Option<usize>,
    id: Option<String>,
    function: Option<RawFunction>,
}

#[derive(Default, Deserialize)]
struct RawFunction {
    name: Option<String>,
    arguments: Option<String>,
}

#[derive(Deserialize)]
struct RawUsage {
    prompt_tokens: i64,
    completion_tokens: i64,
}
