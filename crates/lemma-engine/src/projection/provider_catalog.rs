use lemma_core::{CAPABILITY_CATALOG, PARAM_CATALOG, wire};

pub(crate) fn capability_catalog() -> Vec<wire::CapabilityCatalogItem> {
    CAPABILITY_CATALOG
        .iter()
        .map(|entry| wire::CapabilityCatalogItem {
            api_format: entry.api_format,
            key: entry.key.as_str().to_owned(),
            surface: entry.surface,
            wire: entry.wire.to_owned(),
            vendors: owned(entry.vendors),
        })
        .collect()
}

pub(crate) fn param_catalog() -> Vec<wire::ParamCatalogItem> {
    PARAM_CATALOG
        .iter()
        .map(|entry| wire::ParamCatalogItem {
            api_format: entry.api_format,
            template: entry.template.to_param_spec(entry.key),
            surface: entry.surface,
            wire: entry.wire.to_owned(),
            group: entry.group.to_owned(),
            step: entry.step,
            vendors: owned(entry.vendors),
            reasoning: entry.key.is_reasoning(),
        })
        .collect()
}

fn owned(vendors: &[&str]) -> Vec<String> {
    vendors.iter().map(|&vendor| vendor.to_owned()).collect()
}
