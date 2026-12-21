use lemma_core::StopReason;
use serde::Deserialize;
use serde::de::IgnoredAny;

#[derive(Deserialize)]
pub(super) struct StreamChunk {
    #[serde(default)]
    pub(super) choices: Vec<StreamChoice>,
    pub(super) usage: Option<RawUsage>,
    #[serde(default)]
    pub(super) web_search: Vec<RawGlmWebSearch>,
    /// An error object; the failure classification reads its fields from the raw answer.
    pub(super) error: Option<IgnoredAny>,
}

#[derive(Deserialize)]
pub(super) struct StreamChoice {
    #[serde(alias = "message")]
    pub(super) delta: Option<StreamDelta>,
    pub(super) finish_reason: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct StreamDelta {
    pub(super) content: Option<String>,
    pub(super) reasoning_content: Option<String>,
    pub(super) reasoning: Option<String>,
    #[serde(default)]
    pub(super) tool_calls: Vec<RawToolCall>,
    #[serde(default)]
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
    pub(super) prompt_tokens: i64,
    pub(super) completion_tokens: i64,
}

pub(super) fn map_finish_reason(reason: &str) -> StopReason {
    match reason {
        "length" => StopReason::Length,
        "tool_calls" => StopReason::ToolUse,
        "content_filter" => StopReason::ContentFilter,
        _ => StopReason::Stop,
    }
}
