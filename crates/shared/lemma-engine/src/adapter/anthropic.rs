use std::mem;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::adapter::sse::{self, SseEvent, SseParser};
use crate::model::{self, ContentBlock, Message, ModelError, ModelRequest, StopReason, StreamEvent, Usage};

const MAX_TOKENS: u32 = 8192;

pub(crate) fn body(req: &ModelRequest) -> Value {
    let mut body = json!({
        "model": req.model,
        "max_tokens": MAX_TOKENS,
        "messages": req.messages.iter().map(message).collect::<Vec<_>>(),
        "stream": true,
    });
    if let Some(prompt) = &req.system_prompt {
        body["system"] = json!(prompt);
    }
    if !req.tools.is_empty() {
        body["tools"] = req
            .tools
            .iter()
            .map(|t| json!({ "name": t.name, "description": t.description, "input_schema": t.parameters }))
            .collect();
    }
    body
}

fn message(message: &Message) -> Value {
    match message {
        Message::User { content } => json!({ "role": "user", "content": model::text_of(content) }),
        Message::Assistant { content, .. } if content.iter().all(|b| matches!(b, ContentBlock::Text(_))) => {
            json!({ "role": "assistant", "content": model::text_of(content) })
        }
        Message::Assistant { content, .. } => {
            let blocks: Vec<Value> = content.iter().filter_map(block).collect();
            json!({ "role": "assistant", "content": blocks })
        }
        Message::ToolResult { tool_call_id, content, is_error, .. } => json!({
            "role": "user",
            "content": [{
                "type": "tool_result",
                "tool_use_id": tool_call_id,
                "content": model::text_of(content),
                "is_error": is_error,
            }],
        }),
    }
}

fn block(block: &ContentBlock) -> Option<Value> {
    match block {
        ContentBlock::Text(t) => Some(json!({ "type": "text", "text": t.text })),
        ContentBlock::Thinking(t) => t
            .signature
            .as_ref()
            .map(|signature| json!({ "type": "thinking", "thinking": t.thinking, "signature": signature })),
        ContentBlock::ToolCall(c) => {
            Some(json!({ "type": "tool_use", "id": c.id, "name": c.name, "input": c.arguments }))
        }
    }
}

#[derive(Default)]
pub(crate) struct Parser {
    input: Option<i64>,
    output: Option<i64>,
    stop: StopReason,
    block: Block,
}

#[derive(Default)]
enum Block {
    #[default]
    None,
    Text,
    Thinking,
    Tool {
        id: String,
        name: String,
        args: String,
    },
}

impl SseParser for Parser {
    fn parse_line(&mut self, data: &str) -> Result<Vec<SseEvent>, ModelError> {
        let event: Event = serde_json::from_str(data).map_err(|e| ModelError::new(format!("bad event: {e}")))?;
        let output = match event.kind.as_str() {
            "content_block_start" => event.content_block.and_then(|start| self.block_start(start)),
            "content_block_delta" => event.delta.and_then(|delta| self.block_delta(delta)),
            "content_block_stop" => self.block_stop(),
            "message_start" => {
                self.merge(event.message.and_then(|m| m.usage));
                None
            }
            "message_delta" => {
                if let Some(reason) = event.delta.and_then(|d| d.stop_reason) {
                    self.stop = match reason.as_str() {
                        "max_tokens" => StopReason::Length,
                        "tool_use" => StopReason::ToolUse,
                        _ => StopReason::Stop,
                    };
                }
                self.merge(event.usage);
                None
            }
            "message_stop" => Some(StreamEvent::Done { stop_reason: self.stop, usage: self.usage() }.into()),
            "error" => {
                let message = event.error.map(|e| e.message).unwrap_or_default();
                return Err(ModelError::new(format!("anthropic error: {message}")));
            }
            _ => None,
        };
        Ok(output.into_iter().collect())
    }

    fn finish(&mut self) -> Vec<SseEvent> {
        vec![StreamEvent::Done { stop_reason: StopReason::Stop, usage: self.usage() }.into()]
    }
}

impl Parser {
    fn usage(&self) -> Option<Usage> {
        (self.input.is_some() || self.output.is_some())
            .then(|| Usage { input: self.input.unwrap_or(0), output: self.output.unwrap_or(0) })
    }

    fn merge(&mut self, usage: Option<RawUsage>) {
        let Some(usage) = usage else {
            return;
        };
        self.input = usage.input_tokens.or(self.input);
        self.output = usage.output_tokens.or(self.output);
    }

    fn block_start(&mut self, start: ContentBlockStart) -> Option<SseEvent> {
        let (block, event) = match start.kind.as_str() {
            "text" => (Block::Text, StreamEvent::TextStart),
            "thinking" => (Block::Thinking, StreamEvent::ThinkingStart),
            "tool_use" => {
                let (id, name) = (start.id.unwrap_or_default(), start.name.unwrap_or_default());
                let block = Block::Tool { id: id.clone(), name: name.clone(), args: String::new() };
                (block, StreamEvent::ToolCallStart { id, name })
            }
            _ => return None,
        };
        self.block = block;
        Some(event.into())
    }

    fn block_delta(&mut self, delta: Delta) -> Option<SseEvent> {
        match delta.kind.as_deref()? {
            "text_delta" => delta.text.filter(|t| !t.is_empty()).map(|delta| StreamEvent::TextDelta { delta }.into()),
            "thinking_delta" => {
                delta.thinking.filter(|t| !t.is_empty()).map(|delta| StreamEvent::ThinkingDelta { delta }.into())
            }
            "signature_delta" => delta.signature.map(SseEvent::ThinkingSignature),
            "input_json_delta" => {
                let fragment = delta.partial_json.filter(|t| !t.is_empty())?;
                let Block::Tool { args, .. } = &mut self.block else {
                    return None;
                };
                args.push_str(&fragment);
                Some(StreamEvent::ToolCallDelta { delta: fragment }.into())
            }
            _ => None,
        }
    }

    fn block_stop(&mut self) -> Option<SseEvent> {
        match mem::take(&mut self.block) {
            Block::Text => Some(StreamEvent::TextEnd.into()),
            Block::Thinking => Some(StreamEvent::ThinkingEnd { signature: None }.into()),
            Block::Tool { id, name, args } => Some(sse::tool_end(id, name, sse::arguments(args))),
            Block::None => None,
        }
    }
}

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    delta: Option<Delta>,
    content_block: Option<ContentBlockStart>,
    usage: Option<RawUsage>,
    message: Option<MessageStart>,
    error: Option<ApiError>,
}

#[derive(Deserialize)]
struct Delta {
    #[serde(rename = "type")]
    kind: Option<String>,
    text: Option<String>,
    thinking: Option<String>,
    signature: Option<String>,
    partial_json: Option<String>,
    stop_reason: Option<String>,
}

#[derive(Deserialize)]
struct ContentBlockStart {
    #[serde(rename = "type")]
    kind: String,
    id: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct RawUsage {
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
}

#[derive(Deserialize)]
struct MessageStart {
    usage: Option<RawUsage>,
}

#[derive(Deserialize)]
struct ApiError {
    message: String,
}
