use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use lemma_core::wire::Provider;
use lemma_core::{
    ApiFormat, CapabilityKey, KnownVendor, ModelCapabilityBadge, ModelChoice, ParamControl,
    ParamSpec, ParamState, TurnParams, WebSearchMode,
};

use crate::model_vendor::ResolvedVendor;
use crate::{model_choice, model_vendor, reconnect_delay};

/// A stateless function call dispatched across `surface.wasm` as JSON.
///
/// Every variant mirrors one `#[uniffi::export]` free function in `lemma-uniffi` and evaluates to
/// the [`SurfaceFunctionResult`] variant of the same name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "method",
    content = "params",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SurfaceFunction {
    /// Picks the model for a session from `last_used`, `stored`, or the first offered model.
    PickModel {
        /// Providers currently configured in the engine.
        providers: Vec<Provider>,
        /// Latest reply model on the active path.
        last_used: Option<ModelChoice>,
        /// Persisted model choice.
        stored: Option<ModelChoice>,
    },
    /// Computes the reconnect delay in milliseconds after `attempt` consecutive failures.
    ReconnectDelayMs {
        /// Consecutive failure count.
        attempt: i32,
    },
    /// Reports whether a model mounts vendor built-in web search under `api_format`.
    OffersBuiltinWebSearch {
        /// API format of the endpoint.
        api_format: ApiFormat,
        /// Capabilities declared on the model.
        capabilities: Vec<CapabilityKey>,
        /// Request parameter specs declared on the model.
        specs: Vec<ParamSpec>,
    },
    /// Resolves the active web search mode for a turn.
    WebSearchModeFor {
        /// Previously selected mode, if any.
        chosen: Option<WebSearchMode>,
        /// API format of the endpoint.
        api_format: ApiFormat,
        /// Capabilities declared on the model.
        capabilities: Vec<CapabilityKey>,
        /// Request parameter specs declared on the model.
        specs: Vec<ParamSpec>,
    },
    /// Resolves the request parameter controls mounted on a model.
    ParamControls {
        /// API format of the endpoint.
        api_format: ApiFormat,
        /// Request parameter specs declared on the model.
        specs: Vec<ParamSpec>,
        /// Stored session parameter states keyed by parameter name.
        stored: HashMap<String, ParamState>,
    },
    /// Encodes the switched-on parameter controls as turn parameters.
    TurnParams {
        /// Mounted parameter controls with their current session states.
        controls: Vec<ParamControl>,
        /// Active web search mode for the turn.
        web_search_mode: WebSearchMode,
    },
    /// Reports whether `capabilities` includes capability `key`.
    CapabilityEnabled {
        /// Capabilities declared on the model.
        capabilities: Vec<CapabilityKey>,
        /// Capability key string to look up.
        key: String,
    },
    /// Adds or removes capability `key` in canonical catalog order.
    WithCapability {
        /// API format of the endpoint.
        api_format: ApiFormat,
        /// Current capabilities declared on the model.
        capabilities: Vec<CapabilityKey>,
        /// Capability key string to toggle.
        key: String,
        /// Whether the capability should be enabled.
        enabled: bool,
    },
    /// Computes capability badges displayed for a model in canonical display order.
    ModelCapabilityBadges {
        /// API format of the endpoint.
        api_format: ApiFormat,
        /// Capabilities declared on the model.
        capabilities: Vec<CapabilityKey>,
        /// Request parameter specs declared on the model.
        specs: Vec<ParamSpec>,
    },
    /// Inserts, replaces, or removes parameter `key` in canonical catalog order.
    WithModelParam {
        /// API format of the endpoint.
        api_format: ApiFormat,
        /// Current request parameter specs declared on the model.
        params: Vec<ParamSpec>,
        /// Parameter key string to update.
        key: String,
        /// Replacement spec, or `None` to remove `key`.
        next_spec: Option<ParamSpec>,
    },
    /// Resolves the vendor of a model from its declaration, endpoint, or ID.
    ResolveModelVendor {
        /// Vendor declared on the model; blank when undeclared.
        vendor: String,
        /// Model identifier sent to the upstream API.
        model_id: String,
        /// Base URL of the endpoint.
        base_url: String,
    },
    /// Resolves the vendor that the ID or name of a provider names.
    ResolveProviderVendor {
        /// Provider identifier.
        provider_id: String,
        /// Provider display name.
        name: String,
    },
}

/// The tagged answer of [`SurfaceFunction::evaluate`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SurfaceFunctionResult {
    /// Result of [`SurfaceFunction::PickModel`].
    PickModel(Option<ModelChoice>),
    /// Result of [`SurfaceFunction::ReconnectDelayMs`].
    ReconnectDelayMs(i64),
    /// Result of [`SurfaceFunction::OffersBuiltinWebSearch`].
    OffersBuiltinWebSearch(bool),
    /// Result of [`SurfaceFunction::WebSearchModeFor`].
    WebSearchModeFor(WebSearchMode),
    /// Result of [`SurfaceFunction::ParamControls`].
    ParamControls(Vec<ParamControl>),
    /// Result of [`SurfaceFunction::TurnParams`].
    TurnParams(TurnParams),
    /// Result of [`SurfaceFunction::CapabilityEnabled`].
    CapabilityEnabled(bool),
    /// Result of [`SurfaceFunction::WithCapability`].
    WithCapability(Vec<CapabilityKey>),
    /// Result of [`SurfaceFunction::ModelCapabilityBadges`].
    ModelCapabilityBadges(Vec<ModelCapabilityBadge>),
    /// Result of [`SurfaceFunction::WithModelParam`].
    WithModelParam(Vec<ParamSpec>),
    /// Result of [`SurfaceFunction::ResolveModelVendor`].
    ResolveModelVendor(Option<ResolvedVendor>),
    /// Result of [`SurfaceFunction::ResolveProviderVendor`].
    ResolveProviderVendor(Option<KnownVendor>),
}

impl SurfaceFunction {
    /// Evaluates this stateless call and returns the matching [`SurfaceFunctionResult`] variant.
    #[must_use]
    pub fn evaluate(self) -> SurfaceFunctionResult {
        match self {
            Self::PickModel {
                providers,
                last_used,
                stored,
            } => SurfaceFunctionResult::PickModel(model_choice::pick_model(
                &providers,
                last_used.as_ref(),
                stored.as_ref(),
            )),
            Self::ReconnectDelayMs { attempt } => SurfaceFunctionResult::ReconnectDelayMs(
                reconnect_delay::reconnect_delay_ms(attempt),
            ),
            Self::OffersBuiltinWebSearch {
                api_format,
                capabilities,
                specs,
            } => SurfaceFunctionResult::OffersBuiltinWebSearch(
                lemma_core::offers_builtin_web_search(api_format, &capabilities, &specs),
            ),
            Self::WebSearchModeFor {
                chosen,
                api_format,
                capabilities,
                specs,
            } => SurfaceFunctionResult::WebSearchModeFor(lemma_core::web_search_mode_for(
                chosen,
                api_format,
                &capabilities,
                &specs,
            )),
            Self::ParamControls {
                api_format,
                specs,
                stored,
            } => SurfaceFunctionResult::ParamControls(lemma_core::param_controls(
                api_format, &specs, &stored,
            )),
            Self::TurnParams {
                controls,
                web_search_mode,
            } => SurfaceFunctionResult::TurnParams(lemma_core::turn_params(
                &controls,
                web_search_mode,
            )),
            Self::CapabilityEnabled { capabilities, key } => {
                SurfaceFunctionResult::CapabilityEnabled(lemma_core::capability_enabled(
                    &capabilities,
                    &key,
                ))
            }
            Self::WithCapability {
                api_format,
                capabilities,
                key,
                enabled,
            } => SurfaceFunctionResult::WithCapability(lemma_core::with_capability(
                api_format,
                capabilities,
                &key,
                enabled,
            )),
            Self::ModelCapabilityBadges {
                api_format,
                capabilities,
                specs,
            } => SurfaceFunctionResult::ModelCapabilityBadges(lemma_core::model_capability_badges(
                api_format,
                &capabilities,
                &specs,
            )),
            Self::WithModelParam {
                api_format,
                params,
                key,
                next_spec,
            } => SurfaceFunctionResult::WithModelParam(lemma_core::with_model_param(
                api_format, params, &key, next_spec,
            )),
            Self::ResolveModelVendor {
                vendor,
                model_id,
                base_url,
            } => SurfaceFunctionResult::ResolveModelVendor(model_vendor::resolve_model_vendor(
                &vendor, &model_id, &base_url,
            )),
            Self::ResolveProviderVendor { provider_id, name } => {
                SurfaceFunctionResult::ResolveProviderVendor(model_vendor::resolve_provider_vendor(
                    &provider_id,
                    &name,
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn run_json(request: Value) -> Result<Value, serde_json::Error> {
        let call: SurfaceFunction = serde_json::from_value(request)?;
        serde_json::to_value(call.evaluate())
    }

    #[test]
    fn evaluates_all_stateless_functions_via_json_wire_format() -> Result<(), serde_json::Error> {
        let pick = run_json(json!({
            "method": "pickModel",
            "params": { "providers": [], "lastUsed": null, "stored": null }
        }))?;
        assert_eq!(pick, json!({ "case": "pickModel", "value": null }));

        let delay = run_json(json!({
            "method": "reconnectDelayMs",
            "params": { "attempt": 2 }
        }))?;
        assert_eq!(delay, json!({ "case": "reconnectDelayMs", "value": 1000 }));

        let offers = run_json(json!({
            "method": "offersBuiltinWebSearch",
            "params": {
                "apiFormat": "openai-chat-completions",
                "capabilities": ["tools", "glm_web_search"],
                "specs": []
            }
        }))?;
        assert_eq!(
            offers,
            json!({ "case": "offersBuiltinWebSearch", "value": true })
        );

        let mode = run_json(json!({
            "method": "webSearchModeFor",
            "params": {
                "chosen": null,
                "apiFormat": "openai-chat-completions",
                "capabilities": ["tools"],
                "specs": []
            }
        }))?;
        assert_eq!(mode, json!({ "case": "webSearchModeFor", "value": "tool" }));

        let controls = run_json(json!({
            "method": "paramControls",
            "params": {
                "apiFormat": "openai-chat-completions",
                "specs": [{
                    "key": "temperature",
                    "domain": { "kind": "float_range", "min": 0.0, "max": 2.0 }
                }],
                "stored": {
                    "temperature": { "kind": "float", "on": true, "value": 5.0 }
                }
            }
        }))?;
        assert_eq!(controls["case"], "paramControls");
        let controls_value = controls["value"].clone();

        let turn = run_json(json!({
            "method": "turnParams",
            "params": {
                "controls": controls_value,
                "webSearchMode": "tool"
            }
        }))?;
        assert_eq!(
            turn,
            json!({
                "case": "turnParams",
                "value": {
                    "case": "explicit",
                    "value": { "temperature": { "case": "float", "value": 2.0 } }
                }
            })
        );

        let enabled = run_json(json!({
            "method": "capabilityEnabled",
            "params": { "capabilities": ["tools"], "key": "tools" }
        }))?;
        assert_eq!(
            enabled,
            json!({ "case": "capabilityEnabled", "value": true })
        );

        let toggled = run_json(json!({
            "method": "withCapability",
            "params": {
                "apiFormat": "openai-chat-completions",
                "capabilities": [],
                "key": "tools",
                "enabled": true
            }
        }))?;
        assert_eq!(
            toggled,
            json!({ "case": "withCapability", "value": ["tools"] })
        );

        let badges = run_json(json!({
            "method": "modelCapabilityBadges",
            "params": {
                "apiFormat": "openai-chat-completions",
                "capabilities": ["tools"],
                "specs": []
            }
        }))?;
        assert_eq!(
            badges,
            json!({ "case": "modelCapabilityBadges", "value": ["tools"] })
        );

        let params = run_json(json!({
            "method": "withModelParam",
            "params": {
                "apiFormat": "openai-chat-completions",
                "params": [],
                "key": "temperature",
                "nextSpec": {
                    "key": "temperature",
                    "domain": { "kind": "float_range", "min": 0.0, "max": 2.0 }
                }
            }
        }))?;
        assert_eq!(params["case"], "withModelParam");
        assert_eq!(params["value"][0]["key"], "temperature");

        let cleared = run_json(json!({
            "method": "withModelParam",
            "params": {
                "apiFormat": "openai-chat-completions",
                "params": params["value"],
                "key": "temperature",
                "nextSpec": null
            }
        }))?;
        assert_eq!(cleared, json!({ "case": "withModelParam", "value": [] }));

        let vendor = run_json(json!({
            "method": "resolveModelVendor",
            "params": { "vendor": "acme", "modelId": "gpt-5", "baseUrl": "" }
        }))?;
        assert_eq!(
            vendor,
            json!({
                "case": "resolveModelVendor",
                "value": { "case": "custom", "value": "acme" }
            })
        );

        let provider_vendor = run_json(json!({
            "method": "resolveProviderVendor",
            "params": { "providerId": "google", "name": "Work" }
        }))?;
        assert_eq!(
            provider_vendor,
            json!({ "case": "resolveProviderVendor", "value": "gemini" })
        );
        Ok(())
    }
}
