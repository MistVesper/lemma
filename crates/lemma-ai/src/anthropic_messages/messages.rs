use std::borrow::Cow;
use std::iter;

use lemma_core::{CapabilityKey, ContentBlock, Message, ThinkingContent, ThinkingReplay};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::model_request::ModelRequest;
use crate::request;

use super::tool_use_ids::ToolUseIds;

#[derive(Serialize)]
pub(super) struct AnthropicMessage<'msg> {
    role: &'static str,
    content: AnthropicContent<'msg>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum AnthropicContent<'msg> {
    Plain(String),
    Blocks(Vec<AnthropicBlock<'msg>>),
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum AnthropicBlock<'msg> {
    Text {
        text: &'msg str,
    },
    Thinking {
        thinking: &'msg str,
        signature: &'msg str,
    },
    RedactedThinking {
        data: &'msg str,
    },
    ToolUse {
        id: Cow<'msg, str>,
        name: &'msg str,
        input: &'msg Map<String, Value>,
    },
    ToolResult {
        tool_use_id: Cow<'msg, str>,
        content: String,
        is_error: bool,
    },
}

/// Encodes the history. A model that accepts instructions between turns gets context updates as
/// `system` messages. The API takes those only between a user turn and the reply to it, and a
/// `tool_use` only right before its results, so an update waits for the next assistant message
/// or the end. Any other model gets it ahead of the text of its user message.
pub(super) fn encode(request: &ModelRequest) -> Vec<AnthropicMessage<'_>> {
    let replays_unsigned = request
        .capabilities
        .contains(&CapabilityKey::AlwaysReplayReasoning)
        && request.wire.thinking.as_deref() != Some("disabled");
    let mut ids = ToolUseIds::default();
    let mut messages = Vec::with_capacity(request.messages.len() + 1);
    let mut pending_system: Vec<&str> = Vec::new();
    for message in &request.messages {
        match message {
            Message::User {
                content,
                context_update: Some(context),
            } if !request
                .capabilities
                .contains(&CapabilityKey::InlineInstructions) =>
            {
                messages.push(AnthropicMessage {
                    role: "user",
                    content: text_blocks(iter::once(context.as_str()).chain(texts(content))),
                });
            }
            Message::User {
                content,
                context_update,
            } => {
                messages.push(AnthropicMessage {
                    role: "user",
                    content: AnthropicContent::Plain(texts(content).collect()),
                });
                pending_system.extend(context_update.as_deref());
            }
            Message::Assistant { content, .. } => {
                messages.extend(pending_system.drain(..).map(system_message));
                messages.push(AnthropicMessage {
                    role: "assistant",
                    content: encode_assistant(content, replays_unsigned, &mut ids),
                });
            }
            Message::ToolResult {
                tool_call_id,
                content,
                is_error,
                ..
            } => messages.push(AnthropicMessage {
                role: "user",
                content: AnthropicContent::Blocks(vec![AnthropicBlock::ToolResult {
                    tool_use_id: ids.wire_id(tool_call_id),
                    content: request::text_of(content),
                    is_error: *is_error,
                }]),
            }),
        }
    }
    messages.extend(pending_system.into_iter().map(system_message));
    messages
}

fn system_message(text: &str) -> AnthropicMessage<'_> {
    AnthropicMessage {
        role: "system",
        content: text_blocks(iter::once(text)),
    }
}

fn text_blocks<'msg>(texts: impl Iterator<Item = &'msg str>) -> AnthropicContent<'msg> {
    AnthropicContent::Blocks(texts.map(|text| AnthropicBlock::Text { text }).collect())
}

/// Encodes one assistant message; with `replays_unsigned`, thinking without an Anthropic
/// signature is sent with an empty one, and a tool call without thinking gets an empty block.
fn encode_assistant<'msg>(
    content: &'msg [ContentBlock],
    replays_unsigned: bool,
    ids: &mut ToolUseIds<'msg>,
) -> AnthropicContent<'msg> {
    let mut blocks = Vec::with_capacity(content.len() + 1);
    let mut calls_tool = false;
    let mut thinks = false;
    for block in content {
        match block {
            ContentBlock::Text(text) if !text.text.trim().is_empty() => {
                blocks.push(AnthropicBlock::Text { text: &text.text });
            }
            ContentBlock::Text(_) | ContentBlock::WebSearch(_) => {}
            ContentBlock::Thinking(thinking) => {
                if let Some(block) = thinking_block(thinking, replays_unsigned) {
                    thinks = true;
                    blocks.push(block);
                }
            }
            ContentBlock::ToolCall(call) => {
                calls_tool = true;
                blocks.push(AnthropicBlock::ToolUse {
                    id: ids.wire_id(&call.id),
                    name: &call.name,
                    input: &call.arguments,
                });
            }
        }
    }
    if !calls_tool && !thinks {
        return AnthropicContent::Plain(texts(content).collect());
    }
    if replays_unsigned && !thinks {
        let empty = AnthropicBlock::Thinking {
            thinking: "",
            signature: "",
        };
        blocks.insert(0, empty);
    }
    AnthropicContent::Blocks(blocks)
}

fn thinking_block(
    thinking: &ThinkingContent,
    replays_unsigned: bool,
) -> Option<AnthropicBlock<'_>> {
    match &thinking.replay {
        Some(ThinkingReplay::Anthropic { signature }) => Some(AnthropicBlock::Thinking {
            thinking: &thinking.thinking,
            signature,
        }),
        Some(ThinkingReplay::AnthropicRedacted { data }) => {
            Some(AnthropicBlock::RedactedThinking { data })
        }
        Some(ThinkingReplay::OpenAiResponses { .. } | ThinkingReplay::Gemini { .. }) | None => {
            replays_unsigned.then_some(AnthropicBlock::Thinking {
                thinking: &thinking.thinking,
                signature: "",
            })
        }
    }
}

/// The text blocks Anthropic accepts: it rejects a request with a whitespace-only one.
fn texts(content: &[ContentBlock]) -> impl Iterator<Item = &str> {
    content.iter().filter_map(|block| match block {
        ContentBlock::Text(text) if !text.text.trim().is_empty() => Some(text.text.as_str()),
        _ => None,
    })
}
