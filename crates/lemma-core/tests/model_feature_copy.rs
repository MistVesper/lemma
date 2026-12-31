//! Client copy in `i18n/messages/modelFeature.yaml` and the catalogs the engine sends to clients.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::Path;

use lemma_core::{CAPABILITY_CATALOG, PARAM_CATALOG};
use serde::Deserialize;

#[derive(Deserialize)]
struct CopySource {
    #[serde(rename = "modelFeature")]
    model_feature: BTreeMap<String, FeatureCopy>,
}

#[derive(Deserialize)]
struct FeatureCopy {
    label: LocalizedText,
    desc: LocalizedText,
}

#[derive(Deserialize)]
struct LocalizedText {
    platforms: Vec<String>,
    en: String,
    zh: String,
}

#[test]
fn every_catalog_key_has_web_copy_and_every_copy_entry_has_a_catalog_key()
-> Result<(), Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../i18n/messages/modelFeature.yaml");
    let source: CopySource = serde_saphyr::from_str(&fs::read_to_string(path)?)?;

    let catalog: BTreeSet<&str> = PARAM_CATALOG
        .iter()
        .map(|entry| entry.key.as_str())
        .chain(CAPABILITY_CATALOG.iter().map(|entry| entry.key.as_str()))
        .collect();
    let copied: BTreeSet<&str> = source.model_feature.keys().map(String::as_str).collect();
    let missing: Vec<&&str> = catalog.difference(&copied).collect();
    let orphaned: Vec<&&str> = copied.difference(&catalog).collect();
    assert!(
        missing.is_empty() && orphaned.is_empty(),
        "catalog keys without copy: {missing:?}; copy without a catalog key: {orphaned:?}"
    );

    for (key, copy) in &source.model_feature {
        for (field, text) in [("label", &copy.label), ("desc", &copy.desc)] {
            assert!(
                text.platforms.iter().any(|platform| platform == "web")
                    && !text.en.is_empty()
                    && !text.zh.is_empty(),
                "{key}.{field} needs web copy in English and Chinese"
            );
        }
    }
    Ok(())
}
