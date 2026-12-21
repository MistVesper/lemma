use lemma_core::StopReason;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

#[derive(Deserialize)]
pub(super) struct Event {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) delta: Option<Delta>,
    pub(super) content_block: Option<ContentBlockStart>,
    pub(super) usage: Option<RawUsage>,
    pub(super) message: Option<MessageStart>,
}

#[derive(Deserialize)]
pub(super) struct Delta {
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) text: Option<String>,
    pub(super) thinking: Option<String>,
    pub(super) signature: Option<String>,
    pub(super) partial_json: Option<String>,
    pub(super) stop_reason: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ContentBlockStart {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) id: Option<String>,
    pub(super) name: Option<String>,
    pub(super) data: Option<String>,
    pub(super) text: Option<String>,
    pub(super) thinking: Option<String>,
    pub(super) signature: Option<String>,
    pub(super) input: Option<Value>,
    pub(super) tool_use_id: Option<String>,
    pub(super) content: Option<Value>,
}

#[derive(Deserialize)]
pub(super) struct RawUsage {
    pub(super) input_tokens: Option<i64>,
    pub(super) cache_creation_input_tokens: Option<i64>,
    pub(super) cache_read_input_tokens: Option<i64>,
    pub(super) output_tokens: Option<i64>,
}

impl RawUsage {
    /// Input tokens billed for the request: uncached input plus cache writes and cache reads.
    pub(super) fn input(&self) -> Option<i64> {
        let reported = self.input_tokens.is_some()
            || self.cache_creation_input_tokens.is_some()
            || self.cache_read_input_tokens.is_some();
        reported.then(|| {
            self.input_tokens.unwrap_or(0)
                + self.cache_creation_input_tokens.unwrap_or(0)
                + self.cache_read_input_tokens.unwrap_or(0)
        })
    }
}

#[derive(Deserialize)]
pub(super) struct MessageStart {
    pub(super) usage: Option<RawUsage>,
}

#[derive(Deserialize)]
pub(super) struct MessageResponse {
    #[serde(rename = "type", default)]
    pub(super) kind: String,
    pub(super) content: Option<Vec<ContentBlockStart>>,
    pub(super) stop_reason: Option<String>,
    pub(super) usage: Option<RawUsage>,
    /// An error object; the failure classification reads its fields from the raw answer.
    pub(super) error: Option<IgnoredAny>,
}

pub(super) fn map_stop_reason(reason: &str) -> StopReason {
    match reason {
        "max_tokens" => StopReason::Length,
        "tool_use" => StopReason::ToolUse,
        "refusal" => StopReason::ContentFilter,
        _ => StopReason::Stop,
    }
}

pub(super) fn is_web_search_server_tool(name: &str) -> bool {
    matches!(name, "web_search" | "deepseek_web_search")
}
