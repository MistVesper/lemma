use lemma_core::{StopReason, Usage};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

use crate::error;
use crate::model_error::ModelError;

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

impl ContentBlockStart {
    /// Takes the id and name of a `tool_use` block, without which its result cannot be sent back.
    pub(super) fn take_tool_identity(&mut self) -> Result<(String, String), ModelError> {
        let id = self.id.take().filter(|id| !id.is_empty());
        let name = self.name.take().filter(|name| !name.is_empty());
        id.zip(name).ok_or_else(|| {
            error::endpoint_mismatch("anthropic tool_use block missing id or name".to_owned())
        })
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
pub(super) struct RawUsage {
    input_tokens: Option<i64>,
    cache_creation_input_tokens: Option<i64>,
    cache_read_input_tokens: Option<i64>,
    output_tokens: Option<i64>,
}

impl RawUsage {
    /// Takes every counter `later` reports and keeps the ones it leaves out.
    pub(super) fn merge(&mut self, later: Self) {
        self.input_tokens = later.input_tokens.or(self.input_tokens);
        self.cache_creation_input_tokens = later
            .cache_creation_input_tokens
            .or(self.cache_creation_input_tokens);
        self.cache_read_input_tokens = later
            .cache_read_input_tokens
            .or(self.cache_read_input_tokens);
        self.output_tokens = later.output_tokens.or(self.output_tokens);
    }

    /// The usage of the generation, `None` when no counter was reported. `input_tokens`
    /// leaves out cached tokens, which count towards the total input.
    pub(super) fn usage(self) -> Option<Usage> {
        let input = [
            self.input_tokens,
            self.cache_creation_input_tokens,
            self.cache_read_input_tokens,
        ];
        let reported = input
            .iter()
            .chain([&self.output_tokens])
            .any(Option::is_some);
        reported.then(|| Usage {
            input: input.into_iter().flatten().map(|n| n.max(0)).sum(),
            output: self.output_tokens.unwrap_or(0).max(0),
            cache_read: self.cache_read_input_tokens.filter(|&n| n >= 0),
            cache_write: self.cache_creation_input_tokens.filter(|&n| n >= 0),
            reasoning: None,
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
