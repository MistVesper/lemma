//! Client copy in `i18n/messages/failure.yaml` and the failures it localizes.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::Path;

use lemma_core::{FailureReason, Field, FieldRule};
use serde::Deserialize;

const CLIENT_KEYS: [Option<&str>; 2] = [
    Some("failure.client.engineDisconnected"),
    Some("failure.client.requestTimeout"),
];

/// Lists the copy key of every variant of an enum; a variant left out fails to compile.
macro_rules! variant_keys {
    ($type:ty { $($variant:pat => $key:expr,)+ }) => {{
        let _: fn(&$type) -> Option<&'static str> = |value| match value {
            $($variant => $key,)+
        };
        [$($key),+]
    }};
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CopySource {
    failure: BTreeMap<String, BTreeMap<String, CopyEntry>>,
}

#[derive(Deserialize)]
struct CopyEntry {
    platforms: Option<Vec<String>>,
    #[serde(default)]
    params: BTreeMap<String, String>,
    en: String,
    zh: String,
}

#[test]
fn every_failure_has_copy_and_every_copy_entry_has_a_failure() -> Result<(), Box<dyn Error>> {
    let copy = read_copy()?;
    let expected = expected_keys();
    let copied: BTreeSet<&str> = copy.keys().map(String::as_str).collect();
    let missing: Vec<&&str> = expected.difference(&copied).collect();
    let orphaned: Vec<&&str> = copied.difference(&expected).collect();
    assert!(
        missing.is_empty() && orphaned.is_empty(),
        "failures without copy: {missing:?}; copy without a failure: {orphaned:?}"
    );
    Ok(())
}

#[test]
fn every_entry_covers_both_clients_and_rules_take_only_the_field() -> Result<(), Box<dyn Error>> {
    let rule_params = BTreeMap::from([("field".to_owned(), "string".to_owned())]);
    for (key, entry) in &read_copy()? {
        if let Some(platforms) = &entry.platforms {
            for client in ["web", "android"] {
                assert!(
                    platforms.iter().any(|platform| platform == client),
                    "{key} must target {client}"
                );
            }
        }
        assert!(
            !entry.en.is_empty() && !entry.zh.is_empty(),
            "{key} needs copy in English and Chinese"
        );
        if key.starts_with("failure.rule.") {
            assert_eq!(
                entry.params, rule_params,
                "{key} must declare only the field string parameter"
            );
        }
    }
    Ok(())
}

fn read_copy() -> Result<BTreeMap<String, CopyEntry>, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../i18n/messages/failure.yaml");
    let source: CopySource = serde_saphyr::from_str(&fs::read_to_string(path)?)?;
    let mut copy = BTreeMap::new();
    for (group, entries) in source.failure {
        for (name, entry) in entries {
            copy.insert(format!("failure.{group}.{name}"), entry);
        }
    }
    Ok(copy)
}

fn expected_keys() -> BTreeSet<&'static str> {
    let reasons = variant_keys!(FailureReason {
        FailureReason::InvalidFields(_) => None,
        FailureReason::ContextLimit => Some("failure.reason.contextLimit"),
        FailureReason::ProviderRejected => Some("failure.reason.providerRejected"),
        FailureReason::SessionNotFound => Some("failure.reason.sessionNotFound"),
        FailureReason::ProviderNotFound => Some("failure.reason.providerNotFound"),
        FailureReason::MessageNotFound => Some("failure.reason.messageNotFound"),
        FailureReason::DirectoryNotFound => Some("failure.reason.directoryNotFound"),
        FailureReason::DataDirForbidden => Some("failure.reason.dataDirForbidden"),
        FailureReason::WorkspaceNotFound => Some("failure.reason.workspaceNotFound"),
        FailureReason::WorkspaceInUse => Some("failure.reason.workspaceInUse"),
        FailureReason::ModelNotFound => Some("failure.reason.modelNotFound"),
        FailureReason::SessionBusy => Some("failure.reason.sessionBusy"),
        FailureReason::SessionControlledElsewhere =>
            Some("failure.reason.sessionControlledElsewhere"),
        FailureReason::ApiKeyRequired => Some("failure.reason.apiKeyRequired"),
        FailureReason::EndpointMismatch => Some("failure.reason.endpointMismatch"),
        FailureReason::ApiKeyInvalid => Some("failure.reason.apiKeyInvalid"),
        FailureReason::ProviderDenied => Some("failure.reason.providerDenied"),
        FailureReason::RateLimited => Some("failure.reason.rateLimited"),
        FailureReason::QuotaExhausted => Some("failure.reason.quotaExhausted"),
        FailureReason::RateOrQuota => Some("failure.reason.rateOrQuota"),
        FailureReason::ProviderUnreachable => Some("failure.reason.providerUnreachable"),
        FailureReason::ProviderFailure => Some("failure.reason.providerFailure"),
        FailureReason::ProviderTimeout => Some("failure.reason.providerTimeout"),
        FailureReason::ReplyInterrupted => Some("failure.reason.replyInterrupted"),
        FailureReason::Internal => Some("failure.reason.internal"),
    });
    let fields = variant_keys!(Field {
        Field::ProviderIdentifier => Some("failure.field.providerIdentifier"),
        Field::ProviderBaseUrl => Some("failure.field.providerBaseUrl"),
        Field::ProviderApiFormat => Some("failure.field.providerApiFormat"),
        Field::ModelId { .. } => Some("failure.field.modelId"),
        Field::ModelContextWindow { .. } => Some("failure.field.modelContextWindow"),
        Field::ModelParam { .. } => Some("failure.field.modelParam"),
        Field::SessionTitle => Some("failure.field.sessionTitle"),
        Field::MessageContent => Some("failure.field.messageContent"),
        Field::Model => Some("failure.field.model"),
        Field::WorkspaceName => Some("failure.field.workspaceName"),
        Field::EnvironmentShell => Some("failure.field.environmentShell"),
        Field::EnvironmentPath { .. } => Some("failure.field.environmentPath"),
        Field::EnvironmentVariableKey { .. } => Some("failure.field.environmentVariableKey"),
        Field::EnvironmentVariableValue { .. } => Some("failure.field.environmentVariableValue"),
    });
    let rules = variant_keys!(FieldRule {
        FieldRule::Required => Some("failure.rule.required"),
        FieldRule::Malformed => Some("failure.rule.malformed"),
        FieldRule::OutOfRange => Some("failure.rule.outOfRange"),
        FieldRule::Taken => Some("failure.rule.taken"),
    });
    reasons
        .into_iter()
        .chain(fields)
        .chain(rules)
        .chain(CLIENT_KEYS)
        .flatten()
        .collect()
}
