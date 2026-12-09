use lemma_core::{ContentBlock, Message, ThinkingReplay, ToolCallReplay};

pub(crate) fn text_of(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|b| match b {
            ContentBlock::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect()
}

pub(crate) fn parse_args(arguments: &str, fallback: serde_json::Value) -> serde_json::Value {
    serde_json::from_str(arguments).unwrap_or(fallback)
}

pub(crate) fn openai_messages(messages: &[Message]) -> Vec<serde_json::Value> {
    let last_user = messages
        .iter()
        .rposition(|m| matches!(m, Message::User { .. }));
    messages
        .iter()
        .enumerate()
        .map(|(idx, m)| match m {
            Message::User { content } => serde_json::json!({
                "role": "user",
                "content": text_of(content),
            }),
            Message::Assistant { content, .. } => {
                let calls: Vec<_> = content
                    .iter()
                    .filter_map(|b| match b {
                        ContentBlock::ToolCall(c) => Some(serde_json::json!({
                            "id": c.id,
                            "type": "function",
                            "function": { "name": c.name, "arguments": c.arguments.to_string() },
                        })),
                        _ => None,
                    })
                    .collect();
                let mut msg = serde_json::json!({
                    "role": "assistant",
                    "content": text_of(content),
                });
                if last_user.is_some_and(|u| idx > u) && !calls.is_empty() {
                    let reasoning: String = content
                        .iter()
                        .filter_map(|b| match b {
                            ContentBlock::Thinking(t) if t.replay.is_none() => {
                                Some(t.thinking.as_str())
                            }
                            _ => None,
                        })
                        .collect();
                    if !reasoning.is_empty() {
                        msg["reasoning_content"] = serde_json::Value::String(reasoning);
                    }
                }
                if !calls.is_empty() {
                    msg["tool_calls"] = serde_json::Value::Array(calls);
                }
                msg
            }
            Message::ToolResult {
                tool_call_id,
                content,
                ..
            } => serde_json::json!({
                "role": "tool",
                "tool_call_id": tool_call_id,
                "content": text_of(content),
            }),
        })
        .collect()
}

pub(crate) fn anthropic_messages(messages: &[Message]) -> Vec<serde_json::Value> {
    messages
        .iter()
        .map(|m| match m {
            Message::User { content } => serde_json::json!({
                "role": "user",
                "content": text_of(content),
            }),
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
                    return serde_json::json!({
                        "role": "assistant",
                        "content": text_of(content),
                    });
                }
                let blocks: Vec<_> = content
                    .iter()
                    .filter_map(|b| match b {
                        ContentBlock::Text(t) => (!t.text.is_empty()).then(|| {
                            serde_json::json!({
                                "type": "text",
                                "text": t.text,
                            })
                        }),
                        ContentBlock::Thinking(t) => match &t.replay {
                            Some(ThinkingReplay::Anthropic { signature }) => {
                                Some(serde_json::json!({
                                    "type": "thinking",
                                    "thinking": t.thinking,
                                    "signature": signature,
                                }))
                            }
                            Some(ThinkingReplay::AnthropicRedacted { data }) => {
                                Some(serde_json::json!({
                                    "type": "redacted_thinking",
                                    "data": data,
                                }))
                            }
                            None
                            | Some(
                                ThinkingReplay::OpenAiResponses { .. }
                                | ThinkingReplay::Gemini { .. },
                            ) => None,
                        },
                        ContentBlock::ToolCall(c) => Some(serde_json::json!({
                            "type": "tool_use",
                            "id": c.id,
                            "name": c.name,
                            "input": c.arguments,
                        })),
                        ContentBlock::WebSearch(_) => None,
                    })
                    .collect();
                serde_json::json!({
                    "role": "assistant",
                    "content": blocks,
                })
            }
            Message::ToolResult {
                tool_call_id,
                content,
                is_error,
                ..
            } => serde_json::json!({
                "role": "user",
                "content": [{
                    "type": "tool_result",
                    "tool_use_id": tool_call_id,
                    "content": text_of(content),
                    "is_error": is_error,
                }],
            }),
        })
        .collect()
}

pub(crate) fn gemini_contents(messages: &[Message]) -> Vec<serde_json::Value> {
    messages
        .iter()
        .map(|m| match m {
            Message::User { content } => serde_json::json!({
                "role": "user",
                "parts": [{ "text": text_of(content) }],
            }),
            Message::Assistant { content, .. } => {
                let structured = content.iter().any(|b| match b {
                    ContentBlock::Text(_) | ContentBlock::WebSearch(_) => false,
                    ContentBlock::ToolCall(_) => true,
                    ContentBlock::Thinking(t) => {
                        matches!(t.replay, Some(ThinkingReplay::Gemini { .. }))
                    }
                });
                if !structured {
                    return serde_json::json!({
                        "role": "model",
                        "parts": [{ "text": text_of(content) }],
                    });
                }
                let mut parts = Vec::new();
                for block in content {
                    match block {
                        ContentBlock::Thinking(t) => {
                            if let Some(ThinkingReplay::Gemini { thought_signature }) = &t.replay {
                                parts.push(serde_json::json!({
                                    "thought": true,
                                    "text": t.thinking,
                                    "thoughtSignature": thought_signature,
                                }));
                            }
                        }
                        ContentBlock::Text(t) if !t.text.is_empty() => {
                            parts.push(serde_json::json!({ "text": t.text }));
                        }
                        ContentBlock::Text(_) => {}
                        ContentBlock::ToolCall(c) => {
                            let mut part = serde_json::json!({
                                "functionCall": {
                                    "name": c.name,
                                    "args": c.arguments,
                                },
                            });
                            if let Some(ToolCallReplay::Gemini { thought_signature }) = &c.replay {
                                part["thoughtSignature"] = serde_json::json!(thought_signature);
                            }
                            parts.push(part);
                        }
                        ContentBlock::WebSearch(_) => {}
                    }
                }
                if parts.is_empty() {
                    parts.push(serde_json::json!({ "text": String::new() }));
                }
                serde_json::json!({
                    "role": "model",
                    "parts": parts,
                })
            }
            Message::ToolResult {
                tool_name, content, ..
            } => serde_json::json!({
                "role": "user",
                "parts": [{
                    "functionResponse": {
                        "name": tool_name,
                        "response": parse_args(
                            &text_of(content),
                            serde_json::json!({ "text": text_of(content) }),
                        ),
                    },
                }],
            }),
        })
        .collect()
}
