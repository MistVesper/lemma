use lemma_core::wire::WebSearchSource;
use serde::{Deserialize, Serialize};

/// Full content of an inspected step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum StepDetail {
    /// Markdown text of the thinking.
    Prose(String),
    /// Content of a file.
    Code(CodeDetail),
    /// Results of a web search.
    Web(WebDetail),
    /// Plain text a tool printed or returned. While the tool runs, only the first and last 32 KiB
    /// are kept, with a line counting the omitted bytes in between.
    Output(String),
}

/// Content of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CodeDetail {
    /// The content.
    pub code: String,
    /// Language to highlight, when the file name tells it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

/// Results of a web search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct WebDetail {
    /// Remark of the web backend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Found pages.
    pub sources: Vec<WebSearchSource>,
}

/// A change of the inspected step's detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DetailPatch {
    /// Show this detail.
    Replace(StepDetail),
    /// Append this text to the shown [`StepDetail::Prose`] or [`StepDetail::Output`].
    Append(String),
}
