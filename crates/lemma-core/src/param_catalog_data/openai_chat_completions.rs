use crate::api_format::ApiFormat::OpenAiChatCompletions as OC;
use crate::extension_scope::CatalogScope::{Generic, Legacy, Standard, Vendors};
use crate::known_vendor::KnownVendor::{Deepseek, Glm, Kimi, Openai, Qwen};
use crate::model_param::ParamSurface::{Params as SP, Pill as SL, Web as SW};
use crate::param_catalog_data::{
    ParamCatalogEntry, UiSpec, choice, entry, flag, float, int, list, ui, ui_grp, ui_step,
};
use crate::param_key::ParamKey as K;

const OA_EFFORTS: &[&str] = &["none", "minimal", "low", "medium", "high", "xhigh", "max"];
const OA_THINKING: &[&str] = &["enabled", "disabled"];
const OC_TIERS: &[&str] = &["auto", "default", "flex", "scale", "priority", "fast"];
const OA_SEARCH_CTX: &[&str] = &["low", "medium", "high"];
const OA_VERB: &[&str] = &["low", "medium", "high"];
const OA_CACHE_MODES: &[&str] = &["implicit", "explicit"];
const OC_CACHE_TTLS: &[&str] = &["30m"];
const OA_RETENTION: &[&str] = &["in_memory", "24h"];
const OA_TOOLS: &[&str] = &["auto", "none", "required"];

const U_EFFORT: UiSpec = ui(SL, "reasoning_effort");
const U_THINK: UiSpec = ui(SL, "thinking.type");
const U_EN_THINK: UiSpec = ui(SL, "enable_thinking");
const U_TIER: UiSpec = ui(SL, "service_tier");
const U_WEB_CTX: UiSpec = ui(SW, "web_search_options.search_context_size");
const U_MAX_COMP: UiSpec = ui_step(SP, "max_completion_tokens", 1.0);
const U_MAX_TOK: UiSpec = ui_step(SP, "max_tokens", 1.0);
const U_VERB: UiSpec = ui(SP, "verbosity");
const U_PCACHE: UiSpec = ui_grp(SP, "prompt_cache_options", "prompt_cache");
const U_PC_MODE: UiSpec = ui_grp(SP, "prompt_cache_options.mode", "prompt_cache");
const U_PC_TTL: UiSpec = ui_grp(SP, "prompt_cache_options.ttl", "prompt_cache");
const U_PC_RET: UiSpec = ui(SP, "prompt_cache_retention");
const U_TEMP: UiSpec = ui_step(SP, "temperature", 0.1);
const U_TOP_P: UiSpec = ui_step(SP, "top_p", 0.05);
const U_TOP_K: UiSpec = ui_step(SP, "top_k", 1.0);
const U_FREQ: UiSpec = ui_step(SP, "frequency_penalty", 0.1);
const U_PRES: UiSpec = ui_step(SP, "presence_penalty", 0.1);
const U_PAR: UiSpec = ui(SP, "parallel_tool_calls");
const U_STOP: UiSpec = ui(SP, "stop");
const U_STREAM: UiSpec = ui(SP, "stream");
const U_STORE: UiSpec = ui(SP, "store");
const U_TOOLS: UiSpec = ui(SP, "tool_choice");

pub(super) const ENTRIES: &[ParamCatalogEntry] = &[
    entry(
        OC,
        K::ReasoningEffort,
        choice(OA_EFFORTS, None),
        U_EFFORT,
        Vendors(&[Openai, Deepseek]),
    ),
    entry(
        OC,
        K::Thinking,
        choice(OA_THINKING, Some("enabled")),
        U_THINK,
        Vendors(&[Deepseek, Glm, Kimi]),
    ),
    entry(
        OC,
        K::EnableThinking,
        flag(None),
        U_EN_THINK,
        Vendors(&[Qwen]),
    ),
    entry(
        OC,
        K::ServiceTier,
        choice(OC_TIERS, None),
        U_TIER,
        Vendors(&[Openai]),
    ),
    entry(
        OC,
        K::WebSearchContextSize,
        choice(OA_SEARCH_CTX, Some("medium")),
        U_WEB_CTX,
        Vendors(&[Openai]),
    ),
    entry(
        OC,
        K::MaxCompletionTokens,
        int(Some(1), Some(32_768), None),
        U_MAX_COMP,
        Standard,
    ),
    entry(
        OC,
        K::MaxTokens,
        int(Some(1), Some(32_768), None),
        U_MAX_TOK,
        Legacy,
    ),
    entry(
        OC,
        K::Verbosity,
        choice(OA_VERB, None),
        U_VERB,
        Vendors(&[Openai]),
    ),
    entry(
        OC,
        K::PromptCache,
        flag(Some(true)),
        U_PCACHE,
        Vendors(&[Openai]),
    ),
    entry(
        OC,
        K::PromptCacheMode,
        choice(OA_CACHE_MODES, None),
        U_PC_MODE,
        Vendors(&[Openai]),
    ),
    entry(
        OC,
        K::PromptCacheTtl,
        choice(OC_CACHE_TTLS, None),
        U_PC_TTL,
        Vendors(&[Openai]),
    ),
    entry(
        OC,
        K::PromptCacheRetention,
        choice(OA_RETENTION, None),
        U_PC_RET,
        Legacy,
    ),
    entry(OC, K::Temperature, float(0.0, 2.0, None), U_TEMP, Standard),
    entry(OC, K::TopP, float(0.0, 1.0, None), U_TOP_P, Standard),
    entry(OC, K::TopK, int(Some(1), Some(100), None), U_TOP_K, Generic),
    entry(
        OC,
        K::FrequencyPenalty,
        float(-2.0, 2.0, None),
        U_FREQ,
        Standard,
    ),
    entry(
        OC,
        K::PresencePenalty,
        float(-2.0, 2.0, None),
        U_PRES,
        Standard,
    ),
    entry(OC, K::ParallelToolCalls, flag(None), U_PAR, Standard),
    entry(OC, K::Stop, list(4), U_STOP, Standard),
    entry(OC, K::Stream, flag(Some(true)), U_STREAM, Standard),
    entry(OC, K::Store, flag(None), U_STORE, Vendors(&[Openai])),
    entry(OC, K::ToolChoice, choice(OA_TOOLS, None), U_TOOLS, Standard),
];
