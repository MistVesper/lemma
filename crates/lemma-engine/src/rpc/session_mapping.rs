use buffa::MessageField;
use buffa_types::google::protobuf::Timestamp;
use lemma_core::{
    ContentBlock as CoreContentBlock, Message as CoreMessage, StopReason,
    WebSearchSource as CoreWebSearchSource,
};
use lemma_proto::lemma::v1::{
    ContentBlock, Message, MessageRole, MessageStatus, Session, TextBlock, ThinkingBlock,
    ToolCallBlock, ToolResult, WebSearchBlock, WebSearchSource, content_block,
};
use lemma_store::session::{
    Message as DomainMessage, MessageStatus as DomainMessageStatus, Session as DomainSession,
};
use uuid::Uuid;

use crate::rpc::failure_mapping;

pub(crate) fn session_to_proto(c: &DomainSession, active_message_id: Option<Uuid>) -> Session {
    Session {
        id: c.id.to_string(),
        title: c.title.clone(),
        leaf_id: c.leaf_id.map(|id| id.to_string()),
        updated_at: Timestamp::from(c.updated_at).into(),
        directory: c.directory.clone(),
        active_message_id: active_message_id.map(|id| id.to_string()),
        ..Default::default()
    }
}

pub(crate) fn message_to_proto(m: &DomainMessage) -> Message {
    let core_msg = &m.body;
    let role = match core_msg {
        CoreMessage::User { .. } => MessageRole::User,
        CoreMessage::Assistant { .. } => MessageRole::Assistant,
        CoreMessage::ToolResult { .. } => MessageRole::Tool,
    };
    Message {
        id: m.id.to_string(),
        parent_id: m.parent_id.map(|id| id.to_string()),
        role: role.into(),
        blocks: core_msg
            .content()
            .iter()
            .filter(|b| b.is_visible())
            .map(block_to_proto)
            .collect(),
        provider_id: m.provider_id.map_or_default(|p| p.to_string()),
        model: m.model.clone().unwrap_or_default(),
        status: match m.status {
            DomainMessageStatus::Aborted => MessageStatus::Aborted,
            DomainMessageStatus::Error => MessageStatus::Error,
            DomainMessageStatus::Done => MessageStatus::Done,
        }
        .into(),
        created_at: Timestamp::from(m.created_at).into(),
        failure: m
            .failure
            .as_ref()
            .map(failure_mapping::failure_to_proto)
            .into(),
        content_filtered: matches!(
            core_msg,
            CoreMessage::Assistant {
                stop_reason: StopReason::ContentFilter,
                ..
            }
        ),
        tool_result: match core_msg {
            CoreMessage::ToolResult {
                tool_call_id,
                tool_name,
                is_error,
                details,
                started_at,
                finished_at,
                ..
            } => MessageField::some(ToolResult {
                tool_call_id: tool_call_id.clone(),
                tool_name: tool_name.clone(),
                is_error: *is_error,
                details: details
                    .as_ref()
                    .and_then(|value| serde_json::to_string(value).ok())
                    .unwrap_or_default(),
                started_at: started_at.map(Timestamp::from).into(),
                finished_at: finished_at.map(Timestamp::from).into(),
                ..Default::default()
            }),
            CoreMessage::User { .. } | CoreMessage::Assistant { .. } => MessageField::none(),
        },
        label: m.label.clone(),
        ..Default::default()
    }
}

fn block_to_proto(block: &CoreContentBlock) -> ContentBlock {
    let kind = match block {
        CoreContentBlock::Text(text) => content_block::Kind::Text(Box::new(TextBlock {
            text: text.text.clone(),
            ..Default::default()
        })),
        CoreContentBlock::Thinking(thinking) => {
            content_block::Kind::Thinking(Box::new(ThinkingBlock {
                thinking: thinking.thinking.clone(),
                started_at: thinking.started_at.map(Timestamp::from).into(),
                finished_at: thinking.finished_at.map(Timestamp::from).into(),
                ..Default::default()
            }))
        }
        CoreContentBlock::ToolCall(call) => {
            content_block::Kind::ToolCall(Box::new(ToolCallBlock {
                id: call.id.clone(),
                name: call.name.clone(),
                arguments: serde_json::to_string(&call.arguments).unwrap_or_default(),
                ..Default::default()
            }))
        }
        CoreContentBlock::WebSearch(search) => {
            content_block::Kind::WebSearch(Box::new(WebSearchBlock {
                id: search.id.clone(),
                query: search.query.clone(),
                sources: search.sources.iter().map(web_source_to_proto).collect(),
                ..Default::default()
            }))
        }
    };
    ContentBlock {
        kind: Some(kind),
        ..Default::default()
    }
}

pub(crate) fn web_source_to_proto(source: &CoreWebSearchSource) -> WebSearchSource {
    WebSearchSource {
        title: source.title.clone(),
        url: source.url.clone(),
        snippet: source.snippet.clone(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use lemma_core::{
        ContentBlock, Failure, FailureReason, Message as CoreMessage, StopReason, TextContent,
    };
    use lemma_store::session::{Message as DomainMessage, MessageStatus as DomainMessageStatus};
    use uuid::Uuid;

    use crate::rpc::failure_mapping;

    use super::message_to_proto;

    fn stored(body: CoreMessage, status: DomainMessageStatus) -> DomainMessage {
        DomainMessage {
            id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            parent_id: None,
            body,
            status,
            failure: None,
            provider_id: None,
            model: None,
            api_format: None,
            label: None,
            created_at: Utc::now(),
        }
    }

    fn assistant(stop_reason: StopReason) -> CoreMessage {
        CoreMessage::Assistant {
            content: vec![ContentBlock::Text(TextContent {
                text: "reply".to_owned(),
            })],
            stop_reason,
            usage: None,
        }
    }

    #[test]
    fn a_failed_reply_carries_its_failure_and_a_settled_one_carries_none() {
        let classified = Failure::new(
            FailureReason::QuotaExhausted,
            "upstream 429: insufficient_quota".to_owned(),
        );
        let mut failed = stored(assistant(StopReason::Stop), DomainMessageStatus::Error);
        failed.failure = Some(classified.clone());

        assert_eq!(
            message_to_proto(&failed).failure.as_option(),
            Some(&failure_mapping::failure_to_proto(&classified)),
            "the stored failure travels unchanged"
        );
        assert_eq!(
            message_to_proto(&stored(
                assistant(StopReason::Stop),
                DomainMessageStatus::Done
            ))
            .failure
            .as_option(),
            None,
            "a settled reply carries no failure"
        );
    }

    #[test]
    fn a_filtered_reply_is_marked_and_other_replies_are_not() {
        assert!(
            message_to_proto(&stored(
                assistant(StopReason::ContentFilter),
                DomainMessageStatus::Done
            ))
            .content_filtered,
            "a content-filtered reply says so"
        );
        for stop_reason in [StopReason::Stop, StopReason::Length, StopReason::ToolUse] {
            assert!(
                !message_to_proto(&stored(assistant(stop_reason), DomainMessageStatus::Done))
                    .content_filtered,
                "{stop_reason:?} is not filtered"
            );
        }
        assert!(
            !message_to_proto(&stored(
                CoreMessage::User {
                    content: Vec::new()
                },
                DomainMessageStatus::Done
            ))
            .content_filtered,
            "a user message is not filtered"
        );
    }
}
