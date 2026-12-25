use lemma_core::{Failure, FailureReason};
use thiserror::Error;

/// A failed HTTP exchange: a failure the transport classified, or a non-2xx answer whose status
/// and body the caller classifies.
#[derive(Debug, Error)]
pub enum TransportError {
    /// The service was unreachable, timed out, its body failed to read, or its answer was not
    /// JSON; the protocol of the caller decides none of these.
    #[error("{}", .0.detail)]
    Classified(Failure),
    /// The service answered with `status` and `body`.
    #[error("upstream {status}: {body}")]
    Status {
        /// HTTP status of the answer.
        status: u16,
        /// Answer body, read up to the error-body cap.
        body: String,
    },
}

impl TransportError {
    /// The failure of an exchange with a service that is not a model provider: a non-2xx answer
    /// is an upstream failure no user setting repairs.
    #[must_use]
    pub fn into_upstream_failure(self) -> Failure {
        match self {
            Self::Classified(failure) => failure,
            Self::Status { .. } => Failure::new(FailureReason::ProviderFailure, self.to_string()),
        }
    }
}
