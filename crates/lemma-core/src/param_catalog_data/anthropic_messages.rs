use crate::api_format::ApiFormat::AnthropicMessages as AN;
use crate::extension_scope::CatalogScope::{Legacy, Standard};
use crate::model_param::ParamSurface::{Params as SP, Pill as SL, Web as SW};
use crate::param_catalog_data::{
    ParamCatalogEntry, UiSpec, choice, entry, flag, float, int, list, ui, ui_grp, ui_step,
};
use crate::param_key::ParamKey as K;

const AN_EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];
const AN_THINKING: &[&str] = &["adaptive", "enabled", "disabled", "between_tools"];
const AN_DISPLAY: &[&str] = &["summarized", "omitted"];
const AN_CACHE_TTLS: &[&str] = &["5m", "1h"];
const AN_TIERS: &[&str] = &["auto", "standard_only"];
const AN_SPEEDS: &[&str] = &["standard", "fast"];
const AN_TOOLS: &[&str] = &["auto", "none", "any"];

const U_STREAM: UiSpec = ui(SP, "stream");
const U_MAX_TOK: UiSpec = ui_step(SP, "max_tokens", 1.0);
const U_EFFORT: UiSpec = ui(SL, "output_config.effort");
const U_THINK: UiSpec = ui(SL, "thinking.type");
const U_DISP: UiSpec = ui(SP, "thinking.display");
const U_BUDGET: UiSpec = ui_step(SP, "thinking.budget_tokens", 1_024.0);
const U_WEB_USES: UiSpec = ui_step(SW, "tools[].type: \"web_search_20250305\"", 1.0);
const U_CC: UiSpec = ui_grp(SP, "cache_control", "cache_control");
const U_CC_TTL: UiSpec = ui_grp(SP, "cache_control.ttl", "cache_control");
const U_TOOLS: UiSpec = ui(SP, "tool_choice.type");
const U_NO_PAR: UiSpec = ui(SP, "tool_choice.disable_parallel_tool_use");
const U_TIER: UiSpec = ui(SL, "service_tier");
const U_SPEED: UiSpec = ui(SL, "speed");
const U_STOP: UiSpec = ui(SP, "stop_sequences");
const U_TEMP: UiSpec = ui_step(SP, "temperature", 0.1);
const U_TOP_P: UiSpec = ui_step(SP, "top_p", 0.05);
const U_TOP_K: UiSpec = ui_step(SP, "top_k", 1.0);

pub(super) const ENTRIES: &[ParamCatalogEntry] = &[
    entry(AN, K::Stream, flag(Some(true)), U_STREAM, Standard),
    entry(
        AN,
        K::MaxTokens,
        int(Some(1), None, Some(32_768)),
        U_MAX_TOK,
        Standard,
    ),
    entry(AN, K::Effort, choice(AN_EFFORTS, None), U_EFFORT, Standard),
    entry(
        AN,
        K::Thinking,
        choice(AN_THINKING, Some("adaptive")),
        U_THINK,
        Standard,
    ),
    entry(
        AN,
        K::ThinkingDisplay,
        choice(AN_DISPLAY, Some("summarized")),
        U_DISP,
        Standard,
    ),
    entry(
        AN,
        K::ThinkingBudgetTokens,
        int(Some(1_024), Some(32_000), None),
        U_BUDGET,
        Legacy,
    ),
    entry(
        AN,
        K::WebSearchMaxUses,
        int(Some(1), None, None),
        U_WEB_USES,
        Standard,
    ),
    entry(AN, K::CacheControl, flag(Some(true)), U_CC, Standard),
    entry(
        AN,
        K::CacheControlTtl,
        choice(AN_CACHE_TTLS, None),
        U_CC_TTL,
        Standard,
    ),
    entry(AN, K::ToolChoice, choice(AN_TOOLS, None), U_TOOLS, Standard),
    entry(
        AN,
        K::DisableParallelToolUse,
        flag(None),
        U_NO_PAR,
        Standard,
    ),
    entry(AN, K::ServiceTier, choice(AN_TIERS, None), U_TIER, Standard),
    entry(AN, K::Speed, choice(AN_SPEEDS, None), U_SPEED, Standard),
    entry(AN, K::StopSequences, list(4), U_STOP, Standard),
    entry(AN, K::Temperature, float(0.0, 1.0, None), U_TEMP, Legacy),
    entry(AN, K::TopP, float(0.0, 1.0, None), U_TOP_P, Legacy),
    entry(AN, K::TopK, int(Some(1), Some(100), None), U_TOP_K, Legacy),
];
