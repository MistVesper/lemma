use std::collections::BTreeMap;

use lemma_core::{Failure, FailureReason};
use lemma_http::{HttpTransport, TransportError};
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::model_registry::{
    ModelRegistry, RegistryBudget, RegistryModel, RegistryProvider, RegistryReasoning, same_host,
};

const REGISTRY_URL: &str = "https://models.dev/experimental/v2.0/api.json";
const MAX_REGISTRY_BYTES: usize = 32 * 1024 * 1024;

/// A registry value that reads as absent when it does not have the form `T` expects, so one
/// malformed value never drops the values around it.
#[derive(Deserialize)]
#[serde(untagged)]
enum Slot<T> {
    Usable(T),
    Unusable(IgnoredAny),
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self::Unusable(IgnoredAny)
    }
}

impl<T> Slot<T> {
    fn get(&self) -> Option<&T> {
        match self {
            Self::Usable(value) => Some(value),
            Self::Unusable(_) => None,
        }
    }
}

#[derive(Deserialize)]
struct ProviderEntry {
    #[serde(default)]
    models: Slot<BTreeMap<String, Slot<ModelEntry>>>,
}

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct ModelEntry {
    limit: Slot<LimitEntry>,
    modalities: Slot<ModalitiesEntry>,
    capabilities: Slot<CapabilitiesEntry>,
    api: Slot<ApisEntry>,
    release_date: Slot<String>,
    family: Slot<String>,
    tool_call: Slot<bool>,
    reasoning: Slot<bool>,
    interleaved: Slot<InterleavedEntry>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct LimitEntry {
    context: Slot<u32>,
    output: Slot<u32>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ModalitiesEntry {
    input: Slot<Vec<String>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CapabilitiesEntry {
    tools: Slot<ToolsEntry>,
    reasoning: Slot<ReasoningEntry>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ToolsEntry {
    supported: Slot<bool>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ReasoningEntry {
    supported: Slot<bool>,
    toggle: Slot<bool>,
    effort: Slot<Vec<String>>,
    budget: Slot<BudgetEntry>,
    interleaved: Slot<InterleavedEntry>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct BudgetEntry {
    min: Slot<i64>,
    max: Slot<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct InterleavedEntry {
    field: Slot<String>,
}

/// The APIs of a model that Lemma has an adapter for.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct ApisEntry {
    chat_completions: Slot<ApiEntry>,
    responses: Slot<ApiEntry>,
    messages: Slot<ApiEntry>,
    generate_content: Slot<ApiEntry>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ApiEntry {
    base_url: Slot<String>,
    compatibility: Slot<CompatibilityEntry>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct CompatibilityEntry {
    reasoning_field: Slot<String>,
}

/// Downloads the model registry models.dev publishes, leaving out what it cannot read.
///
/// # Errors
///
/// The [`Failure`] of the request, or [`FailureReason::ProviderFailure`] when the answer is no
/// registry or lists no usable provider.
pub async fn fetch_model_registry(transport: &HttpTransport) -> Result<ModelRegistry, Failure> {
    let headers = vec![(
        "User-Agent".to_owned(),
        format!("lemma/{}", env!("CARGO_PKG_VERSION")),
    )];
    let body = transport
        .get_bytes(REGISTRY_URL.to_owned(), headers, MAX_REGISTRY_BYTES)
        .await
        .map_err(TransportError::into_upstream_failure)?;
    let entries: BTreeMap<String, Slot<ProviderEntry>> = serde_json::from_slice(&body)
        .map_err(|e| unusable(format!("bad models.dev registry: {e}")))?;
    let providers: Vec<RegistryProvider> = entries
        .values()
        .filter_map(|slot| provider(slot.get()?))
        .collect();
    if providers.is_empty() {
        return Err(unusable(
            "models.dev registry has no usable provider".to_owned(),
        ));
    }
    Ok(ModelRegistry { providers })
}

fn unusable(detail: String) -> Failure {
    Failure::new(FailureReason::ProviderFailure, detail)
}

fn provider(entry: &ProviderEntry) -> Option<RegistryProvider> {
    let mut api_urls: Vec<String> = Vec::new();
    let mut models = BTreeMap::new();
    for (id, slot) in entry.models.get()? {
        let Some(entry) = slot.get() else {
            continue;
        };
        for url in base_urls(entry) {
            if !api_urls.iter().any(|known| same_host(known, url)) {
                api_urls.push(url.clone());
            }
        }
        models.insert(id.clone(), model(entry));
    }
    (!models.is_empty()).then_some(RegistryProvider { api_urls, models })
}

fn base_urls(entry: &ModelEntry) -> impl Iterator<Item = &String> {
    entry
        .api
        .get()
        .into_iter()
        .flat_map(|api| {
            [
                &api.chat_completions,
                &api.responses,
                &api.messages,
                &api.generate_content,
            ]
        })
        .filter_map(|api| api.get()?.base_url.get())
}

fn model(entry: &ModelEntry) -> RegistryModel {
    let limit = entry.limit.get();
    let positive = |slot: Option<&u32>| slot.copied().filter(|&tokens| tokens > 0);
    let inputs = entry
        .modalities
        .get()
        .and_then(|modalities| modalities.input.get())
        .map_or(&[][..], Vec::as_slice);
    let accepts = |media: &str| {
        inputs
            .iter()
            .any(|input| input.split('/').next() == Some(media))
    };
    RegistryModel {
        context_window: positive(limit.and_then(|limit| limit.context.get())),
        max_output_tokens: positive(limit.and_then(|limit| limit.output.get())),
        tool_call: calls_tools(entry),
        image_input: accepts("image"),
        audio_input: accepts("audio"),
        video_input: accepts("video"),
        file_input: inputs
            .iter()
            .any(|input| matches!(input.as_str(), "application/pdf" | "pdf" | "file")),
        release_date: entry.release_date.get().cloned(),
        family: entry.family.get().cloned(),
        reasoning: reasoning(entry),
        reasoning_field: reasoning_field(entry).cloned(),
    }
}

fn calls_tools(entry: &ModelEntry) -> Option<bool> {
    let tools = entry.capabilities.get().and_then(|c| c.tools.get());
    tools
        .and_then(|tools| tools.supported.get())
        .or(entry.tool_call.get())
        .copied()
}

/// The controls of a model that reasons; one that publishes controls without stating that it
/// reasons counts as reasoning.
fn reasoning(entry: &ModelEntry) -> Option<RegistryReasoning> {
    let published = entry.capabilities.get().and_then(|c| c.reasoning.get());
    let controls =
        published.map_or_else(RegistryReasoning::default, |published| RegistryReasoning {
            toggle: published.toggle.get() == Some(&true),
            efforts: published.effort.get().cloned().unwrap_or_default(),
            budget: published.budget.get().map(|budget| RegistryBudget {
                min: budget.min.get().copied(),
                max: budget.max.get().copied(),
            }),
        });
    let reasons = published
        .and_then(|published| published.supported.get())
        .or(entry.reasoning.get())
        .copied()
        .unwrap_or(controls != RegistryReasoning::default());
    reasons.then_some(controls)
}

fn reasoning_field(entry: &ModelEntry) -> Option<&String> {
    let chat = entry.api.get().and_then(|api| api.chat_completions.get());
    let interleaved = || {
        let reasoning = entry.capabilities.get().and_then(|c| c.reasoning.get());
        reasoning
            .and_then(|reasoning| reasoning.interleaved.get())
            .or(entry.interleaved.get())
            .and_then(|interleaved| interleaved.field.get())
    };
    chat.and_then(|chat| chat.compatibility.get())
        .and_then(|compatibility| compatibility.reasoning_field.get())
        .or_else(interleaved)
}
