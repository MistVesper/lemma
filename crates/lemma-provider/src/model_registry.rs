use std::collections::{BTreeMap, HashMap};

/// The model registry models.dev publishes: models grouped by the provider serving them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRegistry {
    /// Every provider models.dev lists.
    pub providers: Vec<RegistryProvider>,
}

/// One provider models.dev lists, with the models it serves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryProvider {
    /// API base URLs models.dev lists for the provider; empty when it lists none.
    pub api_urls: Vec<String>,
    /// Published metadata per model id.
    pub models: BTreeMap<String, RegistryModel>,
}

/// What models.dev publishes about one model of one provider.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent input modality flags published by models.dev"
)]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegistryModel {
    /// Context window in tokens.
    pub context_window: Option<u32>,
    /// Most tokens one response can hold.
    pub max_output_tokens: Option<u32>,
    /// Whether the model calls function tools.
    pub tool_call: Option<bool>,
    /// Whether the model accepts images.
    pub image_input: bool,
    /// Whether the model accepts audio.
    pub audio_input: bool,
    /// Whether the model accepts video.
    pub video_input: bool,
    /// Whether the model accepts documents.
    pub file_input: bool,
    /// Release date (`YYYY-MM-DD`, or `YYYY-MM` when the day is unknown).
    pub release_date: Option<String>,
    /// Model family such as `claude-opus`, which hints at the vendor.
    pub family: Option<String>,
    /// Reasoning controls; `None` for a model that does not reason.
    pub reasoning: Option<RegistryReasoning>,
    /// Chat Completions message field that carries the reasoning text, such as
    /// `reasoning_content`.
    pub reasoning_field: Option<String>,
}

/// Reasoning controls a model that reasons accepts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegistryReasoning {
    /// Whether a request can switch reasoning on and off.
    pub toggle: bool,
    /// Selectable effort tiers, such as `low`; empty when effort is fixed.
    pub efforts: Vec<String>,
    /// Token budget a request can set.
    pub budget: Option<RegistryBudget>,
}

/// Bounds of a reasoning token budget.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RegistryBudget {
    /// Smallest budget, when published.
    pub min: Option<i64>,
    /// Largest budget, when published.
    pub max: Option<i64>,
}

impl ModelRegistry {
    /// The entry published for `model_id` by the providers on the host of `base_url`,
    /// falling back to every provider listing `model_id`.
    ///
    /// Among several entries the first one with the most frequent context window wins; a tie
    /// goes to the larger window. `None` means no provider lists `model_id`.
    #[must_use]
    pub fn find(&self, base_url: &str, model_id: &str) -> Option<&RegistryModel> {
        let on_host = self
            .providers
            .iter()
            .filter(|provider| provider.api_urls.iter().any(|url| same_host(url, base_url)))
            .filter_map(|provider| provider.models.get(model_id));
        representative(on_host).or_else(|| {
            let everywhere = self
                .providers
                .iter()
                .filter_map(|provider| provider.models.get(model_id));
            representative(everywhere)
        })
    }
}

/// Whether two URLs name the same host and port, ignoring case, path, and userinfo; a URL
/// without a host matches nothing.
#[must_use]
pub(crate) fn same_host(left: &str, right: &str) -> bool {
    host_of(left)
        .zip(host_of(right))
        .is_some_and(|(left, right)| left.eq_ignore_ascii_case(right))
}

fn representative<'registry>(
    entries: impl Iterator<Item = &'registry RegistryModel>,
) -> Option<&'registry RegistryModel> {
    let entries: Vec<_> = entries.collect();
    let mut counts: HashMap<Option<u32>, usize> = HashMap::new();
    for entry in &entries {
        *counts.entry(entry.context_window).or_default() += 1;
    }
    let (window, _) = counts
        .into_iter()
        .max_by_key(|&(window, count)| (window.is_some(), count, window))?;
    entries
        .into_iter()
        .find(|entry| entry.context_window == window)
}

/// The authority of `url` without its userinfo, port included.
fn host_of(url: &str) -> Option<&str> {
    let after_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let authority = &after_scheme[..end];
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    (!host.is_empty()).then_some(host)
}
