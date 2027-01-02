use std::collections::HashSet;
use std::mem;

use lemma_ai::{ResolvedTurnPlan, resolve_turn_params};
use lemma_core::{
    ApiFormat, CapabilityKey, Field, FieldRule, FieldViolation, ParamSpec, ParamViolation,
    TurnParams, WebSearchMode, new_model_defaults, validate_and_normalize_capabilities,
    validate_and_normalize_params,
};
use serde::{Deserialize, Serialize};

use crate::provider_error::ProviderError;
use crate::release_date;

/// One model entry configured on a provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderModel {
    /// Model identifier sent to the upstream API.
    pub id: String,
    /// Human-readable display name; defaults to `id` when blank.
    pub name: String,
    /// Whether this model is active in model pickers.
    pub enabled: bool,
    /// Maximum context window in tokens, at least 1; `None` when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u32>,
    /// Vendor brand identifier for icon rendering, when declared.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vendor: String,
    /// Release date (`YYYY-MM-DD`), when declared.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub release_date: String,
    /// Capabilities mounted on this model, ordered by catalog index.
    #[serde(default)]
    pub capabilities: Vec<CapabilityKey>,
    /// Request parameters mounted on this model, ordered by catalog index.
    #[serde(default)]
    pub params: Vec<ParamSpec>,
}

impl ProviderModel {
    /// Builds an enabled model with the default capabilities and parameter specs of
    /// `api_format` and the context window `context_window`.
    pub(crate) fn new(id: &str, api_format: ApiFormat, context_window: Option<u32>) -> Self {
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
            &self.capabilities,
            &self.params,
            turn_params,
            web_search_mode,
        )
    }
}

/// The normalized models of a provider input and the rules their rows broke.
pub(crate) struct ValidatedModels {
    /// Every input model in order with trimmed fields; capabilities and
    /// parameters are in catalog order, and a row whose parameters are out of range has none.
    pub(crate) models: Vec<ProviderModel>,
    /// One violation per blank or repeated model ID, per context window of 0, and per
    /// out-of-range parameter.
    pub(crate) violations: Vec<FieldViolation>,
}

/// Normalizes every model row of a provider input and collects the violations of
/// all rows; a capability or parameter no client can produce fails the whole input.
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
        model.release_date = release_date::normalize(model.release_date.trim());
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
        if model.context_window == Some(0) {
            violations.push(FieldViolation::new(
                Field::ModelContextWindow { model_index },
                FieldRule::OutOfRange,
            ));
        }
        model.capabilities =
            validate_and_normalize_capabilities(api_format, mem::take(&mut model.capabilities))?;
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
