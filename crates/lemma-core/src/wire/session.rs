use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::model_choice::ModelChoice;
use crate::model_param::WebSearchMode;
use crate::param_state::ParamState;
use crate::wire::message::Message;
use crate::wire::watch_frame::TurnOutcome;

/// A session without its messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Session {
    /// Session id.
    pub id: String,
    /// Display title; empty until named.
    pub title: String,
    /// Active leaf message; absent when the session has no active path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_id: Option<String>,
    /// When the messages, the active leaf, or the directories last changed; renames and labels
    /// leave it alone.
    pub updated_at: i64,
    /// Absolute directories the session's tools work in, sorted and without duplicates; empty
    /// for the scratch directory of the session.
    pub directories: Vec<String>,
    /// User message of the running turn; absent when the session is idle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_message_id: Option<String>,
    /// Latest run that ended since the engine started; it stays while another one is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run: Option<EndedRun>,
    /// Who may change the session, as seen by the connection this is sent to.
    pub control: SessionControl,
    /// Unsent composer text; empty when none is stored.
    pub draft: String,
}

/// A run that has ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct EndedRun {
    /// How the run ended.
    pub outcome: TurnOutcome,
    /// When the run ended.
    pub ended_at: i64,
}

/// Which connection controls a session, as seen by one connection. Only that connection may
/// change the session, and closing the connection frees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SessionControl {
    /// The connection itself.
    Yours,
    /// No connection.
    Free,
    /// Another connection.
    Elsewhere,
}

/// The message tree of a session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ListMessagesReply {
    /// Every message of the tree, oldest first.
    pub messages: Vec<Message>,
    /// Active leaf message; absent when the session has no active path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_id: Option<String>,
    /// User message of the running turn; absent when the session is idle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_message_id: Option<String>,
    /// Who may change the session, as seen by the caller.
    pub control: SessionControl,
    /// Unsent composer text; empty when none is stored.
    pub draft: String,
}

/// Persisted per-session choices: the model, web search mode, and per-model parameter states.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SessionSettings {
    /// Selected model for this session; absent falls back to the latest reply model or engine
    /// default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelChoice>,
    /// Chosen web search mode; absent selects the model default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_search_mode: Option<WebSearchMode>,
    /// Parameter states keyed by `<endpoint_id>/<model_id>`, then parameter key.
    #[serde(default)]
    pub params: HashMap<String, HashMap<String, ParamState>>,
}
