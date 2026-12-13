use lemma_core::{ContentBlock, Message, ThinkingReplay, ToolCallReplay};

use crate::adapter::request;

pub(super) fn encode(messages: &[Message]) -> Vec<serde_json::Value> {
    let mut items = Vec::with_capacity(messages.len());
    for m in messages {
        match m {
            Message::User { content } => items.push(serde_json::json!({
                "role": "user",
                "content": request::text_of(content),
            })),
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
                                serde_json::json!([])
                            } else {
                                serde_json::json!([{
                                    "type": "summary_text",
                                    "text": t.thinking,
                                }])
                            };
                            let mut item = serde_json::json!({
                                "type": "reasoning",
                                "summary": summary,
                            });
                            if !id.is_empty() {
                                item["id"] = serde_json::json!(id);
                            }
                            if let Some(encrypted) = encrypted_content {
                                item["encrypted_content"] = serde_json::json!(encrypted);
                            }
                            items.push(item);
                        }
                        ContentBlock::Text(t) if !t.text.is_empty() => {
                            items.push(serde_json::json!({
                                "type": "message",
                                "role": "assistant",
                                "content": [{ "type": "output_text", "text": t.text }],
                            }));
                        }
                        ContentBlock::Text(_) => {}
                        ContentBlock::ToolCall(c) => {
                            let mut item = serde_json::json!({
                                "type": "function_call",
                                "call_id": c.id,
                                "name": c.name,
                                "arguments": c.arguments.to_string(),
                            });
                            if let Some(ToolCallReplay::OpenAiResponses { item_id }) = &c.replay
                                && !item_id.is_empty()
                            {
                                item["id"] = serde_json::json!(item_id);
                            }
                            items.push(item);
                        }
                        ContentBlock::WebSearch(_) => {}
                    }
                }
            }
            Message::ToolResult {
                tool_call_id,
                content,
                ..
            } => items.push(serde_json::json!({
                "type": "function_call_output",
                "call_id": tool_call_id,
                "output": request::text_of(content),
            })),
        }
    }
    items
}
