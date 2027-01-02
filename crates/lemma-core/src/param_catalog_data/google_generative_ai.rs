use crate::api_format::ApiFormat::GoogleGenerativeAi as GE;
use crate::extension_scope::CatalogScope::{Legacy, Standard};
use crate::model_param::ParamSurface::{Params as SP, Pill as SL};
use crate::param_catalog_data::{
    ParamCatalogEntry, UiSpec, choice, entry, flag, float, int, list, ui, ui_step,
};
use crate::param_key::ParamKey as K;

const GE_LEVELS: &[&str] = &["MINIMAL", "LOW", "MEDIUM", "HIGH", "XHIGH"];
const GE_TIERS: &[&str] = &["standard", "flex", "priority"];
const GE_TOOLS: &[&str] = &["AUTO", "NONE", "ANY", "VALIDATED"];
const GE_MEDIA: &[&str] = &[
    "MEDIA_RESOLUTION_LOW",
    "MEDIA_RESOLUTION_MEDIUM",
    "MEDIA_RESOLUTION_HIGH",
];

const U_STREAM: UiSpec = ui(SP, ":streamGenerateContent?alt=sse");
const U_STORE: UiSpec = ui(SP, "store");
const U_LEVEL: UiSpec = ui(SL, "generationConfig.thinkingConfig.thinkingLevel");
const U_BUDGET: UiSpec = ui_step(SP, "generationConfig.thinkingConfig.thinkingBudget", 1.0);
const U_INC_TH: UiSpec = ui(SP, "generationConfig.thinkingConfig.includeThoughts");
const U_TIER: UiSpec = ui(SL, "serviceTier");
const U_MAX_OUT: UiSpec = ui_step(SP, "generationConfig.maxOutputTokens", 1.0);
const U_FC_MODE: UiSpec = ui(SP, "toolConfig.functionCallingConfig.mode");
const U_TEMP: UiSpec = ui_step(SP, "generationConfig.temperature", 0.1);
const U_TOP_P: UiSpec = ui_step(SP, "generationConfig.topP", 0.05);
const U_TOP_K: UiSpec = ui_step(SP, "generationConfig.topK", 1.0);
const U_STOP: UiSpec = ui(SP, "generationConfig.stopSequences");
const U_PRES: UiSpec = ui_step(SP, "generationConfig.presencePenalty", 0.1);
const U_FREQ: UiSpec = ui_step(SP, "generationConfig.frequencyPenalty", 0.1);
const U_SEED: UiSpec = ui_step(SP, "generationConfig.seed", 1.0);
const U_MEDIA: UiSpec = ui(SP, "generationConfig.mediaResolution");

pub(super) const ENTRIES: &[ParamCatalogEntry] = &[
    entry(GE, K::Stream, flag(Some(true)), U_STREAM, Standard),
    entry(GE, K::Store, flag(Some(false)), U_STORE, Standard),
    entry(
        GE,
        K::ThinkingLevel,
        choice(GE_LEVELS, None),
        U_LEVEL,
        Standard,
    ),
    entry(
        GE,
        K::ThinkingBudget,
        int(Some(-1), Some(32_768), None),
        U_BUDGET,
        Legacy,
    ),
    entry(GE, K::IncludeThoughts, flag(Some(true)), U_INC_TH, Standard),
    entry(GE, K::ServiceTier, choice(GE_TIERS, None), U_TIER, Standard),
    entry(
        GE,
        K::MaxOutputTokens,
        int(Some(1), Some(65_536), None),
        U_MAX_OUT,
        Standard,
    ),
    entry(
        GE,
        K::FunctionCallingMode,
        choice(GE_TOOLS, None),
        U_FC_MODE,
        Standard,
    ),
    entry(GE, K::Temperature, float(0.0, 2.0, None), U_TEMP, Standard),
    entry(GE, K::TopP, float(0.0, 1.0, None), U_TOP_P, Standard),
    entry(
        GE,
        K::TopK,
        int(Some(1), Some(100), None),
        U_TOP_K,
        Standard,
    ),
    entry(GE, K::StopSequences, list(5), U_STOP, Standard),
    entry(
        GE,
        K::PresencePenalty,
        float(-2.0, 2.0, None),
        U_PRES,
        Standard,
    ),
    entry(
        GE,
        K::FrequencyPenalty,
        float(-2.0, 2.0, None),
        U_FREQ,
        Standard,
    ),
    entry(GE, K::Seed, int(None, None, None), U_SEED, Standard),
    entry(
        GE,
        K::MediaResolution,
        choice(GE_MEDIA, None),
        U_MEDIA,
        Standard,
    ),
];
