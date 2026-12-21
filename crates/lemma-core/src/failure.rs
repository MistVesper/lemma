//! Constructors of `lemma.v1.Failure`, one per kind, each taking the kind's reason and the
//! English diagnostic.

use lemma_proto::lemma::v1::failure::Kind;
use lemma_proto::lemma::v1::{
    self, DataLoss, FailedPrecondition, Failure, FieldViolation, Internal, InvalidArgument,
    NotFound, PermissionDenied, ResourceExhausted, Unauthenticated, Unavailable,
};

/// A request whose fields broke `violations`, in form order.
#[must_use]
pub fn invalid_fields(violations: Vec<FieldViolation>) -> Failure {
    with_kind(
        Kind::InvalidArgument(Box::new(InvalidArgument {
            reason: v1::invalid_argument::Reason::Field.into(),
            fields: violations,
            ..Default::default()
        })),
        String::new(),
    )
}

/// A request rejected for `reason` other than a field violation.
#[must_use]
pub fn invalid_argument(reason: v1::invalid_argument::Reason, detail: String) -> Failure {
    with_kind(
        Kind::InvalidArgument(Box::new(InvalidArgument {
            reason: reason.into(),
            ..Default::default()
        })),
        detail,
    )
}

/// A `resource` that does not exist.
#[must_use]
pub fn not_found(resource: v1::not_found::Resource, detail: String) -> Failure {
    with_kind(
        Kind::NotFound(Box::new(NotFound {
            resource: resource.into(),
            ..Default::default()
        })),
        detail,
    )
}

/// A request the current state rejects for `reason`.
#[must_use]
pub fn failed_precondition(reason: v1::failed_precondition::Reason, detail: String) -> Failure {
    with_kind(
        Kind::FailedPrecondition(Box::new(FailedPrecondition {
            reason: reason.into(),
            ..Default::default()
        })),
        detail,
    )
}

/// Credentials rejected for `reason`.
#[must_use]
pub fn unauthenticated(reason: v1::unauthenticated::Reason, detail: String) -> Failure {
    with_kind(
        Kind::Unauthenticated(Box::new(Unauthenticated {
            reason: reason.into(),
            ..Default::default()
        })),
        detail,
    )
}

/// Access refused for `reason`.
#[must_use]
pub fn permission_denied(reason: v1::permission_denied::Reason, detail: String) -> Failure {
    with_kind(
        Kind::PermissionDenied(Box::new(PermissionDenied {
            reason: reason.into(),
            ..Default::default()
        })),
        detail,
    )
}

/// A rate, quota, or capacity used up for `reason`.
#[must_use]
pub fn resource_exhausted(reason: v1::resource_exhausted::Reason, detail: String) -> Failure {
    with_kind(
        Kind::ResourceExhausted(Box::new(ResourceExhausted {
            reason: reason.into(),
            ..Default::default()
        })),
        detail,
    )
}

/// A dependency temporarily unavailable for `reason`.
#[must_use]
pub fn unavailable(reason: v1::unavailable::Reason, detail: String) -> Failure {
    with_kind(
        Kind::Unavailable(Box::new(Unavailable {
            reason: reason.into(),
            ..Default::default()
        })),
        detail,
    )
}

/// Local data that can no longer be read, for `reason`.
#[must_use]
pub fn data_loss(reason: v1::data_loss::Reason, detail: String) -> Failure {
    with_kind(
        Kind::DataLoss(Box::new(DataLoss {
            reason: reason.into(),
            ..Default::default()
        })),
        detail,
    )
}

/// An error no user can fix.
#[must_use]
pub fn internal(detail: String) -> Failure {
    with_kind(
        Kind::Internal(Box::new(Internal {
            reason: v1::internal::Reason::General.into(),
            ..Default::default()
        })),
        detail,
    )
}

fn with_kind(kind: Kind, detail: String) -> Failure {
    Failure {
        kind: Some(kind),
        detail,
        ..Default::default()
    }
}
