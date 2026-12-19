#![deny(clippy::wildcard_enum_match_arm)]

use connectrpc::ConnectError;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::field_violation::{Field, Rule};
use lemma_store::provider::ProviderError;

use crate::rpc::failure;

/// The Connect error for a provider domain error.
pub(crate) fn map_domain(e: ProviderError) -> ConnectError {
    match e {
        ProviderError::Invalid(violations) => failure::invalid_fields(violations),
        ProviderError::IdentifierTaken => {
            failure::field_violation(Field::ProviderIdentifier, Rule::Taken)
        }
        ProviderError::ModelParamsInvalid(error) => failure::internal(error.to_string()),
        ProviderError::KeyRequired => {
            failure::failed_precondition(v1::failed_precondition::Reason::ApiKeyRequired)
        }
        ProviderError::ModelRequired => failure::field_violation(Field::Model, Rule::Required),
        ProviderError::ModelNotFound => {
            failure::not_found(v1::not_found::Resource::Model, String::new())
        }
        ProviderError::NotFound => {
            failure::not_found(v1::not_found::Resource::Provider, String::new())
        }
        ProviderError::KeyUnreadable(error) => {
            failure::data_loss(v1::data_loss::Reason::ApiKeyUnreadable, error.to_string())
        }
        ProviderError::Seal(_)
        | ProviderError::Store(_)
        | ProviderError::Fetch(_)
        | ProviderError::Check(_) => failure::internal(e.to_string()),
    }
}
