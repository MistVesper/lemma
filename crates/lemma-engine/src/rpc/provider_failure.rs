#![deny(clippy::wildcard_enum_match_arm)]

use connectrpc::ConnectError;
use lemma_core::{FailureReason, Field, FieldRule};
use lemma_store::provider::ProviderError;

use crate::rpc::connect_error;

/// The Connect error for a provider domain error.
pub(crate) fn map_domain(e: ProviderError) -> ConnectError {
    match e {
        ProviderError::Invalid(violations) => {
            connect_error::rejected(FailureReason::InvalidFields(violations), String::new())
        }
        ProviderError::IdentifierTaken => {
            connect_error::field_violation(Field::ProviderIdentifier, FieldRule::Taken)
        }
        ProviderError::ModelParamsInvalid(error) => connect_error::internal(error.to_string()),
        ProviderError::KeyRequired => {
            connect_error::rejected(FailureReason::ApiKeyRequired, String::new())
        }
        ProviderError::ModelRequired => {
            connect_error::field_violation(Field::Model, FieldRule::Required)
        }
        ProviderError::ModelNotFound => {
            connect_error::rejected(FailureReason::ModelNotFound, String::new())
        }
        ProviderError::NotFound => {
            connect_error::rejected(FailureReason::ProviderNotFound, String::new())
        }
        ProviderError::KeyUnreadable(error) => connect_error::unreadable_key(error.to_string()),
        ProviderError::Seal(_) | ProviderError::Store(_) => connect_error::internal(e.to_string()),
        ProviderError::Fetch(classified) | ProviderError::Check(classified) => {
            connect_error::provider(&classified)
        }
    }
}
