use crate::endpoint::ApiFormat::AnthropicMessages as AN;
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
const AN_TOOLS: &[&str] = &["auto", "none", "any", "any_first_step"];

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
    entry(AN, K::Stream, flag(Some(true)), U_STREAM, &[]),
    entry(
        AN,
        K::MaxTokens,
        int(Some(1), Some(32_768), Some(32_768), Some(1)),
        U_MAX_TOK,
        &[],
    ),
    entry(AN, K::Effort, choice(AN_EFFORTS, None), U_EFFORT, &[]),
    entry(
        AN,
        K::Thinking,
        choice(AN_THINKING, Some("adaptive")),
        U_THINK,
        &[],
    ),
    entry(
        AN,
        K::ThinkingDisplay,
        choice(AN_DISPLAY, Some("summarized")),
        U_DISP,
        &[],
    ),
    entry(
        AN,
        K::ThinkingBudgetTokens,
        int(Some(1_024), Some(32_000), None, Some(1_024)),
        U_BUDGET,
        &["legacy"],
    ),
    entry(
        AN,
        K::WebSearchMaxUses,
        int(Some(1), None, None, Some(1)),
        U_WEB_USES,
        &[],
    ),
    entry(AN, K::CacheControl, flag(Some(true)), U_CC, &[]),
    entry(
        AN,
        K::CacheControlTtl,
        choice(AN_CACHE_TTLS, None),
        U_CC_TTL,
        &[],
    ),
    entry(AN, K::ToolChoice, choice(AN_TOOLS, None), U_TOOLS, &[]),
    entry(AN, K::DisableParallelToolUse, flag(None), U_NO_PAR, &[]),
    entry(AN, K::ServiceTier, choice(AN_TIERS, None), U_TIER, &[]),
    entry(AN, K::Speed, choice(AN_SPEEDS, None), U_SPEED, &[]),
    entry(AN, K::StopSequences, list(4), U_STOP, &[]),
    entry(
        AN,
        K::Temperature,
        float(0.0, 1.0, None),
        U_TEMP,
        &["legacy"],
    ),
    entry(AN, K::TopP, float(0.0, 1.0, None), U_TOP_P, &["legacy"]),
    entry(
        AN,
        K::TopK,
        int(Some(1), Some(100), None, Some(1)),
        U_TOP_K,
        &["legacy"],
    ),
];
