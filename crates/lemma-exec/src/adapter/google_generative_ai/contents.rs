use lemma_core::{ContentBlock, Message, ThinkingReplay, ToolCallReplay};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::adapter::request;

/// Signature Gemini accepts on a function call it did not sign, such as one another model
/// made earlier in the session.
const UNSIGNED_CALL_SIGNATURE: &str = "skip_thought_signature_validator";

#[derive(Serialize)]
pub(super) struct GeminiContent<'msg> {
    role: &'static str,
    parts: Vec<GeminiPart<'msg>>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum GeminiPart<'msg> {
    Thought {
        thought: bool,
        text: &'msg str,
        #[serde(rename = "thoughtSignature")]
        thought_signature: &'msg str,
    },
    Text {
        text: String,
    },
    FunctionCall {
        #[serde(rename = "functionCall")]
        function_call: GeminiFunctionCall<'msg>,
        #[serde(rename = "thoughtSignature")]
        thought_signature: &'msg str,
    },
    FunctionResponse {
        #[serde(rename = "functionResponse")]
        function_response: GeminiFunctionResponse<'msg>,
    },
}

#[derive(Serialize)]
struct GeminiFunctionCall<'msg> {
    #[serde(skip_serializing_if = "str::is_empty")]
    id: &'msg str,
    name: &'msg str,
    args: &'msg Map<String, Value>,
}

#[derive(Serialize)]
struct GeminiFunctionResponse<'msg> {
    #[serde(skip_serializing_if = "str::is_empty")]
    id: &'msg str,
    name: &'msg str,
    response: Map<String, Value>,
}

/// Encodes the history with alternating roles: parallel tool results and the user message
/// that follows them share one `user` content. A context update is the part before the text of
/// its user message.
pub(super) fn encode(messages: &[Message]) -> Vec<GeminiContent<'_>> {
    let mut contents: Vec<GeminiContent<'_>> = Vec::with_capacity(messages.len());
    for message in messages {
        match message {
            Message::User {
                content,
                context_update,
            } => {
                if let Some(context) = context_update {
                    let text = context.clone();
                    push_user_part(&mut contents, GeminiPart::Text { text });
                }
                let text = request::text_of(content);
                push_user_part(&mut contents, GeminiPart::Text { text });
            }
            Message::Assistant { content, .. } => contents.push(encode_assistant(content)),
            Message::ToolResult {
                tool_call_id,
                tool_name,
                content,
                ..
            } => {
                let function_response = GeminiFunctionResponse {
                    id: tool_call_id,
                    name: tool_name,
                    response: response_object(content),
                };
                push_user_part(
                    &mut contents,
                    GeminiPart::FunctionResponse { function_response },
                );
            }
        }
    }
    contents
}

/// Adds `part` to the last content when that is a `user` one, and to a new one otherwise.
fn push_user_part<'msg>(contents: &mut Vec<GeminiContent<'msg>>, part: GeminiPart<'msg>) {
    match contents.last_mut() {
        Some(last) if last.role == "user" => last.parts.push(part),
        _ => contents.push(GeminiContent {
            role: "user",
            parts: vec![part],
        }),
    }
}

fn response_object(content: &[ContentBlock]) -> Map<String, Value> {
    let raw = request::text_of(content);
    serde_json::from_str(&raw)
        .unwrap_or_else(|_| Map::from_iter([("text".to_owned(), Value::String(raw))]))
}

fn encode_assistant(content: &[ContentBlock]) -> GeminiContent<'_> {
    let structured = content.iter().any(|b| match b {
        ContentBlock::Text(_) | ContentBlock::WebSearch(_) => false,
        ContentBlock::ToolCall(_) => true,
        ContentBlock::Thinking(t) => matches!(t.replay, Some(ThinkingReplay::Gemini { .. })),
    });
    if !structured {
        return GeminiContent {
            role: "model",
            parts: vec![GeminiPart::Text {
                text: request::text_of(content),
            }],
        };
    }
    let mut parts = Vec::new();
    for block in content {
        match block {
            ContentBlock::Thinking(t) => {
                if let Some(ThinkingReplay::Gemini { thought_signature }) = &t.replay {
                    parts.push(GeminiPart::Thought {
                        thought: true,
                        text: &t.thinking,
                        thought_signature,
                    });
                }
            }
            ContentBlock::Text(t) if !t.text.is_empty() => {
                parts.push(GeminiPart::Text {
                    text: t.text.clone(),
                });
            }
            ContentBlock::Text(_) | ContentBlock::WebSearch(_) => {}
            ContentBlock::ToolCall(c) => {
                let thought_signature = match &c.replay {
                    Some(ToolCallReplay::Gemini { thought_signature }) => thought_signature,
                    Some(ToolCallReplay::OpenAiResponses { .. }) | None => UNSIGNED_CALL_SIGNATURE,
                };
                parts.push(GeminiPart::FunctionCall {
                    function_call: GeminiFunctionCall {
                        id: &c.id,
                        name: &c.name,
                        args: &c.arguments,
                    },
                    thought_signature,
                });
            }
        }
    }
    GeminiContent {
        role: "model",
        parts,
    }
}
