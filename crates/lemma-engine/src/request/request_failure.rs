#![deny(clippy::wildcard_enum_match_arm)]

use lemma_core::{Failure, FailureReason, Field, FieldRule, FieldViolation};
use lemma_provider::ProviderError;
use lemma_session::SessionError;
use lemma_workspace::{EnvironmentError, HostDirectoryError, WorkspaceError};
use uuid::Uuid;

use crate::agent::AgentError;
use crate::failure_log;

/// The failure for an error no user can fix, recorded as one error event.
pub(crate) fn internal(detail: String) -> Failure {
    let failure = Failure::new(FailureReason::Internal, detail);
    failure_log::log(&failure, "request failed with an internal error");
    failure
}

pub(super) fn parse_id(id: &str) -> Result<Uuid, Failure> {
    Uuid::parse_str(id).map_err(|e| internal(format!("invalid id `{id}`: {e}")))
}

pub(super) fn from_provider(error: ProviderError) -> Failure {
    match error {
        ProviderError::Invalid(violations) => invalid_fields(violations),
        ProviderError::IdentifierTaken => broken_field(Field::ProviderIdentifier, FieldRule::Taken),
        ProviderError::KeyRequired => rejected(FailureReason::ApiKeyRequired),
        ProviderError::ModelRequired => broken_field(Field::Model, FieldRule::Required),
        ProviderError::ModelNotFound => rejected(FailureReason::ModelNotFound),
        ProviderError::NotFound => rejected(FailureReason::ProviderNotFound),
        ProviderError::EndpointExists
        | ProviderError::LastEndpoint
        | ProviderError::ModelParamsInvalid(_)
        | ProviderError::Store(_) => internal(error.to_string()),
        ProviderError::Fetch(failure) | ProviderError::Check(failure) => {
            failure_log::log(&failure, "request failed on a provider failure");
            failure
        }
    }
}

pub(super) fn from_environment(error: EnvironmentError) -> Failure {
    match error {
        EnvironmentError::Invalid(violations) => invalid_fields(violations),
        EnvironmentError::Store(_) => internal(error.to_string()),
    }
}

pub(super) fn from_session(error: &SessionError) -> Failure {
    match error {
        SessionError::TitleRequired => broken_field(Field::SessionTitle, FieldRule::Required),
        SessionError::NotFound => rejected(FailureReason::SessionNotFound),
        SessionError::MessageNotFound => rejected(FailureReason::MessageNotFound),
        SessionError::InvalidBranchPoint | SessionError::Missing(_) | SessionError::Store(_) => {
            internal(error.to_string())
        }
    }
}

pub(super) fn from_workspace(error: WorkspaceError) -> Failure {
    match error {
        WorkspaceError::DirectoryNotFound(directory) => {
            Failure::new(FailureReason::DirectoryNotFound, directory)
        }
        WorkspaceError::DataDirForbidden(directory) => {
            Failure::new(FailureReason::DataDirForbidden, directory)
        }
        WorkspaceError::InvalidName(rule) => broken_field(Field::WorkspaceName, rule),
        WorkspaceError::NotFound => rejected(FailureReason::WorkspaceNotFound),
        WorkspaceError::InUse => rejected(FailureReason::WorkspaceInUse),
        WorkspaceError::Store(_) => internal(error.to_string()),
    }
}

/// The failure for the listing of `path`; a directory that cannot be read is as unusable to
/// the user as a missing one.
pub(super) fn from_host_directory(path: &str, error: &HostDirectoryError) -> Failure {
    match error {
        HostDirectoryError::Forbidden => {
            Failure::new(FailureReason::DataDirForbidden, path.to_owned())
        }
        HostDirectoryError::Io(error) => {
            Failure::new(FailureReason::DirectoryNotFound, format!("{path}: {error}"))
        }
    }
}

pub(super) fn from_agent(error: AgentError) -> Failure {
    match error {
        AgentError::ContentRequired => broken_field(Field::MessageContent, FieldRule::Required),
        AgentError::ModelRequired => broken_field(Field::Model, FieldRule::Required),
        AgentError::ProviderNotFound => rejected(FailureReason::ProviderNotFound),
        AgentError::Provider(error) => from_provider(error),
        AgentError::SessionNotFound => rejected(FailureReason::SessionNotFound),
        AgentError::MessageNotFound => rejected(FailureReason::MessageNotFound),
        AgentError::SessionBusy => rejected(FailureReason::SessionBusy),
        AgentError::DirectoryNotFound(directory) => {
            Failure::new(FailureReason::DirectoryNotFound, directory)
        }
        AgentError::DataDirForbidden(directory) => {
            Failure::new(FailureReason::DataDirForbidden, directory)
        }
        AgentError::InvalidBranchPoint
        | AgentError::Store(_)
        | AgentError::GeneratedDirectory(_) => internal(error.to_string()),
    }
}

pub(super) fn rejected(reason: FailureReason) -> Failure {
    Failure::new(reason, String::new())
}

/// The failure listing `violations`; an empty list would tell the user nothing to fix.
fn invalid_fields(violations: Vec<FieldViolation>) -> Failure {
    if violations.is_empty() {
        return internal("invalid fields error without violations".to_owned());
    }
    rejected(FailureReason::InvalidFields(violations))
}

fn broken_field(field: Field, rule: FieldRule) -> Failure {
    rejected(FailureReason::InvalidFields(vec![FieldViolation::new(
        field, rule,
    )]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_fields_without_a_violation_are_an_internal_failure() {
        let violation = FieldViolation::new(Field::Model, FieldRule::Required);
        for (violations, reason) in [
            (Vec::new(), FailureReason::Internal),
            (
                vec![violation.clone()],
                FailureReason::InvalidFields(vec![violation]),
            ),
        ] {
            let provider = from_provider(ProviderError::Invalid(violations.clone()));
            let environment = from_environment(EnvironmentError::Invalid(violations));

            assert_eq!(provider.reason, reason);
            assert_eq!(environment.reason, reason);
        }
    }
}
