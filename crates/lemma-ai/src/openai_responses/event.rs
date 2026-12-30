use lemma_core::Usage;
use serde::Deserialize;
use serde::de::IgnoredAny;

#[derive(Deserialize)]
pub(super) struct Event {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) output_index: Option<u32>,
    pub(super) item_id: Option<String>,
    pub(super) delta: Option<String>,
    pub(super) item: Option<OutputItem>,
    pub(super) annotation: Option<RawAnnotation>,
    pub(super) response: Option<ResponseSnapshot>,
}

#[derive(Deserialize)]
pub(super) struct OutputItem {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) id: Option<String>,
    pub(super) call_id: Option<String>,
    pub(super) name: Option<String>,
    pub(super) arguments: Option<String>,
    pub(super) encrypted_content: Option<String>,
    #[serde(default)]
    pub(super) summary: Vec<SummaryPart>,
    #[serde(default)]
    pub(super) content: Vec<MessageContentPart>,
    pub(super) action: Option<WebSearchAction>,
}

#[derive(Deserialize)]
pub(super) struct SummaryPart {
    pub(super) text: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct MessageContentPart {
    pub(super) text: Option<String>,
    pub(super) refusal: Option<String>,
    #[serde(default)]
    pub(super) annotations: Vec<RawAnnotation>,
}

#[derive(Deserialize)]
pub(super) struct WebSearchAction {
    pub(super) query: Option<String>,
    pub(super) url: Option<String>,
    #[serde(default)]
    pub(super) sources: Vec<RawWebSource>,
}

#[derive(Deserialize)]
pub(super) struct RawWebSource {
    pub(super) url: Option<String>,
    pub(super) title: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct RawAnnotation {
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) url: Option<String>,
    pub(super) title: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ResponseSnapshot {
    pub(super) status: Option<String>,
    pub(super) usage: Option<RawUsage>,
    pub(super) incomplete_details: Option<IncompleteDetails>,
    /// An error object; the failure classification reads its fields from the raw answer.
    pub(super) error: Option<IgnoredAny>,
    pub(super) output: Option<Vec<OutputItem>>,
}

#[derive(Deserialize)]
pub(super) struct RawUsage {
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    input_tokens_details: Option<InputTokensDetails>,
    output_tokens_details: Option<OutputTokensDetails>,
}

#[derive(Deserialize)]
struct InputTokensDetails {
    cached_tokens: Option<i64>,
}

#[derive(Deserialize)]
struct OutputTokensDetails {
    reasoning_tokens: Option<i64>,
}

impl From<RawUsage> for Usage {
    fn from(raw: RawUsage) -> Self {
        Self {
            input: raw.input_tokens.unwrap_or(0).max(0),
            output: raw.output_tokens.unwrap_or(0).max(0),
            cache_read: raw
                .input_tokens_details
                .and_then(|details| details.cached_tokens)
                .filter(|&n| n >= 0),
            cache_write: None,
            reasoning: raw
                .output_tokens_details
                .and_then(|details| details.reasoning_tokens)
                .filter(|&n| n >= 0),
        }
    }
}

#[derive(Deserialize)]
pub(super) struct IncompleteDetails {
    pub(super) reason: Option<String>,
}
