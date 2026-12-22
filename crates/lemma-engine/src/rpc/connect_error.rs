#![deny(clippy::wildcard_enum_match_arm)]

use connectrpc::{ConnectError, ErrorCode, ErrorDetail};
use lemma_core::{Failure, FailureReason, Field, FieldRule, FieldViolation};
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::failure::Kind;

use crate::failure_log;
use crate::rpc::failure_mapping;

const FAILURE_TYPE: &str = "lemma.v1.Failure";

/// The failure for a request the engine rejects because of `reason`.
pub(crate) fn rejected(reason: FailureReason, detail: String) -> ConnectError {
    error(&Failure::new(reason, detail))
}

/// The failure for one field of a request that broke `rule`.
pub(crate) fn field_violation(field: Field, rule: FieldRule) -> ConnectError {
    let violations = vec![FieldViolation::new(field, rule)];
    rejected(FailureReason::InvalidFields(violations), String::new())
}

/// The failure for a saved API key the engine can no longer read, recorded as one error event.
pub(crate) fn unreadable_key(detail: String) -> ConnectError {
    let failure = Failure::new(FailureReason::ApiKeyUnreadable, detail);
    failure_log::log(&failure, "rpc failed on unreadable data");
    error(&failure)
}

/// The failure for an error no user can fix, recorded as one error event.
pub(crate) fn internal(detail: String) -> ConnectError {
    let failure = Failure::new(FailureReason::Internal, detail);
    failure_log::log(&failure, "rpc failed with an internal error");
    error(&failure)
}

/// The failure a provider call was classified as, recorded as one error event.
pub(crate) fn provider(classified: &Failure) -> ConnectError {
    failure_log::log(classified, "rpc failed on a provider failure");
    error(classified)
}

/// Builds the Connect error that carries `failure` as its only `lemma.v1.Failure`
/// detail, under the Connect code the failure's kind names.
fn error(failure: &Failure) -> ConnectError {
    let kind = failure_mapping::kind_to_proto(&failure.reason);
    let code = code(&kind);
    let message = if failure.detail.is_empty() {
        summary(&kind)
    } else {
        failure.detail.clone()
    };
    let detail = v1::Failure {
        kind: Some(kind),
        detail: failure.detail.clone(),
        ..Default::default()
    };
    ConnectError::new(code, message).with_detail(ErrorDetail::from_message(FAILURE_TYPE, &detail))
}

fn code(kind: &Kind) -> ErrorCode {
    match kind {
        Kind::InvalidArgument(_) => ErrorCode::InvalidArgument,
        Kind::NotFound(_) => ErrorCode::NotFound,
        Kind::FailedPrecondition(_) => ErrorCode::FailedPrecondition,
        Kind::Unauthenticated(_) => ErrorCode::Unauthenticated,
        Kind::PermissionDenied(_) => ErrorCode::PermissionDenied,
        Kind::ResourceExhausted(_) => ErrorCode::ResourceExhausted,
        Kind::Unavailable(_) => ErrorCode::Unavailable,
        Kind::DataLoss(_) => ErrorCode::DataLoss,
        Kind::Internal(_) => ErrorCode::Internal,
    }
}

fn summary(kind: &Kind) -> String {
    match kind {
        Kind::InvalidArgument(value) => format!("invalid argument: {}", value.reason),
        Kind::NotFound(value) => format!("not found: {}", value.resource),
        Kind::FailedPrecondition(value) => {
            format!("failed precondition: {}", value.reason)
        }
        Kind::Unauthenticated(value) => format!("unauthenticated: {}", value.reason),
        Kind::PermissionDenied(value) => format!("permission denied: {}", value.reason),
        Kind::ResourceExhausted(value) => format!("resource exhausted: {}", value.reason),
        Kind::Unavailable(value) => format!("unavailable: {}", value.reason),
        Kind::DataLoss(value) => format!("data loss: {}", value.reason),
        Kind::Internal(value) => format!("internal: {}", value.reason),
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD_NO_PAD;
    use buffa::Message;
    use connectrpc::{ConnectError, ErrorCode};
    use lemma_core::{Failure, FailureReason, Field, FieldRule};
    use lemma_proto::lemma::v1;
    use serde_json::{Value, json};

    use super::{field_violation, internal, provider, rejected, unreadable_key};

    fn failure_of(error: &ConnectError) -> Result<Value, Box<dyn Error>> {
        let detail = error
            .details
            .iter()
            .find(|detail| detail.type_url == "lemma.v1.Failure")
            .ok_or("no lemma.v1.Failure detail")?;
        let value = detail.value.as_deref().ok_or("no detail value")?;
        let bytes = STANDARD_NO_PAD.decode(value)?;
        Ok(serde_json::to_value(v1::Failure::decode_from_slice(
            &bytes,
        )?)?)
    }

    fn classified(reason: FailureReason) -> ConnectError {
        provider(&Failure::new(reason, String::new()))
    }

    #[test]
    fn every_failure_kind_travels_under_its_own_connect_code() {
        let cases = [
            (
                rejected(FailureReason::InvalidFields(Vec::new()), String::new()),
                ErrorCode::InvalidArgument,
                "invalid argument: REASON_FIELD",
            ),
            (
                rejected(FailureReason::SessionNotFound, String::new()),
                ErrorCode::NotFound,
                "not found: RESOURCE_SESSION",
            ),
            (
                rejected(FailureReason::SessionBusy, String::new()),
                ErrorCode::FailedPrecondition,
                "failed precondition: REASON_SESSION_BUSY",
            ),
            (
                classified(FailureReason::ApiKeyInvalid),
                ErrorCode::Unauthenticated,
                "unauthenticated: REASON_API_KEY_INVALID",
            ),
            (
                classified(FailureReason::ProviderDenied),
                ErrorCode::PermissionDenied,
                "permission denied: REASON_PROVIDER_DENIED",
            ),
            (
                classified(FailureReason::RateLimited),
                ErrorCode::ResourceExhausted,
                "resource exhausted: REASON_RATE_LIMITED",
            ),
            (
                classified(FailureReason::ProviderUnreachable),
                ErrorCode::Unavailable,
                "unavailable: REASON_PROVIDER_UNREACHABLE",
            ),
            (
                unreadable_key("decrypt failed".to_owned()),
                ErrorCode::DataLoss,
                "decrypt failed",
            ),
            (internal("boom".to_owned()), ErrorCode::Internal, "boom"),
            (
                unreadable_key(String::new()),
                ErrorCode::DataLoss,
                "data loss: REASON_API_KEY_UNREADABLE",
            ),
            (
                internal(String::new()),
                ErrorCode::Internal,
                "internal: REASON_GENERAL",
            ),
        ];

        for (error, code, message) in cases {
            assert_eq!(error.code, code, "code of {error:?}");
            assert_eq!(
                error.message.as_deref(),
                Some(message),
                "message of {error:?}"
            );
            assert_eq!(error.details.len(), 1, "details of {error:?}");
        }
    }

    #[test]
    fn a_failure_reaches_the_client_with_its_reason_and_detail() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            failure_of(&internal("disk full".to_owned()))?,
            json!({ "internal": { "reason": "REASON_GENERAL" }, "detail": "disk full" })
        );
        assert_eq!(
            failure_of(&provider(&Failure::new(
                FailureReason::ProviderFailure,
                "upstream 503".to_owned()
            )))?,
            json!({
                "unavailable": { "reason": "REASON_PROVIDER_FAILURE" },
                "detail": "upstream 503"
            })
        );
        assert_eq!(
            failure_of(&field_violation(Field::SessionTitle, FieldRule::Required))?,
            json!({
                "invalidArgument": {
                    "reason": "REASON_FIELD",
                    "fields": [{ "field": "FIELD_SESSION_TITLE", "rule": "RULE_REQUIRED" }]
                }
            })
        );
        Ok(())
    }
}
