use lemma_core::{Failure, FailureReason};
use serde::{Deserialize, Serialize};

/// Why a call or a watch failed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ClientFailure {
    /// The engine answered with this failure.
    Answered(Failure),
    /// The channel to the engine closed before an answer, so the engine may have acted.
    EngineDisconnected,
    /// No answer arrived before the client's deadline.
    RequestTimeout,
}

impl ClientFailure {
    /// Whether opening the watch again can succeed; the engine would repeat any other answer.
    pub(crate) fn clears_on_retry(&self) -> bool {
        match self {
            Self::Answered(failure) => failure.reason == FailureReason::Internal,
            Self::EngineDisconnected | Self::RequestTimeout => true,
        }
    }

    /// Whether the engine refused a change because another client controls the session.
    pub(crate) fn names_another_controller(&self) -> bool {
        matches!(
            self,
            Self::Answered(Failure {
                reason: FailureReason::SessionControlledElsewhere,
                ..
            })
        )
    }
}
