use crate::openai_chat::filter_allowed;
use crate::request_options::WebSearchMode;

use super::features::{
    GeminiFeatures, GeminiFloatRangeFeature, GeminiIntRangeFeature, GeminiThinkingBudgetFeature,
    GeminiTokenLimitFeature,
};
use super::options::{GeminiOptions, GeminiRequest};

const DEFAULT_MAX_STOP_SEQUENCES: u32 = 5;

/// Intersected turn behavior produced from [`GeminiFeatures`] and caller options.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedGemini {
    /// Whether client function tools and tool history are active.
    pub tool_calling: bool,
    /// Whether historical thinking blocks may be replayed in context.
    pub thinking_enabled: bool,
    /// Whether server-side `googleSearch` grounding is active on this turn.
    pub builtin_web_search: bool,
    /// Whether server-side `urlContext` URL retrieval is active on this turn.
    pub builtin_web_fetch: bool,
    /// Adapter wire request parameters.
    pub request: GeminiRequest,
}

impl GeminiFeatures {
    /// Intersects `raw` caller options and `web_search_mode` against this model's capabilities.
    #[must_use]
    pub fn resolve(
        &self,
        web_search_mode: WebSearchMode,
        raw: Option<&GeminiOptions>,
    ) -> ResolvedGemini {
        let defaults;
        let raw = match raw {
            Some(opts) => opts,
            None => {
                defaults = self.default_options();
                &defaults
            }
        };
        let thinking_level = filter_allowed(
            raw.thinking_level,
            self.thinking_level.as_ref().map(|f| f.values.as_slice()),
        );
        let thinking_budget = thinking_level
            .is_none()
            .then(|| clamp_budget(raw.thinking_budget, self.thinking_budget))
            .flatten();
        let (google_search, url_context) = self.resolve_web_tools(web_search_mode, raw);
        let options = GeminiOptions {
            stream: self.stream.and(raw.stream),
            store: self.store.and(raw.store),
            thinking_level,
            thinking_budget,
            include_thoughts: self.include_thoughts.and(raw.include_thoughts),
            service_tier: filter_allowed(
                raw.service_tier,
                self.service_tier.as_ref().map(|f| f.values.as_slice()),
            ),
            max_output_tokens: clamp_token_limit(raw.max_output_tokens, self.max_output_tokens),
            function_calling_mode: filter_allowed(
                raw.function_calling_mode,
                self.function_calling_mode
                    .as_ref()
                    .map(|f| f.values.as_slice()),
            ),
            google_search,
            url_context,
            temperature: clamp_float(raw.temperature, self.temperature),
            top_p: clamp_float(raw.top_p, self.top_p),
            top_k: clamp_int(raw.top_k, self.top_k),
            stop_sequences: self.resolve_stop_sequences(&raw.stop_sequences),
            presence_penalty: clamp_float(raw.presence_penalty, self.presence_penalty),
            frequency_penalty: clamp_float(raw.frequency_penalty, self.frequency_penalty),
            seed: self.seed.and(raw.seed),
            media_resolution: filter_allowed(
                raw.media_resolution,
                self.media_resolution.as_ref().map(|f| f.values.as_slice()),
            ),
        };
        let has_thinking = self.thinking_level.is_some()
            || self.thinking_budget.is_some()
            || self.include_thoughts.is_some();
        let thinking_disabled =
            options.thinking_level.is_none() && options.thinking_budget == Some(0);
        let builtin_web_search = options.google_search;
        let builtin_web_fetch = options.url_context;
        ResolvedGemini {
            tool_calling: self.tools,
            thinking_enabled: has_thinking && !thinking_disabled,
            builtin_web_search,
            builtin_web_fetch,
            request: GeminiRequest { options },
        }
    }

    fn default_options(&self) -> GeminiOptions {
        GeminiOptions {
            stream: self.stream.and_then(|f| f.default_value),
            store: self.store.and_then(|f| f.default_value),
            thinking_level: self.thinking_level.as_ref().and_then(|f| f.default_value),
            thinking_budget: self.thinking_budget.and_then(|f| f.default_value),
            include_thoughts: self.include_thoughts.and_then(|f| f.default_value),
            service_tier: self.service_tier.as_ref().and_then(|f| f.default_value),
            max_output_tokens: self.max_output_tokens.and_then(|f| f.default_value),
            function_calling_mode: self
                .function_calling_mode
                .as_ref()
                .and_then(|f| f.default_value),
            google_search: false,
            url_context: false,
            temperature: self.temperature.and_then(|f| f.default_value),
            top_p: self.top_p.and_then(|f| f.default_value),
            top_k: self.top_k.and_then(|f| f.default_value),
            stop_sequences: Vec::new(),
            presence_penalty: self.presence_penalty.and_then(|f| f.default_value),
            frequency_penalty: self.frequency_penalty.and_then(|f| f.default_value),
            seed: self.seed.and_then(|f| f.default_value),
            media_resolution: self.media_resolution.as_ref().and_then(|f| f.default_value),
        }
    }

    fn resolve_web_tools(&self, mode: WebSearchMode, raw: &GeminiOptions) -> (bool, bool) {
        match mode {
            WebSearchMode::Off | WebSearchMode::Tool => (false, false),
            WebSearchMode::Builtin => (self.google_search, self.url_context),
            WebSearchMode::Unspecified => (
                self.google_search && raw.google_search,
                self.url_context && raw.url_context,
            ),
        }
    }

    fn resolve_stop_sequences(&self, raw: &[String]) -> Vec<String> {
        let Some(spec) = self.stop_sequences else {
            return Vec::new();
        };
        let cap = if spec.max_sequences == 0 {
            DEFAULT_MAX_STOP_SEQUENCES
        } else {
            spec.max_sequences
        };
        raw.iter()
            .filter(|s| !s.is_empty())
            .take(cap as usize)
            .cloned()
            .collect()
    }
}

fn clamp_token_limit(value: Option<u32>, spec: Option<GeminiTokenLimitFeature>) -> Option<u32> {
    let spec = spec?;
    let val = value?;
    if val == 0 {
        return None;
    }
    Some(if spec.max > 0 { val.min(spec.max) } else { val })
}

fn clamp_int(value: Option<u32>, spec: Option<GeminiIntRangeFeature>) -> Option<u32> {
    let spec = spec?;
    let val = value?;
    if spec.min <= spec.max && spec.max > 0 {
        Some(val.clamp(spec.min, spec.max))
    } else {
        Some(val)
    }
}

fn clamp_budget(value: Option<i32>, spec: Option<GeminiThinkingBudgetFeature>) -> Option<i32> {
    let spec = spec?;
    let val = value?;
    if spec.min <= spec.max {
        Some(val.clamp(spec.min, spec.max))
    } else {
        Some(val)
    }
}

fn clamp_float(value: Option<f64>, spec: Option<GeminiFloatRangeFeature>) -> Option<f64> {
    let spec = spec?;
    let val = value?;
    if !val.is_finite() {
        return None;
    }
    if spec.min <= spec.max {
        Some(val.clamp(spec.min, spec.max))
    } else {
        Some(val)
    }
}
