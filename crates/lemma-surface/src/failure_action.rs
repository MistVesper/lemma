use lemma_core::FailureReason;
use serde::{Deserialize, Serialize};

use crate::client_failure::ClientFailure;

/// What the user can do about a failed turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FailureAction {
    /// Regenerate the turn.
    Retry,
    /// Choose another model.
    SwitchModel,
    /// Open the settings of the provider that failed.
    OpenProviderSettings,
    /// Start a new session.
    NewSession,
}

/// The actions that can resolve `failure`, most recommended first.
pub(crate) fn failure_actions(failure: &ClientFailure) -> Vec<FailureAction> {
    let ClientFailure::Answered(failure) = failure else {
        return Vec::new();
    };
    match failure.reason {
        FailureReason::ContextLimit => vec![FailureAction::NewSession, FailureAction::SwitchModel],
        FailureReason::ModelNotFound | FailureReason::QuotaExhausted => {
            vec![FailureAction::SwitchModel]
        }
        FailureReason::EndpointMismatch
        | FailureReason::ApiKeyInvalid
        | FailureReason::ProviderDenied => vec![FailureAction::OpenProviderSettings],
        FailureReason::ProviderTimeout | FailureReason::ReplyInterrupted => {
            vec![FailureAction::Retry]
        }
        FailureReason::ProviderUnreachable => {
            vec![FailureAction::Retry, FailureAction::OpenProviderSettings]
        }
        FailureReason::RateLimited
        | FailureReason::RateOrQuota
        | FailureReason::ProviderFailure => {
            vec![FailureAction::Retry, FailureAction::SwitchModel]
        }
        FailureReason::InvalidFields(_)
        | FailureReason::ProviderRejected
        | FailureReason::SessionNotFound
        | FailureReason::ProviderNotFound
        | FailureReason::MessageNotFound
        | FailureReason::DirectoryNotFound
        | FailureReason::DataDirForbidden
        | FailureReason::WorkspaceNotFound
        | FailureReason::WorkspaceInUse
        | FailureReason::SessionBusy
        | FailureReason::SessionControlledElsewhere
        | FailureReason::ApiKeyRequired
        | FailureReason::Internal => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use lemma_core::Failure;

    use super::*;

    fn actions(reason: FailureReason) -> Vec<FailureAction> {
        failure_actions(&ClientFailure::Answered(Failure::new(
            reason,
            String::new(),
        )))
    }

    #[test]
    fn each_reason_offers_the_actions_that_can_resolve_it() {
        use FailureAction::{NewSession, OpenProviderSettings, Retry, SwitchModel};

        for (reason, expected) in [
            (FailureReason::ContextLimit, vec![NewSession, SwitchModel]),
            (FailureReason::ModelNotFound, vec![SwitchModel]),
            (FailureReason::QuotaExhausted, vec![SwitchModel]),
            (FailureReason::EndpointMismatch, vec![OpenProviderSettings]),
            (FailureReason::ApiKeyInvalid, vec![OpenProviderSettings]),
            (FailureReason::ProviderDenied, vec![OpenProviderSettings]),
            (FailureReason::RateLimited, vec![Retry, SwitchModel]),
            (FailureReason::RateOrQuota, vec![Retry, SwitchModel]),
            (FailureReason::ProviderTimeout, vec![Retry]),
            (FailureReason::ReplyInterrupted, vec![Retry]),
            (
                FailureReason::ProviderUnreachable,
                vec![Retry, OpenProviderSettings],
            ),
            (FailureReason::ProviderFailure, vec![Retry, SwitchModel]),
            (FailureReason::SessionNotFound, Vec::new()),
            (FailureReason::WorkspaceNotFound, Vec::new()),
            (FailureReason::WorkspaceInUse, Vec::new()),
            (FailureReason::Internal, Vec::new()),
        ] {
            assert_eq!(actions(reason.clone()), expected, "{reason:?}");
        }
    }

    #[test]
    fn failures_only_the_client_knows_offer_no_action() {
        for failure in [
            ClientFailure::EngineDisconnected,
            ClientFailure::RequestTimeout,
        ] {
            assert_eq!(failure_actions(&failure), Vec::new(), "{failure:?}");
        }
    }
}
