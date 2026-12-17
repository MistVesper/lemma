use buffa::MessageField;
use buffa_types::google::protobuf::Timestamp;
use lemma_core::{
    ContentBlock as CoreContentBlock, Message as CoreMessage,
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
        error: m.error.clone().unwrap_or_default(),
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
