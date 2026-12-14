use lemma_core::{ContentBlock, Message, ThinkingReplay};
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
    serde_json::to_string(args).unwrap_or_else(|_| "{}".to_owned())
}

#[derive(Serialize)]
pub(crate) struct OpenAiMessage<'msg> {
    pub(crate) role: &'msg str,
    pub(crate) content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reasoning_content: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) tool_calls: Vec<OpenAiToolCall<'msg>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tool_call_id: Option<&'msg str>,
}

#[derive(Serialize)]
pub(crate) struct OpenAiToolCall<'msg> {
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

pub(crate) fn openai_messages<'msg>(
    messages: &'msg [Message],
    system_prompt: Option<(&'static str, &'msg str)>,
) -> Vec<OpenAiMessage<'msg>> {
    let last_user = messages
        .iter()
        .rposition(|m| matches!(m, Message::User { .. }));
    let mut out = Vec::with_capacity(messages.len() + usize::from(system_prompt.is_some()));
    if let Some((role, prompt)) = system_prompt {
        out.push(OpenAiMessage {
            role,
            content: prompt.to_owned(),
            reasoning_content: None,
            tool_calls: Vec::new(),
            tool_call_id: None,
        });
    }
    for (idx, m) in messages.iter().enumerate() {
        match m {
            Message::User { content } => out.push(OpenAiMessage {
                role: "user",
                content: text_of(content),
                reasoning_content: None,
                tool_calls: Vec::new(),
                tool_call_id: None,
            }),
            Message::Assistant { content, .. } => {
                let tool_calls: Vec<OpenAiToolCall<'msg>> = content
                    .iter()
                    .filter_map(|b| match b {
                        ContentBlock::ToolCall(c) => Some(OpenAiToolCall {
                            id: &c.id,
                            kind: "function",
                            function: OpenAiToolFunction {
                                name: &c.name,
                                arguments: stringify_args(&c.arguments),
                            },
                        }),
                        _ => None,
                    })
                    .collect();
                let reasoning_content =
                    if last_user.is_some_and(|u| idx > u) && !tool_calls.is_empty() {
                        let reasoning: String = content
                            .iter()
                            .filter_map(|b| match b {
                                ContentBlock::Thinking(t) if t.replay.is_none() => {
                                    Some(t.thinking.as_str())
                                }
                                _ => None,
                            })
                            .collect();
                        (!reasoning.is_empty()).then_some(reasoning)
                    } else {
                        None
                    };
                out.push(OpenAiMessage {
                    role: "assistant",
                    content: text_of(content),
                    reasoning_content,
                    tool_calls,
                    tool_call_id: None,
                });
            }
            Message::ToolResult {
                tool_call_id,
                content,
                ..
            } => out.push(OpenAiMessage {
                role: "tool",
                content: text_of(content),
                reasoning_content: None,
                tool_calls: Vec::new(),
                tool_call_id: Some(tool_call_id),
            }),
        }
    }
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
