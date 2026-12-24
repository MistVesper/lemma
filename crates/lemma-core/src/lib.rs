//! Canonical agent trace types, algebraic model parameter catalog, adapter contracts, and client wire contracts.

mod adapter;
mod content_block;
mod endpoint;
mod failure;
mod field_violation;
mod message;
mod model_error;
mod model_param;
mod model_registry;
mod model_request;
mod param_catalog;
mod param_catalog_data;
mod param_control;
mod param_controls;
mod param_derive;
mod param_key;
mod param_resolve;
mod param_state;
mod stream_event;
mod thinking_replay;
mod tool_call_replay;
mod tool_spec;
mod usage;
mod web_search_mode;
pub mod wire;

pub use adapter::{Adapter, BoxEventStream, Connector};
pub use content_block::{
    ContentBlock, TextContent, ThinkingContent, ToolCall, WebSearchContent, WebSearchSource,
    block_payload_bytes, json_payload_bytes,
};
pub use endpoint::{ApiFormat, Endpoint};
pub use failure::{Failure, FailureReason};
pub use field_violation::{Field, FieldRule, FieldViolation};
pub use message::{Message, StopReason};
pub use model_error::ModelError;
pub use model_param::{
    ModelCapabilities, ParamDomain, ParamSpec, ParamSurface, ParamValidationError, ParamValue,
    ParamViolation, TurnParams, WebSearchMode,
};
pub use model_registry::{
    ModelRegistry, RegistryBudget, RegistryModel, RegistryProvider, RegistryReasoning, same_host,
};
pub use model_request::ModelRequest;
pub use param_catalog::{new_model_defaults, validate_and_normalize_params};
pub use param_catalog_data::{
    CAPABILITY_CATALOG, CapabilityCatalogEntry, PARAM_CATALOG, ParamCatalogEntry, TemplateDomain,
};
pub use param_control::{ParamControl, ParamControlMeta, ParamControlVariant};
pub use param_controls::{param_controls, turn_params};
pub use param_key::ParamKey;
pub use param_resolve::{
    BuiltinWebSearchWire, CacheControlWire, PromptCacheWire, ResolvedTurnPlan, ResolvedWireParams,
    resolve_turn_params,
};
pub use param_state::ParamState;
pub use stream_event::StreamEvent;
pub use thinking_replay::ThinkingReplay;
pub use tool_call_replay::ToolCallReplay;
pub use tool_spec::ToolSpec;
pub use usage::Usage;
pub use web_search_mode::{offers_builtin_web_search, web_search_mode_for};

#[cfg(feature = "uniffi")]
uniffi::setup_scaffolding!();
