use std::collections::HashSet;
use std::mem;

use lemma_core::{
    ApiFormat, Field, FieldRule, FieldViolation, ModelCapabilities, ParamSpec, ParamViolation,
    ResolvedTurnPlan, TurnParams, WebSearchMode, new_model_defaults, resolve_turn_params,
    validate_and_normalize_params,
};
use serde::{Deserialize, Serialize};

use crate::provider::provider_error::ProviderError;

/// Context window of a model whose own window is unknown.
pub(crate) const DEFAULT_CONTEXT_WINDOW: u32 = 1_000_000;

/// One model entry configured on a provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderModel {
    /// Model identifier sent to the upstream API.
    pub id: String,
    /// Human-readable display name; defaults to `id` when blank.
    pub name: String,
    /// Whether this model is active in model pickers.
    pub enabled: bool,
    /// Maximum context window in tokens.
    pub context_window: u32,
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
    /// Builds an enabled model with the default capabilities and parameter specs of
    /// `api_format` and a context window of `context_window` tokens.
    pub(crate) fn new(id: &str, api_format: ApiFormat, context_window: u32) -> Self {
        let (capabilities, params) = new_model_defaults(api_format);
        Self {
            id: id.to_owned(),
            name: id.to_owned(),
            enabled: true,
            context_window,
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

/// The normalized models of a provider input and the rules their rows broke.
pub(crate) struct ValidatedModels {
    /// Every input model in order with trimmed fields; parameters are in catalog
    /// order, and empty on a row whose parameters are out of range.
    pub(crate) models: Vec<ProviderModel>,
    /// One violation per blank or repeated model ID, per missing context window,
    /// and per out-of-range parameter.
    pub(crate) violations: Vec<FieldViolation>,
}

/// Normalizes every model row of a provider input and collects the violations of
/// all rows; a parameter no client can produce fails the whole input.
pub(crate) fn validate_models(
    models: Vec<ProviderModel>,
    api_format: ApiFormat,
) -> Result<ValidatedModels, ProviderError> {
    let mut violations = Vec::new();
    let mut out = Vec::with_capacity(models.len());
    let mut seen: HashSet<String> = HashSet::with_capacity(models.len());
    for (mut model, model_index) in models.into_iter().zip(0..) {
        model.id = model.id.trim().to_owned();
        model.name = model.name.trim().to_owned();
        if model.name.is_empty() {
            model.name.clone_from(&model.id);
        }
        model.vendor = model.vendor.trim().to_owned();
        model.release_date = model.release_date.trim().to_owned();
        if model.id.is_empty() {
            violations.push(FieldViolation::new(
                Field::ModelId { model_index },
                FieldRule::Required,
            ));
        } else if !seen.insert(model.id.clone()) {
            violations.push(FieldViolation::new(
                Field::ModelId { model_index },
                FieldRule::Taken,
            ));
        }
        if model.context_window < 1 {
            violations.push(FieldViolation::new(
                Field::ModelContextWindow { model_index },
                FieldRule::Required,
            ));
        }
        match validate_and_normalize_params(api_format, mem::take(&mut model.params)) {
            Ok(params) => model.params = params,
            Err(error) => match error.violation {
                ParamViolation::OutOfRange => violations.push(FieldViolation::new(
                    Field::ModelParam {
                        model_index,
                        param_key: error.key,
                    },
                    FieldRule::OutOfRange,
                )),
                ParamViolation::Unsupported => {
                    return Err(ProviderError::ModelParamsInvalid(error));
                }
            },
        }
        out.push(model);
    }
    Ok(ValidatedModels {
        models: out,
        violations,
    })
}
