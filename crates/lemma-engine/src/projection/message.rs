use lemma_core::{ContentBlock, Message, StopReason, WebSearchContent, WebSearchSource, wire};
use lemma_store::session::{Message as StoredMessage, MessageStatus};

/// `stored` without the fields and blocks only a provider reads.
pub(crate) fn message(stored: &StoredMessage) -> wire::Message {
    let (role, usage, tool_result) = match &stored.body {
        Message::User { .. } => (wire::MessageRole::User, None, None),
        Message::Assistant { usage, .. } => (wire::MessageRole::Assistant, *usage, None),
        Message::ToolResult {
            tool_call_id,
            tool_name,
            is_error,
            details,
            started_at,
            finished_at,
            ..
        } => {
            let result = wire::ToolResult {
                tool_call_id: tool_call_id.clone(),
                tool_name: tool_name.clone(),
                is_error: *is_error,
                details: details.as_ref().map(ToString::to_string),
                started_at: started_at.map(|at| at.timestamp_millis()),
                finished_at: finished_at.map(|at| at.timestamp_millis()),
            };
            (wire::MessageRole::Tool, None, Some(result))
        }
    };
    let status = match stored.status {
        MessageStatus::Done => wire::MessageStatus::Done,
        MessageStatus::Aborted => wire::MessageStatus::Aborted,
        MessageStatus::Error => wire::MessageStatus::Error,
    };
    let content_filtered = matches!(
        stored.body,
        Message::Assistant {
            stop_reason: StopReason::ContentFilter,
            ..
        }
    );
    wire::Message {
        id: stored.id.to_string(),
        parent_id: stored.parent_id.map(|id| id.to_string()),
        role,
        blocks: blocks(stored.body.content()),
        provider_id: stored.provider_id.map(|id| id.to_string()),
        model: stored.model.clone(),
        usage,
        status,
        created_at: stored.created_at.timestamp_millis(),
        failure: stored.failure.clone(),
        tool_result,
        label: stored.label.clone(),
        content_filtered,
    }
}

fn blocks(content: &[ContentBlock]) -> Vec<wire::ContentBlock> {
    content
        .iter()
        .filter(|block| block.is_visible())
        .map(block)
        .collect()
}

fn block(block: &ContentBlock) -> wire::ContentBlock {
    match block {
        ContentBlock::Text(text) => wire::ContentBlock::Text(text.text.clone()),
        ContentBlock::Thinking(thinking) => wire::ContentBlock::Thinking(wire::ThinkingBlock {
            thinking: thinking.thinking.clone(),
            started_at: thinking.started_at.map(|at| at.timestamp_millis()),
            finished_at: thinking.finished_at.map(|at| at.timestamp_millis()),
        }),
        ContentBlock::ToolCall(call) => wire::ContentBlock::ToolCall(wire::ToolCallBlock {
            id: call.id.clone(),
            name: call.name.clone(),
            arguments: serde_json::to_string(&call.arguments).unwrap_or_default(),
        }),
        ContentBlock::WebSearch(search) => {
            wire::ContentBlock::WebSearch(web_search(search.clone()))
        }
    }
}

pub(crate) fn web_search(search: WebSearchContent) -> wire::WebSearchBlock {
    wire::WebSearchBlock {
        id: search.id,
        query: search.query,
        sources: search.sources.into_iter().map(web_search_source).collect(),
    }
}

fn web_search_source(source: WebSearchSource) -> wire::WebSearchSource {
    wire::WebSearchSource {
        title: source.title,
        url: source.url,
        snippet: source.snippet,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use chrono::DateTime;
    use lemma_core::{
        ContentBlock, Failure, FailureReason, Message, StopReason, TextContent, ThinkingContent,
        ThinkingReplay, ToolCall, Usage, wire,
    };
    use lemma_store::session::{ContextUpdate, Message as StoredMessage, MessageStatus};
    use serde_json::json;
    use uuid::Uuid;

    use super::message;

    fn stored(body: Message) -> StoredMessage {
        StoredMessage {
            id: Uuid::from_u128(1),
            parent_id: None,
            body,
            context_update: None,
            status: MessageStatus::Done,
            failure: None,
            provider_id: None,
            model: None,
            api_format: None,
            label: None,
            created_at: DateTime::UNIX_EPOCH,
        }
    }

    fn assistant(stop_reason: StopReason, content: Vec<ContentBlock>) -> Message {
        Message::Assistant {
            content,
            stop_reason,
            usage: None,
        }
    }

    fn thinking(text: &str) -> ContentBlock {
        ContentBlock::Thinking(ThinkingContent {
            thinking: text.to_owned(),
            replay: Some(ThinkingReplay::AnthropicRedacted {
                data: "opaque".to_owned(),
            }),
            started_at: DateTime::from_timestamp_millis(1500),
            finished_at: None,
        })
    }

    #[test]
    fn a_reply_shows_its_blocks_without_what_only_the_provider_reads() {
        let mut call = ToolCall::from_value("c1", "shell", json!({}), None);
        call.invalid_arguments = Some("expected a JSON object, got 1".to_owned());
        let text = ContentBlock::Text(TextContent {
            text: "answer".to_owned(),
        });
        let content = vec![
            thinking(""),
            thinking("plan"),
            text,
            ContentBlock::ToolCall(call),
        ];

        let usage = Some(Usage {
            input: 12,
            output: 3,
            reasoning: Some(1),
            ..Usage::default()
        });
        let shown = message(&stored(Message::Assistant {
            content,
            stop_reason: StopReason::ToolUse,
            usage,
        }));

        assert_eq!(
            shown,
            wire::Message {
                id: Uuid::from_u128(1).to_string(),
                parent_id: None,
                role: wire::MessageRole::Assistant,
                blocks: vec![
                    wire::ContentBlock::Thinking(wire::ThinkingBlock {
                        thinking: "plan".to_owned(),
                        started_at: Some(1500),
                        finished_at: None,
                    }),
                    wire::ContentBlock::Text("answer".to_owned()),
                    wire::ContentBlock::ToolCall(wire::ToolCallBlock {
                        id: "c1".to_owned(),
                        name: "shell".to_owned(),
                        arguments: "{}".to_owned(),
                    }),
                ],
                provider_id: None,
                model: None,
                usage,
                status: wire::MessageStatus::Done,
                created_at: 0,
                failure: None,
                tool_result: None,
                label: None,
                content_filtered: false,
            }
        );
    }

    #[test]
    fn a_user_message_does_not_show_the_context_recorded_with_it() {
        let asked = stored(Message::User {
            content: vec![ContentBlock::Text(TextContent {
                text: "question".to_owned(),
            })],
            context_update: None,
        });
        let updated = StoredMessage {
            context_update: Some(ContextUpdate {
                values: BTreeMap::from([("os".to_owned(), "linux".to_owned())]),
                text: "<os>linux</os>".to_owned(),
            }),
            ..asked.clone()
        };

        assert_eq!(message(&updated), message(&asked));
    }

    #[test]
    fn a_reply_that_ended_early_says_why() {
        let failure = Failure::new(
            FailureReason::QuotaExhausted,
            "upstream 429: insufficient_quota".to_owned(),
        );
        let failed = message(&StoredMessage {
            status: MessageStatus::Error,
            failure: Some(failure.clone()),
            ..stored(assistant(StopReason::Stop, Vec::new()))
        });
        let filtered = message(&stored(assistant(StopReason::ContentFilter, Vec::new())));
        let aborted = message(&StoredMessage {
            status: MessageStatus::Aborted,
            ..stored(assistant(StopReason::Aborted, Vec::new()))
        });

        let endings = [failed, filtered, aborted]
            .map(|reply| (reply.status, reply.failure, reply.content_filtered));
        assert_eq!(
            endings,
            [
                (wire::MessageStatus::Error, Some(failure), false),
                (wire::MessageStatus::Done, None, true),
                (wire::MessageStatus::Aborted, None, false),
            ]
        );
    }

    #[test]
    fn a_tool_message_carries_details_only_when_the_tool_returned_any() {
        for (details, expected) in [
            (None, None),
            (
                Some(json!({ "exit_code": 0 })),
                Some("{\"exit_code\":0}".to_owned()),
            ),
        ] {
            let shown = message(&stored(Message::ToolResult {
                tool_call_id: "c1".to_owned(),
                tool_name: "shell".to_owned(),
                content: Vec::new(),
                is_error: true,
                details,
                started_at: DateTime::from_timestamp_millis(1),
                finished_at: DateTime::from_timestamp_millis(2),
            }));

            assert_eq!(shown.role, wire::MessageRole::Tool);
            assert_eq!(
                shown.tool_result,
                Some(wire::ToolResult {
                    tool_call_id: "c1".to_owned(),
                    tool_name: "shell".to_owned(),
                    is_error: true,
                    details: expected,
                    started_at: Some(1),
                    finished_at: Some(2),
                })
            );
        }
    }
}
