use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Event {
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) output_index: Option<usize>,
    pub(super) item_id: Option<String>,
    pub(super) delta: Option<String>,
    pub(super) item: Option<OutputItem>,
    pub(super) response: Option<ResponseSnapshot>,
    pub(super) error: Option<ApiError>,
    pub(super) message: Option<String>,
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
}

#[derive(Deserialize)]
pub(super) struct SummaryPart {
    pub(super) text: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ResponseSnapshot {
    pub(super) status: Option<String>,
    pub(super) usage: Option<RawUsage>,
    pub(super) incomplete_details: Option<IncompleteDetails>,
    pub(super) error: Option<ApiError>,
}

#[derive(Deserialize)]
pub(super) struct RawUsage {
    pub(super) input_tokens: Option<i64>,
    pub(super) output_tokens: Option<i64>,
}

#[derive(Deserialize)]
pub(super) struct IncompleteDetails {
    pub(super) reason: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ApiError {
    pub(super) message: Option<String>,
}
