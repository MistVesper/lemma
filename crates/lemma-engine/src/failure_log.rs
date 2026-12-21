#![deny(clippy::wildcard_enum_match_arm)]

use lemma_proto::lemma::v1::Failure;
use lemma_proto::lemma::v1::failure::Kind;
use uuid::Uuid;

/// Records one line for an RPC failure with its kind, reason, and detail.
pub(crate) fn log(failure: &Failure, event: &'static str) {
    let (kind, reason) = describe(failure.kind.as_ref());
    tracing::error!(kind, %reason, detail = %failure.detail, "{event}");
}

/// Records one line for a failed turn of `session_id` with its kind, reason, and detail.
pub(crate) fn log_turn(session_id: Uuid, failure: &Failure) {
    let (kind, reason) = describe(failure.kind.as_ref());
    tracing::error!(%session_id, kind, %reason, detail = %failure.detail, "turn failed");
}

fn describe(kind: Option<&Kind>) -> (&'static str, String) {
    match kind {
        Some(Kind::InvalidArgument(value)) => ("invalid_argument", value.reason.to_string()),
        Some(Kind::NotFound(value)) => ("not_found", value.resource.to_string()),
        Some(Kind::FailedPrecondition(value)) => ("failed_precondition", value.reason.to_string()),
        Some(Kind::Unauthenticated(value)) => ("unauthenticated", value.reason.to_string()),
        Some(Kind::PermissionDenied(value)) => ("permission_denied", value.reason.to_string()),
        Some(Kind::ResourceExhausted(value)) => ("resource_exhausted", value.reason.to_string()),
        Some(Kind::Unavailable(value)) => ("unavailable", value.reason.to_string()),
        Some(Kind::DataLoss(value)) => ("data_loss", value.reason.to_string()),
        Some(Kind::Internal(value)) => ("internal", value.reason.to_string()),
        None => ("unspecified", String::new()),
    }
}

#[cfg(test)]
mod tests {
    use lemma_core::failure;
    use lemma_proto::lemma::v1::not_found::Resource;

    use super::*;

    #[test]
    fn a_line_names_the_kind_with_its_reason_or_marks_a_missing_kind() {
        let missing_model = failure::not_found(Resource::Model, String::new());

        assert_eq!(
            describe(missing_model.kind.as_ref()),
            ("not_found", "RESOURCE_MODEL".to_owned())
        );
        assert_eq!(describe(None), ("unspecified", String::new()));
    }
}
