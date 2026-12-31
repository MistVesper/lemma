use crate::api_format::ApiFormat;
use crate::builtin_web_search::builtin_web_search;
use crate::capability_key::CapabilityKey;
use crate::model_param::{ParamSpec, WebSearchMode};

/// Whether a model mounts the built-in web search its vendor offers under `api_format`.
#[must_use]
pub fn offers_builtin_web_search(
    api_format: ApiFormat,
    capabilities: &[CapabilityKey],
    specs: &[ParamSpec],
) -> bool {
    builtin_web_search(api_format, capabilities, specs).is_some()
}

/// The web search mode of a turn: `chosen` while the model supports it, else local tools for
/// a model that calls tools and off for the rest.
#[must_use]
pub fn web_search_mode_for(
    chosen: Option<WebSearchMode>,
    api_format: ApiFormat,
    capabilities: &[CapabilityKey],
    specs: &[ParamSpec],
) -> WebSearchMode {
    match chosen {
        Some(mode @ (WebSearchMode::Off | WebSearchMode::Tool)) => mode,
        Some(WebSearchMode::Builtin)
            if offers_builtin_web_search(api_format, capabilities, specs) =>
        {
            WebSearchMode::Builtin
        }
        Some(WebSearchMode::Builtin) | None if capabilities.contains(&CapabilityKey::Tools) => {
            WebSearchMode::Tool
        }
        Some(WebSearchMode::Builtin) | None => WebSearchMode::Off,
    }
}
