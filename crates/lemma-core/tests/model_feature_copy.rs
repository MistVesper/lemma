//! Client copy in `i18n/messages/modelFeature.yaml` and the catalogs the engine sends to clients.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::Path;

use lemma_core::{CAPABILITY_CATALOG, PARAM_CATALOG, TemplateDomain};
use serde::Deserialize;

#[derive(Deserialize)]
struct CopySource {
    #[serde(rename = "modelFeature")]
    model_feature: ModelFeatureCopy,
}

#[derive(Deserialize)]
struct ModelFeatureCopy {
    option: BTreeMap<String, LocalizedText>,
    #[serde(flatten)]
    features: BTreeMap<String, FeatureCopy>,
}

#[derive(Deserialize)]
struct FeatureCopy {
    label: LocalizedText,
    desc: LocalizedText,
    #[serde(default)]
    option: BTreeMap<String, LocalizedText>,
}

#[derive(Deserialize)]
struct LocalizedText {
    platforms: Vec<String>,
    en: String,
    zh: String,
}

fn read_copy() -> Result<ModelFeatureCopy, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../i18n/messages/modelFeature.yaml");
    let source: CopySource = serde_saphyr::from_str(&fs::read_to_string(path)?)?;
    Ok(source.model_feature)
}

fn assert_localized(key: &str, text: &LocalizedText) {
    assert!(
        text.platforms.iter().any(|platform| platform == "web")
            && !text.en.is_empty()
            && !text.zh.is_empty(),
        "{key} needs web copy in English and Chinese"
    );
}

#[test]
fn every_catalog_key_has_web_copy_and_every_copy_entry_has_a_catalog_key()
-> Result<(), Box<dyn Error>> {
    let ModelFeatureCopy { features, .. } = read_copy()?;

    let catalog: BTreeSet<&str> = PARAM_CATALOG
        .iter()
        .map(|entry| entry.key.as_str())
        .chain(CAPABILITY_CATALOG.iter().map(|entry| entry.key.as_str()))
        .collect();
    let copied: BTreeSet<&str> = features.keys().map(String::as_str).collect();
    let missing: Vec<&&str> = catalog.difference(&copied).collect();
    let orphaned: Vec<&&str> = copied.difference(&catalog).collect();
    assert!(
        missing.is_empty() && orphaned.is_empty(),
        "catalog keys without copy: {missing:?}; copy without a catalog key: {orphaned:?}"
    );

    for (key, copy) in &features {
        assert_localized(&format!("{key}.label"), &copy.label);
        assert_localized(&format!("{key}.desc"), &copy.desc);
    }
    Ok(())
}

#[test]
fn every_catalog_choice_has_an_option_label_and_every_label_a_choice() -> Result<(), Box<dyn Error>>
{
    let ModelFeatureCopy { option, features } = read_copy()?;
    let mut choices: BTreeSet<(&str, String)> = BTreeSet::new();
    for entry in PARAM_CATALOG {
        let values: &[&str] = match entry.template {
            TemplateDomain::Bool(_) => &["true", "false"],
            TemplateDomain::Enum { values, .. } => values,
            TemplateDomain::IntRange { .. }
            | TemplateDomain::FloatRange { .. }
            | TemplateDomain::StringList(_) => &[],
        };
        for value in values {
            choices.insert((entry.key.as_str(), value.to_lowercase()));
        }
    }

    let wires: BTreeSet<&str> = choices.iter().map(|(_, wire)| wire.as_str()).collect();
    let labeled: BTreeSet<&str> = option.keys().map(String::as_str).collect();
    assert_eq!(labeled, wires, "shared labels and catalog choices");
    for (wire, text) in &option {
        assert_localized(&format!("option.{wire}"), text);
    }
    for (key, copy) in &features {
        for (wire, text) in &copy.option {
            assert!(
                choices.contains(&(key.as_str(), wire.clone())),
                "{key}.option.{wire} names no choice of the parameter"
            );
            assert_localized(&format!("{key}.option.{wire}"), text);
        }
    }
    Ok(())
}
