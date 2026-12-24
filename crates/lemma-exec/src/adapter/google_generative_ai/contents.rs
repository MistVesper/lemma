use lemma_core::{ContentBlock, Message, ThinkingReplay, ToolCallReplay};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::adapter::request;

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
        #[serde(rename = "thoughtSignature", skip_serializing_if = "Option::is_none")]
        thought_signature: Option<&'msg str>,
    },
    FunctionResponse {
        #[serde(rename = "functionResponse")]
        function_response: GeminiFunctionResponse<'msg>,
    },
}

#[derive(Serialize)]
struct GeminiFunctionCall<'msg> {
    name: &'msg str,
    args: &'msg Map<String, Value>,
}

#[derive(Serialize)]
struct GeminiFunctionResponse<'msg> {
    name: &'msg str,
    response: Map<String, Value>,
}

pub(super) fn encode(messages: &[Message]) -> Vec<GeminiContent<'_>> {
    messages
        .iter()
        .map(|m| match m {
            Message::User { content } => GeminiContent {
                role: "user",
                parts: vec![GeminiPart::Text {
                    text: request::text_of(content),
                }],
            },
            Message::Assistant { content, .. } => encode_assistant(content),
            Message::ToolResult {
                tool_name, content, ..
            } => {
                let raw = request::text_of(content);
                let response =
                    serde_json::from_str::<Map<String, Value>>(&raw).unwrap_or_else(|_| {
                        let mut map = Map::new();
                        map.insert("text".to_owned(), Value::String(raw));
                        map
                    });
                GeminiContent {
                    role: "user",
                    parts: vec![GeminiPart::FunctionResponse {
                        function_response: GeminiFunctionResponse {
                            name: tool_name,
                            response,
                        },
                    }],
                }
            }
        })
        .collect()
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
                    Some(ToolCallReplay::Gemini { thought_signature }) => {
                        Some(thought_signature.as_str())
                    }
                    _ => None,
                };
                parts.push(GeminiPart::FunctionCall {
                    function_call: GeminiFunctionCall {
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
