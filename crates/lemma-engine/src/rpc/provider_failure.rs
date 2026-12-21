#![deny(clippy::wildcard_enum_match_arm)]

use connectrpc::ConnectError;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::field_violation::{Field, Rule};
use lemma_store::provider::ProviderError;

use crate::rpc::connect_error;

/// The Connect error for a provider domain error.
pub(crate) fn map_domain(e: ProviderError) -> ConnectError {
    match e {
        ProviderError::Invalid(violations) => connect_error::invalid_fields(violations),
        ProviderError::IdentifierTaken => {
            connect_error::field_violation(Field::ProviderIdentifier, Rule::Taken)
        }
        ProviderError::ModelParamsInvalid(error) => connect_error::internal(error.to_string()),
        ProviderError::KeyRequired => {
            connect_error::failed_precondition(v1::failed_precondition::Reason::ApiKeyRequired)
        }
        ProviderError::ModelRequired => {
            connect_error::field_violation(Field::Model, Rule::Required)
        }
        ProviderError::ModelNotFound => {
            connect_error::not_found(v1::not_found::Resource::Model, String::new())
        }
        ProviderError::NotFound => {
            connect_error::not_found(v1::not_found::Resource::Provider, String::new())
        }
        ProviderError::KeyUnreadable(error) => {
            connect_error::data_loss(v1::data_loss::Reason::ApiKeyUnreadable, error.to_string())
        }
        ProviderError::Seal(_) | ProviderError::Store(_) => connect_error::internal(e.to_string()),
        ProviderError::Fetch(classified) | ProviderError::Check(classified) => {
            connect_error::provider(&classified)
        }
    }
}
