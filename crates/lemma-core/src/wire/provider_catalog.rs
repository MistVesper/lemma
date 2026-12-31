use serde::{Deserialize, Serialize};

use crate::api_format::ApiFormat;
use crate::model_choice::ModelChoice;
use crate::model_param::{ParamSpec, ParamSurface};
use crate::wire::provider::Provider;

/// Every provider with the catalogs its models are configured from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ListProvidersReply {
    /// Built-in providers in catalog order, then custom ones in creation order.
    pub providers: Vec<Provider>,
    /// Stored default model for new sessions; absent restores automatic selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<ModelChoice>,
    /// Capabilities each API format offers.
    pub capability_catalog: Vec<CapabilityCatalogItem>,
    /// Request parameters each API format offers.
    pub param_catalog: Vec<ParamCatalogItem>,
}

/// One capability an API format offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CapabilityCatalogItem {
    /// API format offering the capability.
    pub api_format: ApiFormat,
    /// Canonical string of the [`CapabilityKey`](crate::CapabilityKey).
    pub key: String,
    /// Where clients show the capability.
    pub surface: ParamSurface,
    /// Request field path shown in tooltips.
    pub wire: String,
    /// Vendors the capability is limited to; empty for every vendor.
    pub vendors: Vec<String>,
}

/// One request parameter an API format offers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ParamCatalogItem {
    /// API format offering the parameter.
    pub api_format: ApiFormat,
    /// Key, domain, and default a model mounts the parameter with.
    pub template: ParamSpec,
    /// Where clients show the parameter.
    pub surface: ParamSurface,
    /// Request field path shown in tooltips.
    pub wire: String,
    /// Group shown together; empty when the parameter stands alone.
    pub group: String,
    /// Step of numeric controls, when suggested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// Vendors the parameter is limited to; empty for every vendor.
    pub vendors: Vec<String>,
    /// Whether a model mounting the parameter is reasoning-capable.
    pub reasoning: bool,
}
