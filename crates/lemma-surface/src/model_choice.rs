use lemma_core::wire::{Provider, ProviderEndpoint};
use serde::{Deserialize, Serialize};

/// A model on the endpoint that serves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelChoice {
    /// Endpoint id.
    pub endpoint_id: String,
    /// Model id on that endpoint.
    pub model: String,
}

/// The model to select: `last_used`, the latest reply model on the active path, then `stored`,
/// the saved choice, then the first model the endpoints of `providers` offer. An endpoint offers
/// its enabled models while it is enabled; `None` when no endpoint offers any.
#[must_use]
pub fn pick_model(
    providers: &[Provider],
    last_used: Option<&ModelChoice>,
    stored: Option<&ModelChoice>,
) -> Option<ModelChoice> {
    [last_used, stored]
        .into_iter()
        .flatten()
        .find(|choice| is_offered(providers, choice))
        .cloned()
        .or_else(|| first_offered(providers))
}

fn is_offered(providers: &[Provider], choice: &ModelChoice) -> bool {
    enabled_endpoints(providers).any(|endpoint| {
        endpoint.id == choice.endpoint_id
            && endpoint
                .models
                .iter()
                .any(|model| model.enabled && model.id == choice.model)
    })
}

fn first_offered(providers: &[Provider]) -> Option<ModelChoice> {
    enabled_endpoints(providers).find_map(|endpoint| {
        let model = endpoint.models.iter().find(|model| model.enabled)?;
        Some(ModelChoice {
            endpoint_id: endpoint.id.clone(),
            model: model.id.clone(),
        })
    })
}

fn enabled_endpoints(providers: &[Provider]) -> impl Iterator<Item = &ProviderEndpoint> {
    providers
        .iter()
        .flat_map(|provider| &provider.endpoints)
        .filter(|endpoint| endpoint.enabled)
}
