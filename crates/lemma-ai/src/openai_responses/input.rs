use std::borrow::Cow;

use lemma_core::{CapabilityKey, ContentBlock, Message, ThinkingReplay, ToolCallReplay};
use serde::Serialize;

use crate::model_request::ModelRequest;
use crate::request;

#[derive(Serialize)]
#[serde(untagged)]
pub(super) enum InputItem<'msg> {
    Message {
        role: &'static str,
        content: Cow<'msg, str>,
    },
    Reasoning {
        #[serde(rename = "type")]
        kind: &'static str,
        #[serde(skip_serializing_if = "str::is_empty")]
        id: &'msg str,
        summary: Vec<SummaryText<'msg>>,
        encrypted_content: &'msg str,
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

/// Encodes the system prompt as a leading developer message, followed by the history. A context
/// update precedes its user message, as a developer message when the model accepts those between
/// turns.
pub(super) fn encode(request: &ModelRequest) -> Vec<InputItem<'_>> {
    let context_role = if request
        .capabilities
        .contains(&CapabilityKey::InlineInstructions)
    {
        "developer"
    } else {
        "user"
    };
    let mut items = Vec::with_capacity(request.messages.len() + 2);
    if let Some(prompt) = &request.system_prompt {
        items.push(InputItem::Message {
            role: "developer",
            content: Cow::Borrowed(prompt),
        });
    }
    for message in &request.messages {
        match message {
            Message::User {
                content,
                context_update,
            } => {
                if let Some(context) = context_update {
                    items.push(InputItem::Message {
                        role: context_role,
                        content: Cow::Borrowed(context),
                    });
                }
                items.push(InputItem::Message {
                    role: "user",
                    content: Cow::Owned(request::text_of(content)),
                });
            }
            Message::Assistant { content, .. } => {
                let reasons = content.iter().any(|block| reasoning_item(block).is_some());
                items.extend(content.iter().filter_map(|block| match block {
                    ContentBlock::Thinking(_) => reasoning_item(block),
                    ContentBlock::Text(text) => {
                        (!text.text.is_empty()).then(|| InputItem::AssistantMessage {
                            kind: "message",
                            role: "assistant",
                            content: [OutputText {
                                kind: "output_text",
                                text: &text.text,
                            }],
                        })
                    }
                    ContentBlock::ToolCall(call) => Some(InputItem::FunctionCall {
                        kind: "function_call",
                        id: paired_item_id(call.replay.as_ref()).filter(|_| reasons),
                        call_id: &call.id,
                        name: &call.name,
                        arguments: request::stringify_args(&call.arguments),
                    }),
                    ContentBlock::WebSearch(_) => None,
                }));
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

/// The reasoning item of a thinking block; `None` without encrypted content, which the API
/// needs to restore an item it does not store.
fn reasoning_item(block: &ContentBlock) -> Option<InputItem<'_>> {
    let ContentBlock::Thinking(thinking) = block else {
        return None;
    };
    let Some(ThinkingReplay::OpenAiResponses {
        id,
        encrypted_content: Some(encrypted_content),
    }) = &thinking.replay
    else {
        return None;
    };
    if encrypted_content.is_empty() {
        return None;
    }
    let summary = (!thinking.thinking.is_empty()).then_some(SummaryText {
        kind: "summary_text",
        text: &thinking.thinking,
    });
    Some(InputItem::Reasoning {
        kind: "reasoning",
        id,
        summary: summary.into_iter().collect(),
        encrypted_content,
    })
}

/// The `fc_...` id of a call. The API looks up the reasoning item it was made with, so a call
/// sent without that item is identified by its `call_id` alone.
fn paired_item_id(replay: Option<&ToolCallReplay>) -> Option<&str> {
    match replay {
        Some(ToolCallReplay::OpenAiResponses { item_id }) if !item_id.is_empty() => Some(item_id),
        _ => None,
    }
}
