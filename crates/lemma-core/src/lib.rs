//! Canonical agent trace types, the algebraic model parameter catalog, and client wire contracts.
//!
//! Free of I/O and async runtimes, so that it also compiles to WebAssembly.

mod api_format;
mod builtin_web_search;
mod capability_key;
mod content_block;
mod endpoint_id;
mod extension_scope;
mod failure;
mod field_violation;
mod known_vendor;
mod message;
mod model_choice;
mod model_features;
mod model_param;
mod param_catalog;
mod param_catalog_data;
mod param_control;
mod param_controls;
mod param_key;
mod param_state;
mod thinking_replay;
mod tool_call_replay;
mod tool_spec;
mod usage;
mod web_search_mode;
pub mod wire;

pub use api_format::ApiFormat;
pub use builtin_web_search::{BuiltinWebSearch, builtin_web_search};
pub use capability_key::CapabilityKey;
pub use content_block::{
    ContentBlock, TextContent, ThinkingContent, ToolCall, WebSearchContent, WebSearchSource,
};
pub use endpoint_id::{format_endpoint_id, parse_endpoint_id};
pub use extension_scope::{CatalogScope, ExtensionScope};
pub use failure::{Failure, FailureReason};
pub use field_violation::{Field, FieldRule, FieldViolation};
pub use known_vendor::KnownVendor;
pub use message::{Message, StopReason};
pub use model_choice::ModelChoice;
pub use model_features::{
    ModelCapabilityBadge, capability_enabled, model_capability_badges, with_capability,
    with_model_param,
};
pub use model_param::{
    ParamDomain, ParamSpec, ParamSurface, ParamValidationError, ParamValue, ParamViolation,
    TurnParams, WebSearchMode,
};
pub use param_catalog::{
    new_model_defaults, validate_and_normalize_capabilities, validate_and_normalize_params,
};
pub use param_catalog_data::{
    CAPABILITY_CATALOG, CapabilityCatalogEntry, PARAM_CATALOG, ParamCatalogEntry, TemplateDomain,
};
pub use param_control::{ParamControl, ParamControlMeta, ParamControlVariant};
pub use param_controls::{param_controls, turn_params};
pub use param_key::ParamKey;
pub use param_state::ParamState;
pub use thinking_replay::ThinkingReplay;
pub use tool_call_replay::ToolCallReplay;
pub use tool_spec::ToolSpec;
pub use usage::Usage;
pub use web_search_mode::{offers_builtin_web_search, web_search_mode_for};

#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!();
