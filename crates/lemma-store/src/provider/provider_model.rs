use lemma_core::{
    ApiFormat, ModelCapabilities, ParamSpec, ResolvedTurnPlan, TurnParams, WebSearchMode,
    resolve_turn_params, unlisted_model_defaults, validate_and_normalize_params,
};
use serde::{Deserialize, Serialize};

use crate::provider::provider_error::ProviderError;

/// One model entry configured on a provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderModel {
    /// Model identifier sent to the upstream API.
    pub id: String,
    /// Human-readable display name; defaults to `id` when blank.
    pub name: String,
    /// Whether this model is active in model pickers.
    pub enabled: bool,
    /// Maximum context window in tokens, when declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u32>,
    /// Vendor brand identifier for icon rendering, when declared.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vendor: String,
    /// Release date (`YYYY-MM-DD`), when declared.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub release_date: String,
    /// Static boolean capabilities mounted on this model.
    #[serde(default)]
    pub capabilities: ModelCapabilities,
    /// Request parameters mounted on this model, ordered by catalog index.
    #[serde(default)]
    pub params: Vec<ParamSpec>,
}

impl ProviderModel {
    /// Builds an enabled model with basic streaming and tool-calling defaults for `api_format`.
    #[must_use]
    pub fn simple(id: &str, api_format: ApiFormat, tools: bool) -> Self {
        let (capabilities, params) = unlisted_model_defaults(api_format, tools);
        Self {
            id: id.to_owned(),
            name: id.to_owned(),
            enabled: true,
            context_window: None,
            vendor: String::new(),
            release_date: String::new(),
            capabilities,
            params,
        }
    }

    pub(crate) fn resolve_turn(
        &self,
        api_format: ApiFormat,
        web_search_mode: WebSearchMode,
        turn_params: &TurnParams,
    ) -> ResolvedTurnPlan {
        resolve_turn_params(
            api_format,
            self.capabilities,
            &self.params,
            turn_params,
            web_search_mode,
        )
    }
}

pub(crate) fn validate_models(
    models: Vec<ProviderModel>,
    api_format: ApiFormat,
) -> Result<Vec<ProviderModel>, ProviderError> {
    let mut out = Vec::with_capacity(models.len());
    for mut model in models {
        model.id = model.id.trim().to_owned();
        if model.id.is_empty() {
            return Err(ProviderError::FieldsRequired);
        }
        model.name = model.name.trim().to_owned();
        if model.name.is_empty() {
            model.name.clone_from(&model.id);
        }
        model.vendor = model.vendor.trim().to_owned();
        model.release_date = model.release_date.trim().to_owned();
        model.params = validate_and_normalize_params(api_format, model.params)?;
        out.push(model);
    }
    Ok(out)
}
