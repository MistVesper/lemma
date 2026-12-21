use std::collections::HashMap;

use lemma_core::{ContextWindowRegistry, ModelError, RegistryProvider};
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::adapter::error;
use crate::adapter::http_transport::HttpTransport;

const REGISTRY_URL: &str = "https://models.dev/api.json";
const MAX_REGISTRY_BYTES: usize = 32 * 1024 * 1024;
const FIRST_PARTY_API_URLS: [(&str, &str); 3] = [
    ("openai", "https://api.openai.com/v1"),
    ("anthropic", "https://api.anthropic.com"),
    ("google", "https://generativelanguage.googleapis.com"),
];

/// The registry document; one unusable provider entry never drops the others.
#[derive(Deserialize)]
struct Registry(HashMap<String, ProviderSlot>);

#[derive(Deserialize)]
#[serde(untagged)]
enum ProviderSlot {
    Entry(ProviderEntry),
    Unusable(IgnoredAny),
}

#[derive(Deserialize)]
struct ProviderEntry {
    #[serde(default)]
    api: Option<String>,
    #[serde(default)]
    models: Option<HashMap<String, ModelSlot>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ModelSlot {
    Entry(ModelEntry),
    Unusable(IgnoredAny),
}

#[derive(Deserialize)]
struct ModelEntry {
    #[serde(default)]
    limit: Option<LimitSlot>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum LimitSlot {
    Entry(LimitEntry),
    Unusable(IgnoredAny),
}

#[derive(Deserialize)]
struct LimitEntry {
    #[serde(default)]
    context: Option<u64>,
}

pub(crate) async fn fetch_context_windows<T: HttpTransport>(
    transport: &T,
) -> Result<ContextWindowRegistry, ModelError> {
    let headers = vec![(
        "User-Agent".to_owned(),
        format!("lemma/{}", env!("CARGO_PKG_VERSION")),
    )];
    let body = transport
        .get_bytes(REGISTRY_URL.to_owned(), headers, MAX_REGISTRY_BYTES)
        .await
        .map_err(error::upstream_transport)?;
    let Registry(entries) = serde_json::from_slice(&body)
        .map_err(|e| error::upstream_failure(format!("bad models.dev registry: {e}")))?;
    let providers: Vec<RegistryProvider> = entries
        .into_iter()
        .filter_map(|(id, slot)| provider(&id, slot))
        .collect();
    if providers.is_empty() {
        return Err(error::upstream_failure(
            "models.dev registry has no usable provider".to_owned(),
        ));
    }
    Ok(ContextWindowRegistry { providers })
}

fn provider(id: &str, slot: ProviderSlot) -> Option<RegistryProvider> {
    let ProviderSlot::Entry(entry) = slot else {
        return None;
    };
    let context_windows = entry
        .models
        .into_iter()
        .flatten()
        .filter_map(|(model, slot)| context_window(&slot).map(|window| (model, window)))
        .collect();
    Some(RegistryProvider {
        api_url: entry
            .api
            .unwrap_or_else(|| first_party_api_url(id).to_owned()),
        context_windows,
    })
}

fn context_window(slot: &ModelSlot) -> Option<u32> {
    let ModelSlot::Entry(ModelEntry {
        limit: Some(LimitSlot::Entry(LimitEntry {
            context: Some(context),
        })),
    }) = slot
    else {
        return None;
    };
    let window = u32::try_from(*context).ok()?;
    (window > 0).then_some(window)
}

fn first_party_api_url(provider_id: &str) -> &'static str {
    FIRST_PARTY_API_URLS
        .iter()
        .find(|(id, _)| *id == provider_id)
        .map_or("", |(_, url)| url)
}
