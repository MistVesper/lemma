use lemma_core::{ContentBlock, Message, ThinkingReplay, ToolCallReplay};
use serde::Serialize;

use crate::adapter::request;

#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum InputItem<'msg> {
    User {
        role: &'static str,
        content: String,
    },
    Reasoning {
        #[serde(rename = "type")]
        kind: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<&'msg str>,
        summary: Vec<SummaryText<'msg>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        encrypted_content: Option<&'msg str>,
    },
    AssistantMessage {
        #[serde(rename = "type")]
        kind: &'static str,
        role: &'static str,
        content: [OutputText<'msg>; 1],
    },
    FunctionCall {
        #[serde(rename = "type")]
        kind: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<&'msg str>,
        call_id: &'msg str,
        name: &'msg str,
        arguments: String,
    },
    FunctionCallOutput {
        #[serde(rename = "type")]
        kind: &'static str,
        call_id: &'msg str,
        output: String,
    },
}

#[derive(Serialize)]
pub(super) struct SummaryText<'msg> {
    #[serde(rename = "type")]
    kind: &'static str,
    text: &'msg str,
}

#[derive(Serialize)]
pub(super) struct OutputText<'msg> {
    #[serde(rename = "type")]
    kind: &'static str,
    text: &'msg str,
}

pub(super) fn encode(messages: &[Message]) -> Vec<InputItem<'_>> {
    let mut items = Vec::with_capacity(messages.len());
    for m in messages {
        match m {
            Message::User { content } => items.push(InputItem::User {
                role: "user",
                content: request::text_of(content),
            }),
            Message::Assistant { content, .. } => {
                for block in content {
                    match block {
                        ContentBlock::Thinking(t) => {
                            let Some(ThinkingReplay::OpenAiResponses {
                                id,
                                encrypted_content,
                            }) = &t.replay
                            else {
                                continue;
                            };
                            let summary = if t.thinking.is_empty() {
                                Vec::new()
                            } else {
                                vec![SummaryText {
                                    kind: "summary_text",
                                    text: &t.thinking,
                                }]
                            };
                            items.push(InputItem::Reasoning {
                                kind: "reasoning",
                                id: (!id.is_empty()).then_some(id.as_str()),
                                summary,
                                encrypted_content: encrypted_content.as_deref(),
                            });
                        }
                        ContentBlock::Text(t) if !t.text.is_empty() => {
                            items.push(InputItem::AssistantMessage {
                                kind: "message",
                                role: "assistant",
                                content: [OutputText {
                                    kind: "output_text",
                                    text: &t.text,
                                }],
                            });
                        }
                        ContentBlock::Text(_) | ContentBlock::WebSearch(_) => {}
                        ContentBlock::ToolCall(c) => {
                            let id = match &c.replay {
                                Some(ToolCallReplay::OpenAiResponses { item_id })
                                    if !item_id.is_empty() =>
                                {
                                    Some(item_id.as_str())
                                }
                                _ => None,
                            };
                            items.push(InputItem::FunctionCall {
                                kind: "function_call",
                                id,
                                call_id: &c.id,
                                name: &c.name,
                                arguments: request::stringify_args(&c.arguments),
                            });
                        }
                    }
                }
            }
            Message::ToolResult {
                tool_call_id,
                content,
                ..
            } => items.push(InputItem::FunctionCallOutput {
                kind: "function_call_output",
                call_id: tool_call_id,
                output: request::text_of(content),
            }),
        }
    }
    items
}
