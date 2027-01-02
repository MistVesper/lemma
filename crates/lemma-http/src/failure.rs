use std::fmt::Display;

use lemma_core::{Failure, FailureReason};

/// The service could not be reached: DNS, a refused connection, TLS, or the proxy.
pub(crate) fn unreachable(detail: impl Display) -> Failure {
    Failure::new(
        FailureReason::ProviderUnreachable,
        format!("transport: {detail}"),
    )
}

/// The service did not answer in time: connect, response-header, response-body, or stream idle
/// timeout.
pub(crate) fn timeout(detail: impl Display) -> Failure {
    Failure::new(
        FailureReason::ProviderTimeout,
        format!("transport: {detail}"),
    )
}

/// The response body stopped before its end.
pub(crate) fn interrupted(detail: String) -> Failure {
    Failure::new(FailureReason::ReplyInterrupted, detail)
}

/// The answer is not JSON.
pub(crate) fn endpoint_mismatch(detail: String) -> Failure {
    Failure::new(FailureReason::EndpointMismatch, detail)
}

/// The answer is larger than the caller accepts.
pub(crate) fn upstream_failure(detail: String) -> Failure {
    Failure::new(FailureReason::ProviderFailure, detail)
}

/// An error no user can fix.
pub(crate) fn internal(detail: String) -> Failure {
    Failure::new(FailureReason::Internal, detail)
}
