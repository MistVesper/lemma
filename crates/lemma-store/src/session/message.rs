use chrono::{DateTime, Utc};
use lemma_core::{ApiFormat, Message as CoreMessage};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// One settled message node in a session's tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// Message id.
    pub id: Uuid,
    /// Owning session id.
    pub session_id: Uuid,
    /// Parent message id; `None` for root messages.
    pub parent_id: Option<Uuid>,
    /// Canonical message payload.
    pub body: CoreMessage,
    /// Settled lifecycle status.
    pub status: MessageStatus,
    /// Failure reason when `status` is [`MessageStatus::Error`].
    pub error: Option<String>,
    /// Provider id used to generate this message, when applicable.
    pub provider_id: Option<Uuid>,
    /// Model id used to generate this message, when applicable.
    pub model: Option<String>,
    /// API format used to generate this message, when applicable.
    pub api_format: Option<ApiFormat>,
    /// Optional user-assigned branch label, projected from label entries.
    pub label: Option<String>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// Settled lifecycle status of a stored message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageStatus {
    /// Assistant turn completed or user/tool message is settled.
    Done,
    /// Assistant turn was aborted before completion.
    Aborted,
    /// Assistant turn ended with an error.
    Error,
}

impl Message {
    /// Authoring role string: `user`, `assistant`, or `tool`.
    #[must_use]
    pub fn role(&self) -> &'static str {
        match &self.body {
            CoreMessage::User { .. } => "user",
            CoreMessage::Assistant { .. } => "assistant",
            CoreMessage::ToolResult { .. } => "tool",
        }
    }

    /// Approximate heap footprint in bytes for idle memory-budget tracking.
    #[must_use]
    pub fn approx_bytes(&self) -> usize {
        let mut total = size_of::<Self>()
            + self.model.as_ref().map_or(0, String::len)
            + self.error.as_ref().map_or(0, String::len)
            + self.label.as_ref().map_or(0, String::len);
        for block in self.body.content() {
            total += match block {
                lemma_core::ContentBlock::Text(t) => t.text.len(),
                lemma_core::ContentBlock::Thinking(t) => t.thinking.len() + 64,
                lemma_core::ContentBlock::ToolCall(c) => c.id.len() + c.name.len() + 128,
                lemma_core::ContentBlock::WebSearch(w) => w.query.len() + w.sources.len() * 128,
            };
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use lemma_core::{
        ContentBlock, Message as CoreMessage, StopReason, TextContent, ThinkingContent, ToolCall,
        WebSearchContent, WebSearchSource,
    };
    use uuid::Uuid;

    use super::{Message, MessageStatus};

    fn sample(body: CoreMessage) -> Message {
        Message {
            id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            parent_id: None,
            body,
            status: MessageStatus::Done,
            error: None,
            provider_id: None,
            model: None,
            api_format: None,
            label: None,
            created_at: Utc::now(),
        }
    }

    #[test]
    fn message_roles_and_wire_encodings_round_trip() -> Result<(), serde_json::Error> {
        let user = sample(CoreMessage::User {
            content: Vec::new(),
        });
        let assistant = sample(CoreMessage::Assistant {
            content: vec![
                ContentBlock::Text(TextContent {
                    text: "hello".to_owned(),
                }),
                ContentBlock::Thinking(ThinkingContent {
                    thinking: "plan".to_owned(),
                    replay: None,
                    started_at: None,
                    finished_at: None,
                }),
                ContentBlock::ToolCall(ToolCall::new("c1", "bash", serde_json::Map::new())),
                ContentBlock::WebSearch(WebSearchContent {
                    id: "ws1".to_owned(),
                    query: "rust".to_owned(),
                    sources: vec![WebSearchSource {
                        title: "Rust".to_owned(),
                        url: "https://rust-lang.org".to_owned(),
                        snippet: String::new(),
                    }],
                }),
            ],
            stop_reason: StopReason::Stop,
            usage: None,
        });
        let tool = sample(CoreMessage::ToolResult {
            tool_call_id: "call-1".to_owned(),
            tool_name: "read_file".to_owned(),
            content: Vec::new(),
            is_error: false,
            details: None,
            started_at: None,
            finished_at: None,
        });

        assert_eq!(user.role(), "user", "user role");
        assert_eq!(assistant.role(), "assistant", "assistant role");
        assert_eq!(tool.role(), "tool", "tool role");
        assert!(user.approx_bytes() >= size_of::<Message>(), "approx bytes");
        assert!(
            assistant.approx_bytes() > user.approx_bytes(),
            "content blocks contribute to approx bytes"
        );

        for status in [
            MessageStatus::Done,
            MessageStatus::Aborted,
            MessageStatus::Error,
        ] {
            let encoded = serde_json::to_string(&status)?;
            let decoded: MessageStatus = serde_json::from_str(&encoded)?;
            assert_eq!(decoded, status, "status round-trip");
        }
        assert!(
            serde_json::from_str::<MessageStatus>("\"bogus\"").is_err(),
            "unknown status rejected"
        );
        Ok(())
    }
}
