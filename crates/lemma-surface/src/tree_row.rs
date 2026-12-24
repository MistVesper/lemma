use lemma_core::Failure;
use serde::{Deserialize, Serialize};

/// One row of the session tree: a question, or a reply together with its tool results and the
/// replies that follow it without a fork.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct TreeRow {
    /// Id of the last message the row stands for.
    pub id: String,
    /// Who wrote the row.
    pub kind: TreeRowKind,
    /// What the row says.
    pub title: TreeTitle,
    /// Branch label, when the user assigned one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Model of the row's last reply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// When the question, or the row's last reply, was created.
    pub created_at: i64,
    /// Fork lines left of the row, outermost first; one per fork above it.
    pub rails: Vec<TreeRail>,
    /// Whether a line joins the row to the one above it.
    pub has_top_spine: bool,
    /// Whether the active path runs through the row.
    pub on_path: bool,
    /// Whether nothing follows the row.
    pub is_leaf: bool,
}

/// Who wrote a [`TreeRow`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum TreeRowKind {
    /// The user.
    Question,
    /// The model.
    Answer,
}

/// What a [`TreeRow`] says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum TreeTitle {
    /// The message text, or the model id of a reply without any.
    Text(String),
    /// Why a reply without text failed.
    Failed(Failure),
}

/// One column of the fork lines left of a [`TreeRow`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum TreeRail {
    /// A line with a branch to this row.
    Tee,
    /// A line passing by to a later branch.
    Bar,
    /// No line: the last branch is above.
    Empty,
}
