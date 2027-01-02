use crate::api_format::ApiFormat::OpenAiResponses as OR;
use crate::extension_scope::CatalogScope::{Legacy, Standard};
use crate::model_param::ParamSurface::{Params as SP, Pill as SL, Web as SW};
use crate::param_catalog_data::{
    ParamCatalogEntry, UiSpec, choice, entry, flag, float, int, ui, ui_grp, ui_step,
};
use crate::param_key::ParamKey as K;

const OA_EFFORTS: &[&str] = &["none", "minimal", "low", "medium", "high", "xhigh", "max"];
const OR_TIERS: &[&str] = &[
    "auto",
    "default",
    "flex",
    "scale",
    "priority",
    "fast",
    "ultrafast",
];
const OA_SEARCH_CTX: &[&str] = &["low", "medium", "high"];
const OA_VERB: &[&str] = &["low", "medium", "high"];
const OA_CACHE_MODES: &[&str] = &["implicit", "explicit"];
const OR_CACHE_TTLS: &[&str] = &["30m", "12h"];
const OA_RETENTION: &[&str] = &["in_memory", "24h"];
const OA_TOOLS: &[&str] = &["auto", "none", "required"];
const OR_SUMMARY: &[&str] = &["auto", "concise", "detailed"];
const OR_CTX: &[&str] = &["auto", "current_turn", "all_turns"];
const OR_MODE: &[&str] = &["standard", "pro"];

const U_STREAM: UiSpec = ui(SP, "stream");
const U_STORE: UiSpec = ui(SP, "store");
const U_EFFORT: UiSpec = ui(SL, "reasoning.effort");
const U_SUM: UiSpec = ui(SP, "reasoning.summary");
const U_CTX: UiSpec = ui(SP, "reasoning.context");
const U_MODE: UiSpec = ui(SP, "reasoning.mode");
const U_TIER: UiSpec = ui(SL, "service_tier");
const U_WEB_CTX: UiSpec = ui(SW, "tools[].type: \"web_search\"");
const U_TOOLS: UiSpec = ui(SP, "tool_choice");
const U_MAX_OUT: UiSpec = ui_step(SP, "max_output_tokens", 1.0);
const U_MAX_CALLS: UiSpec = ui_step(SP, "max_tool_calls", 1.0);
const U_VERB: UiSpec = ui(SP, "text.verbosity");
const U_PCACHE: UiSpec = ui_grp(SP, "prompt_cache_options", "prompt_cache");
const U_PC_MODE: UiSpec = ui_grp(SP, "prompt_cache_options.mode", "prompt_cache");
const U_PC_TTL: UiSpec = ui_grp(SP, "prompt_cache_options.ttl", "prompt_cache");
const U_PC_RET: UiSpec = ui(SP, "prompt_cache_retention");
const U_TEMP: UiSpec = ui_step(SP, "temperature", 0.1);
const U_TOP_P: UiSpec = ui_step(SP, "top_p", 0.05);
const U_PAR: UiSpec = ui(SP, "parallel_tool_calls");

pub(super) const ENTRIES: &[ParamCatalogEntry] = &[
    entry(OR, K::Stream, flag(Some(true)), U_STREAM, Standard),
    entry(OR, K::Store, flag(Some(false)), U_STORE, Standard),
    entry(
        OR,
        K::ReasoningEffort,
        choice(OA_EFFORTS, None),
        U_EFFORT,
        Standard,
    ),
    entry(
        OR,
        K::ReasoningSummary,
        choice(OR_SUMMARY, None),
        U_SUM,
        Standard,
    ),
    entry(
        OR,
        K::ReasoningContext,
        choice(OR_CTX, None),
        U_CTX,
        Standard,
    ),
    entry(
        OR,
        K::ReasoningMode,
        choice(OR_MODE, None),
        U_MODE,
        Standard,
    ),
    entry(OR, K::ServiceTier, choice(OR_TIERS, None), U_TIER, Standard),
    entry(
        OR,
        K::WebSearchContextSize,
        choice(OA_SEARCH_CTX, Some("medium")),
        U_WEB_CTX,
        Standard,
    ),
    entry(OR, K::ToolChoice, choice(OA_TOOLS, None), U_TOOLS, Standard),
    entry(
        OR,
        K::MaxOutputTokens,
        int(Some(1), Some(32_768), None),
        U_MAX_OUT,
        Standard,
    ),
    entry(
        OR,
        K::MaxToolCalls,
        int(Some(1), Some(32), None),
        U_MAX_CALLS,
        Standard,
    ),
    entry(
        OR,
        K::TextVerbosity,
        choice(OA_VERB, None),
        U_VERB,
        Standard,
    ),
    entry(OR, K::PromptCache, flag(Some(true)), U_PCACHE, Standard),
    entry(
        OR,
        K::PromptCacheMode,
        choice(OA_CACHE_MODES, None),
        U_PC_MODE,
        Standard,
    ),
    entry(
        OR,
        K::PromptCacheTtl,
        choice(OR_CACHE_TTLS, None),
        U_PC_TTL,
        Standard,
    ),
    entry(
        OR,
        K::PromptCacheRetention,
        choice(OA_RETENTION, None),
        U_PC_RET,
        Legacy,
    ),
    entry(OR, K::Temperature, float(0.0, 2.0, None), U_TEMP, Standard),
    entry(OR, K::TopP, float(0.0, 1.0, None), U_TOP_P, Standard),
    entry(OR, K::ParallelToolCalls, flag(None), U_PAR, Standard),
];
