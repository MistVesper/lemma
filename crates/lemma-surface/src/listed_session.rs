use lemma_core::wire::Session;
use serde::{Deserialize, Serialize};

/// A row of the session list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ListedSession {
    /// The listed session.
    pub session: Session,
    /// What the user should notice; absent for a session without news.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<SessionMarker>,
}

/// What the user should notice about a listed session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SessionMarker {
    /// A turn is running.
    Running,
    /// A run completed while the session was not open.
    Finished,
    /// A run failed while the session was not open.
    Failed,
}
