use lemma_core::Usage;
use serde::{Deserialize, Serialize};

use crate::client_failure::ClientFailure;
use crate::composer_control::ComposerControl;
use crate::dock_view::DockView;
use crate::edit_availability::EditAvailability;
use crate::model_choice::ModelChoice;

/// What the client shows around the turn list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SurfaceStatus {
    /// Whether the session is loaded.
    pub phase: SurfacePhase,
    /// Whether the user can write in the composer.
    pub control: ComposerControl,
    /// Whether the session takes edits of its branches. A label needs only a loaded session this
    /// client controls.
    pub edit: EditAvailability,
    /// The active run; absent while the session is idle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<RunView>,
    /// The notice above the composer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dock: Option<DockView>,
    /// Number of paths from a root to a message without children.
    pub path_count: i32,
    /// Grows whenever [`SessionSurface::tree`](crate::SessionSurface::tree) may have changed.
    pub tree_revision: i32,
    /// Model of the latest reply on the active path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_model: Option<ModelChoice>,
    /// Prompt tokens of the latest settled reply on the active path that reported them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_tokens: Option<i64>,
    /// Tokens of every settled reply in the session, on any path; absent while none reported
    /// them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_usage: Option<Usage>,
}

/// Whether the session is loaded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SurfacePhase {
    /// The messages have not arrived.
    Loading,
    /// The messages are loaded.
    Ready,
    /// The messages could not be loaded; [`SurfaceInput::Load`](crate::SurfaceInput::Load) tries
    /// again.
    LoadFailed(ClientFailure),
}

/// The active run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RunView {
    /// When the question of the open turn was asked; absent between two turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
    /// Name of the first running tool; absent while the model works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running_tool: Option<String>,
    /// Whether the model writes its reply: text follows the latest step of the open turn, and no
    /// step runs.
    pub replying: bool,
    /// Number of messages waiting for the open turn.
    pub queued_count: i32,
    /// Whether the watch broke and no frame has arrived since.
    pub reconnecting: bool,
}
