#![deny(clippy::wildcard_enum_match_arm)]

use connectrpc::{ConnectError, ErrorCode, ErrorDetail};
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::failure::Kind;

const FAILURE_TYPE: &str = "lemma.v1.Failure";

/// Builds the Connect error that carries `kind` and `detail` as its only
/// `lemma.v1.Failure` detail, under the Connect code the kind names.
pub(crate) fn failure_error(kind: Kind, detail: String) -> ConnectError {
    let code = code(&kind);
    let message = if detail.is_empty() {
        summary(&kind)
    } else {
        detail.clone()
    };
    let failure = v1::Failure {
        detail,
        kind: Some(kind),
        ..Default::default()
    };
    ConnectError::new(code, message).with_detail(ErrorDetail::from_message(FAILURE_TYPE, &failure))
}

/// The failure for a request whose fields broke `violations`, in form order.
pub(crate) fn invalid_fields(violations: Vec<v1::FieldViolation>) -> ConnectError {
    failure_error(
        Kind::InvalidArgument(Box::new(v1::InvalidArgument {
            reason: v1::invalid_argument::Reason::Field.into(),
            fields: violations,
            ..Default::default()
        })),
        String::new(),
    )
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
    failure_error(
        Kind::NotFound(Box::new(v1::NotFound {
            resource: resource.into(),
            ..Default::default()
        })),
        detail,
    )
}

/// The failure for a request the engine's state rejects.
pub(crate) fn failed_precondition(reason: v1::failed_precondition::Reason) -> ConnectError {
    failure_error(
        Kind::FailedPrecondition(Box::new(v1::FailedPrecondition {
            reason: reason.into(),
            ..Default::default()
        })),
        String::new(),
    )
}

/// The failure for data the engine can no longer read, recorded as one error event.
pub(crate) fn data_loss(reason: v1::data_loss::Reason, detail: String) -> ConnectError {
    tracing::error!(%detail, "rpc failed on unreadable data");
    failure_error(
        Kind::DataLoss(Box::new(v1::DataLoss {
            reason: reason.into(),
            ..Default::default()
        })),
        detail,
    )
}

/// The failure for an error no user can fix, recorded as one error event.
pub(crate) fn internal(detail: String) -> ConnectError {
    tracing::error!(%detail, "rpc failed with an internal error");
    failure_error(
        Kind::Internal(Box::new(v1::Internal {
            reason: v1::internal::Reason::General.into(),
            ..Default::default()
        })),
        detail,
    )
}

fn code(kind: &Kind) -> ErrorCode {
    match kind {
        Kind::InvalidArgument(_) => ErrorCode::InvalidArgument,
        Kind::NotFound(_) => ErrorCode::NotFound,
        Kind::FailedPrecondition(_) => ErrorCode::FailedPrecondition,
        Kind::Unavailable(_) => ErrorCode::Unavailable,
        Kind::DataLoss(_) => ErrorCode::DataLoss,
        Kind::Internal(_) => ErrorCode::Internal,
    }
}

fn summary(kind: &Kind) -> String {
    match kind {
        Kind::InvalidArgument(value) => format!("invalid argument: {}", value.reason),
        Kind::NotFound(value) => format!("not found: {}", value.resource),
        Kind::FailedPrecondition(value) => format!("failed precondition: {}", value.reason),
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
    use lemma_proto::lemma::v1;
    use lemma_proto::lemma::v1::failure::Kind;

    use super::{
        data_loss, failed_precondition, failure_error, field_violation, internal, invalid_fields,
        not_found,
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
                failure_error(
                    Kind::Unavailable(Box::new(v1::Unavailable {
                        reason: v1::unavailable::Reason::EngineDisconnected.into(),
                        ..Default::default()
                    })),
                    String::new(),
                ),
                ErrorCode::Unavailable,
                "unavailable: REASON_ENGINE_DISCONNECTED",
            ),
            (
                failure_error(
                    Kind::DataLoss(Box::new(v1::DataLoss {
                        reason: v1::data_loss::Reason::ApiKeyUnreadable.into(),
                        ..Default::default()
                    })),
                    String::new(),
                ),
                ErrorCode::DataLoss,
                "data loss: REASON_API_KEY_UNREADABLE",
            ),
            (
                failure_error(
                    Kind::Internal(Box::new(v1::Internal {
                        reason: v1::internal::Reason::General.into(),
                        ..Default::default()
                    })),
                    String::new(),
                ),
                ErrorCode::Internal,
                "internal: REASON_GENERAL",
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
