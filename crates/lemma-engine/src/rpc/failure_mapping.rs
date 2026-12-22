use lemma_core::{Failure, FailureReason, Field, FieldRule, FieldViolation};
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::failure::Kind;

pub(crate) fn failure_to_proto(failure: &Failure) -> v1::Failure {
    v1::Failure {
        kind: Some(kind_to_proto(&failure.reason)),
        detail: failure.detail.clone(),
        ..Default::default()
    }
}

pub(crate) fn kind_to_proto(reason: &FailureReason) -> Kind {
    match reason {
        FailureReason::InvalidFields(violations) => {
            Kind::InvalidArgument(Box::new(v1::InvalidArgument {
                reason: v1::invalid_argument::Reason::Field.into(),
                fields: violations.iter().map(violation_to_proto).collect(),
                ..Default::default()
            }))
        }
        FailureReason::ContextLimit => invalid_argument(v1::invalid_argument::Reason::ContextLimit),
        FailureReason::ProviderRejected => {
            invalid_argument(v1::invalid_argument::Reason::ProviderRejected)
        }
        FailureReason::SessionNotFound => not_found(v1::not_found::Resource::Session),
        FailureReason::ProviderNotFound => not_found(v1::not_found::Resource::Provider),
        FailureReason::MessageNotFound => not_found(v1::not_found::Resource::Message),
        FailureReason::DirectoryNotFound => not_found(v1::not_found::Resource::Directory),
        FailureReason::ModelNotFound => not_found(v1::not_found::Resource::Model),
        FailureReason::SessionBusy => {
            failed_precondition(v1::failed_precondition::Reason::SessionBusy)
        }
        FailureReason::ApiKeyRequired => {
            failed_precondition(v1::failed_precondition::Reason::ApiKeyRequired)
        }
        FailureReason::EndpointMismatch => {
            failed_precondition(v1::failed_precondition::Reason::EndpointMismatch)
        }
        FailureReason::ApiKeyInvalid => Kind::Unauthenticated(Box::new(v1::Unauthenticated {
            reason: v1::unauthenticated::Reason::ApiKeyInvalid.into(),
            ..Default::default()
        })),
        FailureReason::ProviderDenied => Kind::PermissionDenied(Box::new(v1::PermissionDenied {
            reason: v1::permission_denied::Reason::ProviderDenied.into(),
            ..Default::default()
        })),
        FailureReason::RateLimited => {
            resource_exhausted(v1::resource_exhausted::Reason::RateLimited)
        }
        FailureReason::QuotaExhausted => {
            resource_exhausted(v1::resource_exhausted::Reason::QuotaExhausted)
        }
        FailureReason::RateOrQuota => {
            resource_exhausted(v1::resource_exhausted::Reason::RateOrQuota)
        }
        FailureReason::ProviderUnreachable => {
            unavailable(v1::unavailable::Reason::ProviderUnreachable)
        }
        FailureReason::ProviderFailure => unavailable(v1::unavailable::Reason::ProviderFailure),
        FailureReason::ProviderTimeout => unavailable(v1::unavailable::Reason::ProviderTimeout),
        FailureReason::ReplyInterrupted => unavailable(v1::unavailable::Reason::ReplyInterrupted),
        FailureReason::ApiKeyUnreadable => Kind::DataLoss(Box::new(v1::DataLoss {
            reason: v1::data_loss::Reason::ApiKeyUnreadable.into(),
            ..Default::default()
        })),
        FailureReason::Internal => Kind::Internal(Box::new(v1::Internal {
            reason: v1::internal::Reason::General.into(),
            ..Default::default()
        })),
    }
}

fn violation_to_proto(violation: &FieldViolation) -> v1::FieldViolation {
    use v1::field_violation::Field as ProtoField;

    let (field, model_index, param_key) = match &violation.field {
        Field::ProviderIdentifier => (ProtoField::ProviderIdentifier, None, ""),
        Field::ProviderBaseUrl => (ProtoField::ProviderBaseUrl, None, ""),
        Field::ModelId { model_index } => (ProtoField::ModelId, Some(*model_index), ""),
        Field::ModelContextWindow { model_index } => {
            (ProtoField::ModelContextWindow, Some(*model_index), "")
        }
        Field::ModelParam {
            model_index,
            param_key,
        } => (
            ProtoField::ModelParam,
            Some(*model_index),
            param_key.as_str(),
        ),
        Field::SessionTitle => (ProtoField::SessionTitle, None, ""),
        Field::MessageContent => (ProtoField::MessageContent, None, ""),
        Field::Model => (ProtoField::Model, None, ""),
    };
    v1::FieldViolation {
        field: field.into(),
        rule: rule_to_proto(violation.rule).into(),
        model_index: model_index.and_then(|row| u32::try_from(row).ok()),
        param_key: param_key.to_owned(),
        ..Default::default()
    }
}

fn rule_to_proto(rule: FieldRule) -> v1::field_violation::Rule {
    match rule {
        FieldRule::Required => v1::field_violation::Rule::Required,
        FieldRule::Malformed => v1::field_violation::Rule::Malformed,
        FieldRule::OutOfRange => v1::field_violation::Rule::OutOfRange,
        FieldRule::Taken => v1::field_violation::Rule::Taken,
    }
}

fn invalid_argument(reason: v1::invalid_argument::Reason) -> Kind {
    Kind::InvalidArgument(Box::new(v1::InvalidArgument {
        reason: reason.into(),
        ..Default::default()
    }))
}

fn not_found(resource: v1::not_found::Resource) -> Kind {
    Kind::NotFound(Box::new(v1::NotFound {
        resource: resource.into(),
        ..Default::default()
    }))
}

fn failed_precondition(reason: v1::failed_precondition::Reason) -> Kind {
    Kind::FailedPrecondition(Box::new(v1::FailedPrecondition {
        reason: reason.into(),
        ..Default::default()
    }))
}

fn resource_exhausted(reason: v1::resource_exhausted::Reason) -> Kind {
    Kind::ResourceExhausted(Box::new(v1::ResourceExhausted {
        reason: reason.into(),
        ..Default::default()
    }))
}

fn unavailable(reason: v1::unavailable::Reason) -> Kind {
    Kind::Unavailable(Box::new(v1::Unavailable {
        reason: reason.into(),
        ..Default::default()
    }))
}

#[cfg(test)]
mod tests {
    use lemma_core::{Failure, FailureReason, Field, FieldRule, FieldViolation};
    use serde_json::{Value, json};

    use super::failure_to_proto;

    fn wire(reason: FailureReason) -> Result<Value, serde_json::Error> {
        serde_json::to_value(failure_to_proto(&Failure::new(reason, "cause".to_owned())))
    }

    #[test]
    fn every_reason_keeps_its_wire_kind_and_detail() -> Result<(), serde_json::Error> {
        let cases = [
            (
                FailureReason::ContextLimit,
                "invalidArgument",
                "REASON_CONTEXT_LIMIT",
            ),
            (
                FailureReason::ProviderRejected,
                "invalidArgument",
                "REASON_PROVIDER_REJECTED",
            ),
            (
                FailureReason::SessionBusy,
                "failedPrecondition",
                "REASON_SESSION_BUSY",
            ),
            (
                FailureReason::ApiKeyRequired,
                "failedPrecondition",
                "REASON_API_KEY_REQUIRED",
            ),
            (
                FailureReason::EndpointMismatch,
                "failedPrecondition",
                "REASON_ENDPOINT_MISMATCH",
            ),
            (
                FailureReason::ApiKeyInvalid,
                "unauthenticated",
                "REASON_API_KEY_INVALID",
            ),
            (
                FailureReason::ProviderDenied,
                "permissionDenied",
                "REASON_PROVIDER_DENIED",
            ),
            (
                FailureReason::RateLimited,
                "resourceExhausted",
                "REASON_RATE_LIMITED",
            ),
            (
                FailureReason::QuotaExhausted,
                "resourceExhausted",
                "REASON_QUOTA_EXHAUSTED",
            ),
            (
                FailureReason::RateOrQuota,
                "resourceExhausted",
                "REASON_RATE_OR_QUOTA",
            ),
            (
                FailureReason::ProviderUnreachable,
                "unavailable",
                "REASON_PROVIDER_UNREACHABLE",
            ),
            (
                FailureReason::ProviderFailure,
                "unavailable",
                "REASON_PROVIDER_FAILURE",
            ),
            (
                FailureReason::ProviderTimeout,
                "unavailable",
                "REASON_PROVIDER_TIMEOUT",
            ),
            (
                FailureReason::ReplyInterrupted,
                "unavailable",
                "REASON_REPLY_INTERRUPTED",
            ),
            (
                FailureReason::ApiKeyUnreadable,
                "dataLoss",
                "REASON_API_KEY_UNREADABLE",
            ),
            (FailureReason::Internal, "internal", "REASON_GENERAL"),
        ];
        for (reason, kind, name) in cases {
            assert_eq!(
                wire(reason)?,
                json!({ kind: { "reason": name }, "detail": "cause" }),
                "wire form of {name}"
            );
        }

        let resources = [
            (FailureReason::SessionNotFound, "RESOURCE_SESSION"),
            (FailureReason::ProviderNotFound, "RESOURCE_PROVIDER"),
            (FailureReason::MessageNotFound, "RESOURCE_MESSAGE"),
            (FailureReason::DirectoryNotFound, "RESOURCE_DIRECTORY"),
            (FailureReason::ModelNotFound, "RESOURCE_MODEL"),
        ];
        for (reason, name) in resources {
            assert_eq!(
                wire(reason)?,
                json!({ "notFound": { "resource": name }, "detail": "cause" }),
                "wire form of {name}"
            );
        }
        Ok(())
    }

    #[test]
    fn field_violations_keep_their_order_rule_and_model_row() -> Result<(), serde_json::Error> {
        let param_key = "temperature".to_owned();
        let violations = [
            (Field::ProviderIdentifier, FieldRule::Taken),
            (Field::ProviderBaseUrl, FieldRule::Malformed),
            (Field::ModelId { model_index: 0 }, FieldRule::Required),
            (
                Field::ModelContextWindow { model_index: 1 },
                FieldRule::Required,
            ),
            (
                Field::ModelParam {
                    model_index: 2,
                    param_key,
                },
                FieldRule::OutOfRange,
            ),
            (Field::SessionTitle, FieldRule::Required),
            (Field::MessageContent, FieldRule::Required),
            (Field::Model, FieldRule::Required),
        ]
        .map(|(field, rule)| FieldViolation::new(field, rule));

        assert_eq!(
            wire(FailureReason::InvalidFields(violations.to_vec()))?,
            json!({
                "invalidArgument": {
                    "reason": "REASON_FIELD",
                    "fields": [
                        { "field": "FIELD_PROVIDER_IDENTIFIER", "rule": "RULE_TAKEN" },
                        { "field": "FIELD_PROVIDER_BASE_URL", "rule": "RULE_MALFORMED" },
                        { "field": "FIELD_MODEL_ID", "rule": "RULE_REQUIRED", "modelIndex": 0 },
                        {
                            "field": "FIELD_MODEL_CONTEXT_WINDOW",
                            "rule": "RULE_REQUIRED",
                            "modelIndex": 1
                        },
                        {
                            "field": "FIELD_MODEL_PARAM",
                            "rule": "RULE_OUT_OF_RANGE",
                            "modelIndex": 2,
                            "paramKey": "temperature"
                        },
                        { "field": "FIELD_SESSION_TITLE", "rule": "RULE_REQUIRED" },
                        { "field": "FIELD_MESSAGE_CONTENT", "rule": "RULE_REQUIRED" },
                        { "field": "FIELD_MODEL", "rule": "RULE_REQUIRED" }
                    ]
                },
                "detail": "cause"
            })
        );
        Ok(())
    }
}
