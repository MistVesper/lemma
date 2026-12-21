#![deny(clippy::wildcard_enum_match_arm)]

use connectrpc::{ConnectError, ErrorCode, ErrorDetail};
use lemma_core::failure;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::Failure;
use lemma_proto::lemma::v1::failure::Kind;

use crate::failure_log;

const FAILURE_TYPE: &str = "lemma.v1.Failure";

/// Builds the Connect error that carries `failure` as its only `lemma.v1.Failure`
/// detail, under the Connect code the failure's kind names.
fn error(failure: &Failure) -> ConnectError {
    let code = code(failure.kind.as_ref());
    let message = if failure.detail.is_empty() {
        summary(failure.kind.as_ref())
    } else {
        failure.detail.clone()
    };
    ConnectError::new(code, message).with_detail(ErrorDetail::from_message(FAILURE_TYPE, failure))
}

/// The failure for a request whose fields broke `violations`, in form order.
pub(crate) fn invalid_fields(violations: Vec<v1::FieldViolation>) -> ConnectError {
    error(&failure::invalid_fields(violations))
}

/// The failure for one field of a request that broke `rule`.
pub(crate) fn field_violation(
    field: v1::field_violation::Field,
    rule: v1::field_violation::Rule,
) -> ConnectError {
    invalid_fields(vec![v1::FieldViolation {
        field: field.into(),
        rule: rule.into(),
        ..Default::default()
    }])
}

/// The failure for a `resource` that does not exist; `detail` names what was missing.
pub(crate) fn not_found(resource: v1::not_found::Resource, detail: String) -> ConnectError {
    error(&failure::not_found(resource, detail))
}

/// The failure for a request the engine's state rejects.
pub(crate) fn failed_precondition(reason: v1::failed_precondition::Reason) -> ConnectError {
    error(&failure::failed_precondition(reason, String::new()))
}

/// The failure for data the engine can no longer read, recorded as one error event.
pub(crate) fn data_loss(reason: v1::data_loss::Reason, detail: String) -> ConnectError {
    let classified = failure::data_loss(reason, detail);
    failure_log::log(&classified, "rpc failed on unreadable data");
    error(&classified)
}

/// The failure for an error no user can fix, recorded as one error event.
pub(crate) fn internal(detail: String) -> ConnectError {
    let classified = failure::internal(detail);
    failure_log::log(&classified, "rpc failed with an internal error");
    error(&classified)
}

/// The failure a provider call was classified as, recorded as one error event.
pub(crate) fn provider(classified: &Failure) -> ConnectError {
    failure_log::log(classified, "rpc failed on a provider failure");
    error(classified)
}

fn code(kind: Option<&Kind>) -> ErrorCode {
    match kind {
        Some(Kind::InvalidArgument(_)) => ErrorCode::InvalidArgument,
        Some(Kind::NotFound(_)) => ErrorCode::NotFound,
        Some(Kind::FailedPrecondition(_)) => ErrorCode::FailedPrecondition,
        Some(Kind::Unauthenticated(_)) => ErrorCode::Unauthenticated,
        Some(Kind::PermissionDenied(_)) => ErrorCode::PermissionDenied,
        Some(Kind::ResourceExhausted(_)) => ErrorCode::ResourceExhausted,
        Some(Kind::Unavailable(_)) => ErrorCode::Unavailable,
        Some(Kind::DataLoss(_)) => ErrorCode::DataLoss,
        Some(Kind::Internal(_)) => ErrorCode::Internal,
        None => ErrorCode::Internal,
    }
}

fn summary(kind: Option<&Kind>) -> String {
    match kind {
        Some(Kind::InvalidArgument(value)) => format!("invalid argument: {}", value.reason),
        Some(Kind::NotFound(value)) => format!("not found: {}", value.resource),
        Some(Kind::FailedPrecondition(value)) => {
            format!("failed precondition: {}", value.reason)
        }
        Some(Kind::Unauthenticated(value)) => format!("unauthenticated: {}", value.reason),
        Some(Kind::PermissionDenied(value)) => format!("permission denied: {}", value.reason),
        Some(Kind::ResourceExhausted(value)) => format!("resource exhausted: {}", value.reason),
        Some(Kind::Unavailable(value)) => format!("unavailable: {}", value.reason),
        Some(Kind::DataLoss(value)) => format!("data loss: {}", value.reason),
        Some(Kind::Internal(value)) => format!("internal: {}", value.reason),
        None => "failure without a kind".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD_NO_PAD;
    use buffa::Message;
    use connectrpc::{ConnectError, ErrorCode};
    use lemma_core::failure;
    use lemma_proto::lemma::v1;
    use lemma_proto::lemma::v1::failure::Kind;

    use super::{
        data_loss, error, failed_precondition, field_violation, internal, invalid_fields,
        not_found, provider,
    };

    fn failure_of(error: &ConnectError) -> Result<v1::Failure, Box<dyn Error>> {
        let detail = error
            .details
            .iter()
            .find(|detail| detail.type_url == "lemma.v1.Failure")
            .ok_or("no lemma.v1.Failure detail")?;
        let value = detail.value.as_deref().ok_or("no detail value")?;
        let bytes = STANDARD_NO_PAD.decode(value)?;
        Ok(v1::Failure::decode_from_slice(&bytes)?)
    }

    #[test]
    fn every_failure_kind_travels_under_its_own_connect_code() {
        let cases = [
            (
                invalid_fields(Vec::new()),
                ErrorCode::InvalidArgument,
                "invalid argument: REASON_FIELD",
            ),
            (
                not_found(v1::not_found::Resource::Session, String::new()),
                ErrorCode::NotFound,
                "not found: RESOURCE_SESSION",
            ),
            (
                failed_precondition(v1::failed_precondition::Reason::SessionBusy),
                ErrorCode::FailedPrecondition,
                "failed precondition: REASON_SESSION_BUSY",
            ),
            (
                provider(&failure::unauthenticated(
                    v1::unauthenticated::Reason::ApiKeyInvalid,
                    String::new(),
                )),
                ErrorCode::Unauthenticated,
                "unauthenticated: REASON_API_KEY_INVALID",
            ),
            (
                provider(&failure::permission_denied(
                    v1::permission_denied::Reason::ProviderDenied,
                    String::new(),
                )),
                ErrorCode::PermissionDenied,
                "permission denied: REASON_PROVIDER_DENIED",
            ),
            (
                provider(&failure::resource_exhausted(
                    v1::resource_exhausted::Reason::RateLimited,
                    String::new(),
                )),
                ErrorCode::ResourceExhausted,
                "resource exhausted: REASON_RATE_LIMITED",
            ),
            (
                provider(&failure::unavailable(
                    v1::unavailable::Reason::EngineDisconnected,
                    String::new(),
                )),
                ErrorCode::Unavailable,
                "unavailable: REASON_ENGINE_DISCONNECTED",
            ),
            (
                data_loss(
                    v1::data_loss::Reason::ApiKeyUnreadable,
                    "decrypt failed".to_owned(),
                ),
                ErrorCode::DataLoss,
                "decrypt failed",
            ),
            (internal("boom".to_owned()), ErrorCode::Internal, "boom"),
            (
                data_loss(v1::data_loss::Reason::ApiKeyUnreadable, String::new()),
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
    fn an_internal_failure_carries_its_detail_and_kind() -> Result<(), Box<dyn Error>> {
        let failure = failure_of(&internal("db: closed".to_owned()))?;

        assert_eq!(failure.detail, "db: closed", "detail of {failure:?}");
        assert!(
            matches!(failure.kind, Some(Kind::Internal(_))),
            "kind of {failure:?}"
        );
        Ok(())
    }

    #[test]
    fn a_provider_failure_reaches_the_client_unchanged() -> Result<(), Box<dyn Error>> {
        let classified = failure::unavailable(
            v1::unavailable::Reason::ProviderFailure,
            "upstream 503".to_owned(),
        );

        assert_eq!(failure_of(&provider(&classified))?, classified);
        Ok(())
    }

    #[test]
    fn a_failure_without_a_kind_travels_as_internal() {
        let error = error(&v1::Failure::default());

        assert_eq!(error.code, ErrorCode::Internal);
        assert_eq!(error.message.as_deref(), Some("failure without a kind"));
    }

    #[test]
    fn a_field_violation_names_its_field_and_rule() -> Result<(), Box<dyn Error>> {
        let failure = failure_of(&field_violation(
            v1::field_violation::Field::SessionTitle,
            v1::field_violation::Rule::Required,
        ))?;

        let expected = Kind::InvalidArgument(Box::new(v1::InvalidArgument {
            reason: v1::invalid_argument::Reason::Field.into(),
            fields: vec![v1::FieldViolation {
                field: v1::field_violation::Field::SessionTitle.into(),
                rule: v1::field_violation::Rule::Required.into(),
                ..Default::default()
            }],
            ..Default::default()
        }));
        assert_eq!(failure.kind, Some(expected), "kind of {failure:?}");
        Ok(())
    }
}
