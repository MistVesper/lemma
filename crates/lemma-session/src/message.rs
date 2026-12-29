use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use lemma_core::{ApiFormat, Failure, Message as CoreMessage};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// One settled message node in a session's tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// Message id.
    pub id: Uuid,
    /// Parent message id; `None` for root messages.
    pub parent_id: Option<Uuid>,
    /// Canonical message payload.
    pub body: CoreMessage,
    /// Context values that changed at this user message; `None` on other messages.
    pub context_update: Option<ContextUpdate>,
    /// Settled lifecycle status.
    pub status: MessageStatus,
    /// Failure that ended the message, set when `status` is [`MessageStatus::Error`].
    pub failure: Option<Failure>,
    /// Endpoint id used to generate this message, when applicable.
    pub endpoint_id: Option<String>,
    /// Model id used to generate this message, when applicable.
    pub model: Option<String>,
    /// API format used to generate this message, when applicable.
    pub api_format: Option<ApiFormat>,
    /// Optional user-assigned branch label, projected from label entries.
    pub label: Option<String>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// Dynamic context recorded with a user message when it differs from the last recorded one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextUpdate {
    /// Key-value snapshot of dynamic context sources at this user turn.
    pub values: BTreeMap<String, String>,
    /// Rendered `<environment_context>...</environment_context>` block sent to models.
    pub text: String,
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

#[cfg(test)]
mod tests {
    use super::MessageStatus;

    #[test]
    fn statuses_round_trip_and_unknown_ones_are_rejected() -> Result<(), serde_json::Error> {
        for status in [
            MessageStatus::Done,
            MessageStatus::Aborted,
            MessageStatus::Error,
        ] {
            let encoded = serde_json::to_string(&status)?;
            assert_eq!(serde_json::from_str::<MessageStatus>(&encoded)?, status);
        }
        assert!(serde_json::from_str::<MessageStatus>("\"bogus\"").is_err());
        Ok(())
    }
}
