use lemma_core::{ContentBlock, Message, ModelRequest, ThinkingReplay};
use serde::Serialize;
use serde_json::{Map, Value};

pub(crate) fn text_of(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|b| match b {
            ContentBlock::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect()
}

pub(crate) fn stringify_args(args: &Map<String, Value>) -> String {
    serde_json::to_string(args).unwrap_or_default()
}

#[derive(Serialize)]
pub(crate) struct OpenAiMessage<'msg> {
    role: &'static str,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_content: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tool_calls: Vec<OpenAiToolCall<'msg>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<&'msg str>,
}

#[derive(Serialize)]
struct OpenAiToolCall<'msg> {
    id: &'msg str,
    #[serde(rename = "type")]
    kind: &'static str,
    function: OpenAiToolFunction<'msg>,
}

#[derive(Serialize)]
struct OpenAiToolFunction<'msg> {
    name: &'msg str,
    arguments: String,
}

pub(crate) fn openai_messages(request: &ModelRequest) -> Vec<OpenAiMessage<'_>> {
    let mut out = Vec::with_capacity(request.messages.len() + 1);
    if let Some(prompt) = &request.system_prompt {
        let role = if request.capabilities.developer_role {
            "developer"
        } else {
            "system"
        };
        out.push(plain(role, prompt.clone()));
    }
    let always_replay = request.capabilities.always_replay_reasoning;
    out.extend(request.messages.iter().map(|message| match message {
        Message::User { content } => plain("user", text_of(content)),
        Message::Assistant { content, .. } => OpenAiMessage {
            reasoning_content: reasoning_content(content, always_replay),
            tool_calls: tool_calls(content),
            ..plain("assistant", text_of(content))
        },
        Message::ToolResult {
            tool_call_id,
            content,
            ..
        } => OpenAiMessage {
            tool_call_id: Some(tool_call_id),
            ..plain("tool", text_of(content))
        },
    }));
    out
}

#[derive(Serialize)]
pub(crate) struct AnthropicMessage<'msg> {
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
        id: &'msg str,
        name: &'msg str,
        input: &'msg Map<String, Value>,
    },
    ToolResult {
        tool_use_id: &'msg str,
        content: String,
        is_error: bool,
    },
}

pub(crate) fn anthropic_messages(messages: &[Message]) -> Vec<AnthropicMessage<'_>> {
    messages
        .iter()
        .map(|m| match m {
            Message::User { content } => AnthropicMessage {
                role: "user",
                content: AnthropicContent::Plain(text_of(content)),
            },
            Message::Assistant { content, .. } => {
                let structured = content.iter().any(|b| match b {
                    ContentBlock::Text(_) | ContentBlock::WebSearch(_) => false,
                    ContentBlock::ToolCall(_) => true,
                    ContentBlock::Thinking(t) => matches!(
                        t.replay,
                        Some(
                            ThinkingReplay::Anthropic { .. }
                                | ThinkingReplay::AnthropicRedacted { .. }
                        )
                    ),
                });
                if !structured {
                    return AnthropicMessage {
                        role: "assistant",
                        content: AnthropicContent::Plain(text_of(content)),
                    };
                }
                let blocks = content
                    .iter()
                    .filter_map(|b| match b {
                        ContentBlock::Text(t) => {
                            (!t.text.is_empty()).then_some(AnthropicBlock::Text { text: &t.text })
                        }
                        ContentBlock::Thinking(t) => match &t.replay {
                            Some(ThinkingReplay::Anthropic { signature }) => {
                                Some(AnthropicBlock::Thinking {
                                    thinking: &t.thinking,
                                    signature,
                                })
                            }
                            Some(ThinkingReplay::AnthropicRedacted { data }) => {
                                Some(AnthropicBlock::RedactedThinking { data })
                            }
                            _ => None,
                        },
                        ContentBlock::ToolCall(c) => Some(AnthropicBlock::ToolUse {
                            id: &c.id,
                            name: &c.name,
                            input: &c.arguments,
                        }),
                        ContentBlock::WebSearch(_) => None,
                    })
                    .collect();
                AnthropicMessage {
                    role: "assistant",
                    content: AnthropicContent::Blocks(blocks),
                }
            }
            Message::ToolResult {
                tool_call_id,
                content,
                is_error,
                ..
            } => AnthropicMessage {
                role: "user",
                content: AnthropicContent::Blocks(vec![AnthropicBlock::ToolResult {
                    tool_use_id: tool_call_id,
                    content: text_of(content),
                    is_error: *is_error,
                }]),
            },
        })
        .collect()
}
