use serde::{Deserialize, Serialize};

use crate::client_failure::ClientFailure;
use crate::failure_action::FailureAction;
use crate::model_choice::ModelChoice;

/// The notice above the composer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DockView {
    /// The next message replaces an earlier question;
    /// [`SurfaceInput::CancelRewind`](crate::SurfaceInput::CancelRewind) undoes this.
    Rewinding,
    /// The last turn on the active path failed.
    TurnFailed(FailedTurn),
}

/// A failed turn and what the user can do about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FailedTurn {
    /// User message id to regenerate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_id: Option<String>,
    /// Why the turn failed.
    pub failure: ClientFailure,
    /// Actions that can resolve the failure, most recommended first.
    pub actions: Vec<FailureAction>,
    /// Model that failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelChoice>,
}
