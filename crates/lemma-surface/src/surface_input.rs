use lemma_core::wire::{Reply, Session, SessionFrame};
use lemma_core::{TurnParams, WebSearchMode};
use serde::{Deserialize, Serialize};

use crate::client_failure::ClientFailure;
use crate::model_choice::ModelChoice;

/// A user action, or the result of a [`SurfaceEffect`](crate::SurfaceEffect).
///
/// A result whose ticket is no longer awaited changes nothing. A [`Regenerate`](Self::Regenerate)
/// with a target, [`SelectLeaf`](Self::SelectLeaf), [`Rewind`](Self::Rewind), or
/// [`SetLabel`](Self::SetLabel) the session cannot take in its current state changes nothing
/// either: [`SurfaceOutput::rejected`](crate::SurfaceOutput::rejected) names the reason, and a
/// [`SurfaceEffect::Notify`](crate::SurfaceEffect::Notify) tells the user unless the messages are
/// not loaded, which the phase already shows. Every other action that has nothing to do is
/// accepted without an effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SurfaceInput {
    /// Loads the session: the first input of a surface, the retry after
    /// [`SurfacePhase::LoadFailed`](crate::SurfacePhase::LoadFailed), and the refresh of an idle
    /// session.
    Load,
    /// Sends a message: it starts a turn, under the rewound question when one is pending, or
    /// waits for the running turn to end. It is held while a call decides what it attaches to.
    Submit(SubmitInput),
    /// Sends a message that interrupts the running turn; it starts a turn when none runs.
    Steer(SubmitInput),
    /// Asks a question again as a sibling of the original, restoring a pending rewind first.
    Regenerate(RegenerateInput),
    /// Stops the running turn, which stays open until the watch delivers its end.
    Stop,
    /// Makes the message with this id the active leaf, restoring a pending rewind first.
    SelectLeaf(String),
    /// Moves the active leaf above a question so that the next message replaces it.
    Rewind(RewindInput),
    /// Restores the leaf and the draft from before the first pending rewind.
    CancelRewind,
    /// Sets the branch label of a message.
    SetLabel(LabelInput),
    /// Opens the detail of the step with this id, or closes the open one.
    Inspect(Option<String>),
    /// The session list delivered a new row of the session; other sessions are ignored.
    Listed(Session),
    /// Takes control of the observed session from whichever client has it.
    TakeControl,
    /// Leaves the session: restores a pending rewind, drops every ticket, and frees the session
    /// if this client controls it. While the first load is unanswered, its ticket stays awaited
    /// instead, and a late reply that gives this client control frees the session then.
    Close,
    /// A call was answered.
    CallReplied(CallReply),
    /// A call failed.
    CallFailed(EffectFailure),
    /// A watch delivered a frame.
    FrameArrived(WatchBatch),
    /// The watch with this ticket ended without a failure.
    WatchEnded(i32),
    /// A watch failed.
    WatchFailed(EffectFailure),
    /// The delay with this ticket passed.
    RetryElapsed(i32),
}

/// A message to send.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SubmitInput {
    /// Message text; a blank message is not sent.
    pub text: String,
    /// What the turn runs on; without one nothing is sent and the text returns to the composer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TurnTarget>,
}

/// The model a turn runs on with its web search and request parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct TurnTarget {
    /// The selected model.
    pub choice: ModelChoice,
    /// Web search of the turn.
    pub web_search_mode: WebSearchMode,
    /// Request parameters of the turn.
    pub params: TurnParams,
}

/// A question to ask again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RegenerateInput {
    /// User message id of the question.
    pub question_id: String,
    /// What the new turn runs on; without one nothing is sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TurnTarget>,
}

/// A question to replace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RewindInput {
    /// User message id of the question.
    pub question_id: String,
    /// Current composer text, kept until the rewind ends; later rewinds keep the first one.
    pub draft: String,
}

/// A branch label to store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct LabelInput {
    /// Message to label.
    pub message_id: String,
    /// Label, stored without surrounding whitespace; a blank one clears it.
    pub label: String,
}

/// The answer to a [`SurfaceEffect::Call`](crate::SurfaceEffect::Call).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CallReply {
    /// Ticket of the call.
    pub ticket: i32,
    /// The engine's reply.
    pub reply: Box<Reply>,
}

/// The failure of a call or a watch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct EffectFailure {
    /// Ticket of the call or watch.
    pub ticket: i32,
    /// Why it failed.
    pub failure: ClientFailure,
}

/// One frame of a [`SurfaceEffect::Watch`](crate::SurfaceEffect::Watch).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct WatchBatch {
    /// Ticket of the watch.
    pub ticket: i32,
    /// The delivered frame.
    pub frame: SessionFrame,
}
