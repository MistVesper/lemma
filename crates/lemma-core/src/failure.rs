use serde::{Deserialize, Serialize};

use crate::field_violation::FieldViolation;

/// A user-facing failure, stored on failed replies and returned with every engine error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Failure {
    /// Cause that selects the localized text.
    pub reason: FailureReason,
    /// English diagnostic; empty when the reason says everything.
    pub detail: String,
}

/// Cause of a [`Failure`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FailureReason {
    /// Request fields broke these rules, in form order.
    InvalidFields(Vec<FieldViolation>),
    /// The conversation plus the next request exceeds the model's context window.
    ContextLimit,
    /// The provider rejected the request without a more specific reason.
    ProviderRejected,
    /// The session does not exist.
    SessionNotFound,
    /// The provider does not exist.
    ProviderNotFound,
    /// The message does not exist.
    MessageNotFound,
    /// The session directory is missing or not an absolute directory.
    DirectoryNotFound,
    /// The directory is the engine's data directory or a protected path inside it, which is
    /// every path outside `workspaces/<name>`.
    DataDirForbidden,
    /// The workspace does not exist.
    WorkspaceNotFound,
    /// A session is bound to the workspace or a directory inside it.
    WorkspaceInUse,
    /// The model is absent from its provider's list or unknown to the provider.
    ModelNotFound,
    /// The session already has a running turn.
    SessionBusy,
    /// Another connection controls the session.
    SessionControlledElsewhere,
    /// Enabling the provider requires a saved API key.
    ApiKeyRequired,
    /// The provider's answer does not match its API format.
    EndpointMismatch,
    /// The provider rejected the API key.
    ApiKeyInvalid,
    /// The provider refused access: account permissions, region, or billing.
    ProviderDenied,
    /// The provider throttled requests; retrying later succeeds.
    RateLimited,
    /// The account's credit, quota, or spend limit is used up.
    QuotaExhausted,
    /// The provider throttled requests without naming a rate or a quota.
    RateOrQuota,
    /// The provider could not be reached: DNS, refused connection, TLS, or proxy.
    ProviderUnreachable,
    /// The provider reported an internal failure or overload.
    ProviderFailure,
    /// The provider did not answer in time.
    ProviderTimeout,
    /// The reply stopped before its end.
    ReplyInterrupted,
    /// An error no user can fix.
    Internal,
}

impl Failure {
    /// Creates a failure caused by `reason` with its English diagnostic.
    #[must_use]
    pub fn new(reason: FailureReason, detail: String) -> Self {
        Self { reason, detail }
    }
}
