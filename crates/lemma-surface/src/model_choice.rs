use lemma_core::wire::Provider;
use serde::{Deserialize, Serialize};

/// A model on the provider that serves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelChoice {
    /// Provider id.
    pub provider_id: String,
    /// Model id on that provider.
    pub model: String,
}

/// The model to select: `last_used`, the latest reply model on the active path, then `stored`,
/// the saved choice, then the first model `providers` offers. A provider offers its enabled
/// models while it is enabled; `None` when no provider offers any.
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
    providers.iter().any(|provider| {
        provider.enabled
            && provider.id == choice.provider_id
            && provider
                .models
                .iter()
                .any(|model| model.enabled && model.id == choice.model)
    })
}

fn first_offered(providers: &[Provider]) -> Option<ModelChoice> {
    providers
        .iter()
        .filter(|provider| provider.enabled)
        .find_map(|provider| {
            let model = provider.models.iter().find(|model| model.enabled)?;
            Some(ModelChoice {
                provider_id: provider.id.clone(),
                model: model.id.clone(),
            })
        })
}
