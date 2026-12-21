#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt::Display;

use lemma_core::failure;
use lemma_core::{ApiFormat, ModelError};
use lemma_proto::lemma::v1::{
    Failure, failed_precondition, invalid_argument, not_found, permission_denied,
    resource_exhausted, unauthenticated, unavailable,
};
use serde_json::Value;

use crate::adapter::error_fields::ErrorFields;
use crate::adapter::http_transport::TransportError;

/// Classifies one provider answer that reports an error: a non-2xx `status` with its `body`, or
/// the `body` of a 2xx answer that carries an error object or a mid-stream error event. An
/// answer without a status takes the one its error object repeats (the Gemini `error.code`).
///
/// Rows apply in this order and the first match wins: a Gemini `API_KEY_INVALID` reason; the
/// unauthenticated statuses and kinds; the denied statuses and kinds; the Gemini
/// `FAILED_PRECONDITION` status; a model the provider does not know; the remaining 404 answers;
/// the context limit; an exhausted quota; a rate limit; an unclassified 429; the rejected
/// requests; and the provider timeouts. Every other answer is a provider failure.
pub(crate) fn classify(format: ApiFormat, status: Option<u16>, body: &str) -> ModelError {
    let fields = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| ErrorFields::of(format, &value));
    let status = status.or_else(|| fields.as_ref().and_then(|fields| fields.http_status));
    let detail = match status {
        Some(status) => format!("upstream {status}: {body}"),
        None => format!("upstream error: {body}"),
    };
    ModelError::new(row(status, fields.as_ref(), detail))
}

/// Classifies the error a 2xx answer reports in its raw `body`.
pub(crate) fn classify_bytes(format: ApiFormat, body: &[u8]) -> ModelError {
    classify(format, None, &String::from_utf8_lossy(body))
}

/// Classifies a failed HTTP exchange with a provider of `format`.
pub(crate) fn transport(format: ApiFormat, error: TransportError) -> ModelError {
    match error {
        TransportError::Classified(error) => error,
        TransportError::Status { status, body } => classify(format, Some(status), &body),
    }
}

/// Classifies a failed HTTP exchange with a service that is not a provider: a non-2xx answer is
/// an upstream failure no user setting repairs.
pub(crate) fn upstream_transport(error: TransportError) -> ModelError {
    match error {
        TransportError::Classified(error) => error,
        TransportError::Status { status, body } => {
            upstream_failure(format!("upstream {status}: {body}"))
        }
    }
}

/// The provider could not be reached: DNS, a refused connection, TLS, or the proxy.
pub(crate) fn unreachable(detail: impl Display) -> ModelError {
    ModelError::new(failure::unavailable(
        unavailable::Reason::ProviderUnreachable,
        format!("transport: {detail}"),
    ))
}

/// The provider did not answer in time: connect, response-header, or stream idle timeout.
pub(crate) fn timeout(detail: impl Display) -> ModelError {
    ModelError::new(failure::unavailable(
        unavailable::Reason::ProviderTimeout,
        format!("transport: {detail}"),
    ))
}

/// The reply stopped before its end: a body read failure or a missing terminal event.
pub(crate) fn interrupted(detail: String) -> ModelError {
    ModelError::new(failure::unavailable(
        unavailable::Reason::ReplyInterrupted,
        detail,
    ))
}

/// The answer does not match the API format: a wrong base URL, format, or model ID.
pub(crate) fn endpoint_mismatch(detail: String) -> ModelError {
    ModelError::new(failure::failed_precondition(
        failed_precondition::Reason::EndpointMismatch,
        detail,
    ))
}

/// A failure of an upstream service that is not a provider call.
pub(crate) fn upstream_failure(detail: String) -> ModelError {
    ModelError::new(failure::unavailable(
        unavailable::Reason::ProviderFailure,
        detail,
    ))
}

/// A violation of the protocol Lemma's own adapters speak.
pub(crate) fn internal(detail: String) -> ModelError {
    ModelError::new(failure::internal(detail))
}

fn row(status: Option<u16>, fields: Option<&ErrorFields>, detail: String) -> Failure {
    let kind = fields.and_then(|fields| fields.kind.as_deref());
    let code = fields.and_then(|fields| fields.code.as_deref());
    let reason = |name: &str| {
        fields.is_some_and(|fields| fields.reasons.iter().any(|reason| reason == name))
    };
    if kind == Some("INVALID_ARGUMENT") && reason("API_KEY_INVALID") {
        return failure::unauthenticated(unauthenticated::Reason::ApiKeyInvalid, detail);
    }
    if status == Some(401)
        || kind == Some("authentication_error")
        || kind == Some("UNAUTHENTICATED")
    {
        return failure::unauthenticated(unauthenticated::Reason::ApiKeyInvalid, detail);
    }
    if status == Some(403) || kind == Some("permission_error") || kind == Some("PERMISSION_DENIED")
    {
        return failure::permission_denied(permission_denied::Reason::ProviderDenied, detail);
    }
    if kind == Some("FAILED_PRECONDITION") {
        return failure::permission_denied(permission_denied::Reason::ProviderDenied, detail);
    }
    if status_allows(status, 404) && code == Some("model_not_found") {
        return failure::not_found(not_found::Resource::Model, detail);
    }
    if status == Some(404) || kind == Some("not_found_error") || kind == Some("NOT_FOUND") {
        return failure::failed_precondition(failed_precondition::Reason::EndpointMismatch, detail);
    }
    if status_allows(status, 400) && code == Some("context_length_exceeded") {
        return failure::invalid_argument(invalid_argument::Reason::ContextLimit, detail);
    }
    if status == Some(402)
        || kind == Some("billing_error")
        || (status_allows(status, 429) && code.is_some_and(is_quota_code))
    {
        return failure::resource_exhausted(resource_exhausted::Reason::QuotaExhausted, detail);
    }
    if (status_allows(status, 429) && code.is_some_and(is_rate_limit_code))
        || kind == Some("rate_limit_error")
    {
        return failure::resource_exhausted(resource_exhausted::Reason::RateLimited, detail);
    }
    if status == Some(429) || kind == Some("RESOURCE_EXHAUSTED") {
        return failure::resource_exhausted(resource_exhausted::Reason::RateOrQuota, detail);
    }
    if matches!(status, Some(400 | 409 | 413 | 422))
        || kind == Some("invalid_request_error")
        || kind == Some("INVALID_ARGUMENT")
        || status.is_some_and(|status| (400..500).contains(&status))
    {
        return failure::invalid_argument(invalid_argument::Reason::ProviderRejected, detail);
    }
    if status == Some(504) || kind == Some("timeout_error") || kind == Some("DEADLINE_EXCEEDED") {
        return failure::unavailable(unavailable::Reason::ProviderTimeout, detail);
    }
    failure::unavailable(unavailable::Reason::ProviderFailure, detail)
}

/// Whether a status-qualified row applies: the answer carries `expected`, or it reports the
/// error inside a 2xx answer, where no status decides.
fn status_allows(status: Option<u16>, expected: u16) -> bool {
    status.is_none_or(|status| status == expected)
}

/// The codes that name an exhausted credit, quota, or spend limit.
fn is_quota_code(code: &str) -> bool {
    matches!(
        code,
        "insufficient_quota"
            | "credit_balance_exhausted"
            | "organization_usage_limit_exceeded"
            | "enforced_spend_limit_reached"
            | "contract_spend_limit_reached"
    ) || code.ends_with("_spend_limit_exceeded")
}

/// The codes that name a request rate the provider throttled.
fn is_rate_limit_code(code: &str) -> bool {
    matches!(
        code,
        "rate_limit_exceeded" | "slow_down" | "ramp_limit_exceeded"
    )
}
