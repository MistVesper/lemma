use lemma_core::{StopReason, Usage};
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
pub(super) struct StreamChunk {
    #[serde(default, deserialize_with = "null_as_default")]
    pub(super) choices: Vec<StreamChoice>,
    pub(super) usage: Option<RawUsage>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub(super) web_search: Vec<RawGlmWebSearch>,
    /// An error object; the failure classification reads its fields from the raw answer.
    pub(super) error: Option<IgnoredAny>,
}

#[derive(Deserialize)]
pub(super) struct StreamChoice {
    #[serde(alias = "message")]
    pub(super) delta: Option<StreamDelta>,
    pub(super) finish_reason: Option<String>,
    /// Usage of the generation, which Kimi reports here instead of on the chunk.
    pub(super) usage: Option<RawUsage>,
}

#[derive(Deserialize)]
pub(super) struct StreamDelta {
    pub(super) content: Option<String>,
    pub(super) reasoning_content: Option<String>,
    pub(super) reasoning: Option<String>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub(super) tool_calls: Vec<RawToolCall>,
    #[serde(default, deserialize_with = "null_as_default")]
    pub(super) annotations: Vec<RawAnnotation>,
}

#[derive(Deserialize)]
pub(super) struct RawAnnotation {
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) url_citation: Option<RawUrlCitation>,
    pub(super) url: Option<String>,
    pub(super) title: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct RawUrlCitation {
    pub(super) url: Option<String>,
    pub(super) title: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct RawGlmWebSearch {
    pub(super) title: Option<String>,
    pub(super) link: Option<String>,
    pub(super) content: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct RawToolCall {
    pub(super) index: Option<u32>,
    pub(super) id: Option<String>,
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) function: Option<RawFunction>,
}

#[derive(Deserialize)]
pub(super) struct RawFunction {
    pub(super) name: Option<String>,
    pub(super) arguments: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct RawUsage {
    prompt_tokens: i64,
    completion_tokens: i64,
    prompt_tokens_details: Option<PromptTokensDetails>,
    completion_tokens_details: Option<CompletionTokensDetails>,
    /// DeepSeek's name for `prompt_tokens_details.cached_tokens`.
    prompt_cache_hit_tokens: Option<i64>,
}

#[derive(Default, Deserialize)]
struct PromptTokensDetails {
    cached_tokens: Option<i64>,
    cache_creation_input_tokens: Option<i64>,
}

#[derive(Deserialize)]
struct CompletionTokensDetails {
    reasoning_tokens: Option<i64>,
}

impl From<RawUsage> for Usage {
    fn from(raw: RawUsage) -> Self {
        let prompt = raw.prompt_tokens_details.unwrap_or_default();
        Self {
            input: raw.prompt_tokens.max(0),
            output: raw.completion_tokens.max(0),
            cache_read: prompt
                .cached_tokens
                .filter(|&n| n >= 0)
                .or(raw.prompt_cache_hit_tokens)
                .filter(|&n| n >= 0),
            cache_write: prompt.cache_creation_input_tokens.filter(|&n| n >= 0),
            reasoning: raw
                .completion_tokens_details
                .and_then(|details| details.reasoning_tokens)
                .filter(|&n| n >= 0),
        }
    }
}

/// Reads an explicit `null` like an absent field, which compatible APIs send for empty lists.
fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

pub(super) fn map_finish_reason(reason: &str) -> StopReason {
    match reason {
        "length" => StopReason::Length,
        "tool_calls" => StopReason::ToolUse,
        "content_filter" => StopReason::ContentFilter,
        _ => StopReason::Stop,
    }
}
