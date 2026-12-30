use lemma_core::{StopReason, Usage};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;

#[derive(Deserialize)]
pub(super) struct Chunk {
    #[serde(default)]
    pub(super) candidates: Vec<Candidate>,
    #[serde(rename = "usageMetadata")]
    pub(super) usage: Option<UsageMeta>,
    #[serde(rename = "promptFeedback")]
    pub(super) prompt_feedback: Option<PromptFeedback>,
    /// An error object; the failure classification reads its fields from the raw answer.
    pub(super) error: Option<IgnoredAny>,
}

#[derive(Deserialize)]
pub(super) struct PromptFeedback {
    #[serde(rename = "blockReason")]
    pub(super) block_reason: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Candidate {
    pub(super) content: Option<Content>,
    #[serde(rename = "finishReason")]
    pub(super) finish_reason: Option<String>,
    #[serde(rename = "finishMessage")]
    pub(super) finish_message: Option<String>,
    #[serde(rename = "groundingMetadata")]
    pub(super) grounding: Option<GroundingMeta>,
    #[serde(rename = "urlContextMetadata")]
    pub(super) url_context: Option<UrlContextMeta>,
}

#[derive(Deserialize)]
pub(super) struct GroundingMeta {
    #[serde(default, rename = "webSearchQueries")]
    pub(super) queries: Vec<String>,
    #[serde(default, rename = "groundingChunks")]
    pub(super) chunks: Vec<GroundingChunk>,
}

#[derive(Deserialize)]
pub(super) struct GroundingChunk {
    pub(super) web: Option<GroundingWeb>,
}

#[derive(Deserialize)]
pub(super) struct GroundingWeb {
    pub(super) uri: Option<String>,
    pub(super) title: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct UrlContextMeta {
    #[serde(default, rename = "urlMetadata")]
    pub(super) url_metadata: Vec<UrlEntry>,
}

#[derive(Deserialize)]
pub(super) struct UrlEntry {
    #[serde(rename = "retrievedUrl")]
    pub(super) retrieved_url: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Content {
    #[serde(default)]
    pub(super) parts: Vec<Part>,
}

#[derive(Deserialize)]
pub(super) struct Part {
    pub(super) text: Option<String>,
    #[serde(default)]
    pub(super) thought: bool,
    #[serde(rename = "thoughtSignature")]
    pub(super) thought_signature: Option<String>,
    #[serde(rename = "functionCall")]
    pub(super) function_call: Option<FunctionCall>,
    #[serde(rename = "toolCall")]
    pub(super) tool_call: Option<ServerToolCall>,
}

#[derive(Deserialize)]
pub(super) struct FunctionCall {
    pub(super) id: Option<String>,
    pub(super) name: String,
    #[serde(default)]
    pub(super) args: Value,
}

#[derive(Deserialize)]
pub(super) struct ServerToolCall {
    pub(super) args: Option<Value>,
}

#[derive(Deserialize)]
pub(super) struct UsageMeta {
    #[serde(rename = "promptTokenCount")]
    prompt: Option<i64>,
    #[serde(rename = "toolUsePromptTokenCount")]
    tool_use_prompt: Option<i64>,
    #[serde(rename = "cachedContentTokenCount")]
    cached_content: Option<i64>,
    #[serde(rename = "candidatesTokenCount")]
    candidates: Option<i64>,
    #[serde(rename = "thoughtsTokenCount")]
    thoughts: Option<i64>,
}

impl From<UsageMeta> for Usage {
    fn from(u: UsageMeta) -> Self {
        let count = |tokens: Option<i64>| tokens.unwrap_or(0).max(0);
        Self {
            input: count(u.prompt) + count(u.tool_use_prompt),
            output: count(u.candidates) + count(u.thoughts),
            cache_read: u.cached_content.filter(|&n| n >= 0),
            cache_write: None,
            reasoning: u.thoughts.filter(|&n| n >= 0),
        }
    }
}

/// The stop reason of a finished reply, or `None` for a reason that means Gemini gave the
/// reply up, such as `MALFORMED_FUNCTION_CALL`.
pub(super) fn map_finish_reason(reason: &str) -> Option<StopReason> {
    match reason {
        "STOP" => Some(StopReason::Stop),
        "MAX_TOKENS" => Some(StopReason::Length),
        "SAFETY"
        | "RECITATION"
        | "BLOCKLIST"
        | "PROHIBITED_CONTENT"
        | "SPII"
        | "IMAGE_SAFETY"
        | "IMAGE_PROHIBITED_CONTENT"
        | "IMAGE_RECITATION" => Some(StopReason::ContentFilter),
        _ => None,
    }
}
