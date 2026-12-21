use chrono::{DateTime, Utc};
use lemma_core::{
    ApiFormat, ContentBlock, Message as CoreMessage, WebSearchSource, block_payload_bytes,
    json_payload_bytes,
};
use lemma_proto::lemma::v1::failure::Kind;
use lemma_proto::lemma::v1::{Failure, FieldViolation};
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
    /// Failure that ended the message, set when `status` is [`MessageStatus::Error`].
    pub failure: Option<Failure>,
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

    /// Approximate heap footprint in bytes for idle memory-budget tracking, counting every
    /// string and JSON payload the message owns.
    #[must_use]
    pub fn approx_bytes(&self) -> usize {
        let metadata: usize = [&self.model, &self.label]
            .into_iter()
            .flatten()
            .map(String::len)
            .sum();
        let tool_result = match &self.body {
            CoreMessage::ToolResult {
                tool_call_id,
                tool_name,
                details,
                ..
            } => {
                tool_call_id.len()
                    + tool_name.len()
                    + details.as_ref().map_or(0, json_payload_bytes)
            }
            CoreMessage::User { .. } | CoreMessage::Assistant { .. } => 0,
        };
        let blocks: usize = self.body.content().iter().map(block_bytes).sum();
        let failure = self.failure.as_ref().map_or(0, failure_bytes);
        size_of::<Self>() + metadata + tool_result + blocks + failure
    }
}

fn block_bytes(block: &ContentBlock) -> usize {
    let sources = match block {
        ContentBlock::WebSearch(search) => search.sources.len() * size_of::<WebSearchSource>(),
        ContentBlock::Text(_) | ContentBlock::Thinking(_) | ContentBlock::ToolCall(_) => 0,
    };
    size_of::<ContentBlock>() + sources + block_payload_bytes(block)
}

fn failure_bytes(failure: &Failure) -> usize {
    let kind = match &failure.kind {
        Some(Kind::InvalidArgument(value)) => {
            size_of_val(value.as_ref())
                + value
                    .fields
                    .iter()
                    .map(|violation| size_of::<FieldViolation>() + violation.param_key.len())
                    .sum::<usize>()
        }
        Some(Kind::NotFound(value)) => size_of_val(value.as_ref()),
        Some(Kind::FailedPrecondition(value)) => size_of_val(value.as_ref()),
        Some(Kind::Unauthenticated(value)) => size_of_val(value.as_ref()),
        Some(Kind::PermissionDenied(value)) => size_of_val(value.as_ref()),
        Some(Kind::ResourceExhausted(value)) => size_of_val(value.as_ref()),
        Some(Kind::Unavailable(value)) => size_of_val(value.as_ref()),
        Some(Kind::DataLoss(value)) => size_of_val(value.as_ref()),
        Some(Kind::Internal(value)) => size_of_val(value.as_ref()),
        None => 0,
    };
    kind + failure.detail.len()
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use lemma_core::{
        ContentBlock, Message as CoreMessage, StopReason, TextContent, ThinkingContent,
        ThinkingReplay, ToolCall, ToolCallReplay, WebSearchContent, WebSearchSource,
    };
    use serde_json::{Map, Value, json};
    use uuid::Uuid;

    use super::{Message, MessageStatus};

    fn sample(body: CoreMessage) -> Message {
        Message {
            id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            parent_id: None,
            body,
            status: MessageStatus::Done,
            failure: None,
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

    #[test]
    fn approx_bytes_counts_every_owned_payload() -> Result<(), serde_json::Error> {
        let big = "x".repeat(4096);
        let thinking = |text: &str, replay: ThinkingReplay| {
            ContentBlock::Thinking(ThinkingContent {
                thinking: text.to_owned(),
                replay: Some(replay),
                started_at: None,
                finished_at: None,
            })
        };
        let arguments: Map<String, Value> = serde_json::from_value(json!({
            "path": big,
            "lines": [1, null, true],
            "nested": { "body": big },
        }))?;
        let assistant = sample(CoreMessage::Assistant {
            content: vec![
                ContentBlock::Text(TextContent { text: big.clone() }),
                thinking(
                    &big,
                    ThinkingReplay::Anthropic {
                        signature: big.clone(),
                    },
                ),
                thinking("", ThinkingReplay::AnthropicRedacted { data: big.clone() }),
                thinking(
                    "",
                    ThinkingReplay::OpenAiResponses {
                        id: "rs_1".to_owned(),
                        encrypted_content: Some(big.clone()),
                    },
                ),
                thinking(
                    "",
                    ThinkingReplay::Gemini {
                        thought_signature: big.clone(),
                    },
                ),
                ContentBlock::ToolCall(ToolCall {
                    replay: Some(ToolCallReplay::OpenAiResponses {
                        item_id: big.clone(),
                    }),
                    ..ToolCall::new("c1", "write_file", arguments)
                }),
                ContentBlock::ToolCall(ToolCall {
                    invalid_arguments: Some(big.clone()),
                    replay: Some(ToolCallReplay::Gemini {
                        thought_signature: big.clone(),
                    }),
                    ..ToolCall::new("c2", "bash", Map::new())
                }),
                ContentBlock::WebSearch(WebSearchContent {
                    id: "ws1".to_owned(),
                    query: "rust".to_owned(),
                    sources: vec![WebSearchSource {
                        title: "Rust".to_owned(),
                        url: "https://rust-lang.org".to_owned(),
                        snippet: big.clone(),
                    }],
                }),
            ],
            stop_reason: StopReason::ToolUse,
            usage: None,
        });
        let tool = sample(CoreMessage::ToolResult {
            tool_call_id: "c1".to_owned(),
            tool_name: "write_file".to_owned(),
            content: Vec::new(),
            is_error: false,
            details: Some(json!({ "diff": big })),
            started_at: None,
            finished_at: None,
        });

        assert!(
            assistant.approx_bytes() >= 12 * big.len(),
            "text, thinking, replays, arguments, and sources: {}",
            assistant.approx_bytes()
        );
        assert!(
            tool.approx_bytes() >= size_of::<Message>() + big.len(),
            "tool result details: {}",
            tool.approx_bytes()
        );
        Ok(())
    }
}
