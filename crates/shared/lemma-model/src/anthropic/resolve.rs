use crate::openai_chat::filter_allowed;
use crate::request_options::WebSearchMode;

use super::enums::{AnthropicCacheControl, AnthropicThinkingType, AnthropicWebSearchOptions};
use super::features::{
    AnthropicFeatures, AnthropicFloatRangeFeature, AnthropicIntRangeFeature,
    AnthropicTokenLimitFeature, AnthropicWebSearchFeature,
};
use super::options::{AnthropicOptions, AnthropicRequest};

const DEFAULT_MAX_STOP_SEQUENCES: u32 = 4;

/// Intersected turn behavior produced from [`AnthropicFeatures`] and caller options.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedAnthropic {
    /// Whether client function tools and tool history are active.
    pub tool_calling: bool,
    /// Whether historical thinking blocks may be replayed in context.
    pub thinking_enabled: bool,
    /// Whether a server-side built-in web search tool is active on this turn.
    pub builtin_web_search: bool,
    /// Whether a server-side built-in URL fetch tool is active on this turn.
    pub builtin_web_fetch: bool,
    /// Adapter wire request parameters.
    pub request: AnthropicRequest,
}

impl AnthropicFeatures {
    /// Intersects `raw` caller options and `web_search_mode` against this model's capabilities.
    #[must_use]
    pub fn resolve(
        &self,
        web_search_mode: WebSearchMode,
        raw: Option<&AnthropicOptions>,
    ) -> ResolvedAnthropic {
        let defaults;
        let raw = match raw {
            Some(opts) => opts,
            None => {
                defaults = self.default_options();
                &defaults
            }
        };
        let thinking = filter_allowed(
            raw.thinking,
            self.thinking.as_ref().map(|f| f.types.as_slice()),
        );
        let display_allowed = !matches!(
            thinking,
            Some(AnthropicThinkingType::Disabled | AnthropicThinkingType::BetweenTools)
        );
        let thinking_display = display_allowed
            .then(|| {
                filter_allowed(
                    raw.thinking_display,
                    self.thinking_display.as_ref().map(|f| f.values.as_slice()),
                )
            })
            .flatten();
        let thinking_budget_tokens = (thinking == Some(AnthropicThinkingType::Enabled))
            .then(|| clamp_int(raw.thinking_budget_tokens, self.thinking_budget_tokens))
            .flatten();
        let (web_search, deepseek_web_search) = self.resolve_web_search(web_search_mode, raw);
        let options = AnthropicOptions {
            stream: self.stream.and(raw.stream),
            max_tokens: clamp_token_limit(raw.max_tokens, self.max_tokens),
            effort: filter_allowed(
                raw.effort,
                self.effort.as_ref().map(|f| f.values.as_slice()),
            ),
            thinking,
            thinking_display,
            thinking_budget_tokens,
            web_search,
            deepseek_web_search,
            cache_control: self.cache_control.as_ref().and_then(|spec| {
                raw.cache_control.map(|ctrl| AnthropicCacheControl {
                    ttl: ctrl
                        .ttl
                        .filter(|t| spec.ttls.is_empty() || spec.ttls.contains(t)),
                })
            }),
            tool_choice: filter_allowed(
                raw.tool_choice,
                self.tool_choice.as_ref().map(|f| f.values.as_slice()),
            ),
            disable_parallel_tool_use: self
                .disable_parallel_tool_use
                .and(raw.disable_parallel_tool_use),
            service_tier: filter_allowed(
                raw.service_tier,
                self.service_tier.as_ref().map(|f| f.values.as_slice()),
            ),
            speed: filter_allowed(raw.speed, self.speed.as_ref().map(|f| f.values.as_slice())),
            stop_sequences: self.resolve_stop_sequences(&raw.stop_sequences),
            temperature: clamp_float(raw.temperature, self.temperature),
            top_p: clamp_float(raw.top_p, self.top_p),
            top_k: clamp_int(raw.top_k, self.top_k),
        };
        let has_thinking = self.thinking.is_some()
            || self.effort.is_some()
            || self.thinking_display.is_some()
            || self.thinking_budget_tokens.is_some();
        let thinking_disabled = thinking == Some(AnthropicThinkingType::Disabled);
        let builtin_web_search = options.web_search.is_some() || options.deepseek_web_search;
        let builtin_web_fetch = options.deepseek_web_search;
        ResolvedAnthropic {
            tool_calling: self.tools,
            thinking_enabled: has_thinking && !thinking_disabled,
            builtin_web_search,
            builtin_web_fetch,
            request: AnthropicRequest { options },
        }
    }

    fn default_options(&self) -> AnthropicOptions {
        AnthropicOptions {
            stream: self.stream.and_then(|f| f.default_value),
            max_tokens: self.max_tokens.and_then(|f| f.default_value),
            effort: self.effort.as_ref().and_then(|f| f.default_value),
            thinking: self.thinking.as_ref().and_then(|f| f.default_type),
            thinking_display: self.thinking_display.as_ref().and_then(|f| f.default_value),
            thinking_budget_tokens: self.thinking_budget_tokens.and_then(|f| f.default_value),
            web_search: None,
            deepseek_web_search: false,
            cache_control: self.cache_control.as_ref().and_then(|f| f.default_value),
            tool_choice: self.tool_choice.as_ref().and_then(|f| f.default_value),
            disable_parallel_tool_use: self.disable_parallel_tool_use.and_then(|f| f.default_value),
            service_tier: self.service_tier.as_ref().and_then(|f| f.default_value),
            speed: self.speed.as_ref().and_then(|f| f.default_value),
            stop_sequences: Vec::new(),
            temperature: self.temperature.and_then(|f| f.default_value),
            top_p: self.top_p.and_then(|f| f.default_value),
            top_k: self.top_k.and_then(|f| f.default_value),
        }
    }

    fn resolve_web_search(
        &self,
        mode: WebSearchMode,
        raw: &AnthropicOptions,
    ) -> (Option<AnthropicWebSearchOptions>, bool) {
        if matches!(mode, WebSearchMode::Off | WebSearchMode::Tool) {
            return (None, false);
        }
        let web_search = self.web_search.and_then(|spec| {
            let explicit = raw.web_search.map(|req| AnthropicWebSearchOptions {
                max_uses: clamp_max_uses(req.max_uses, spec),
            });
            if explicit.is_some() {
                return explicit;
            }
            (mode == WebSearchMode::Builtin).then(|| AnthropicWebSearchOptions {
                max_uses: clamp_max_uses(spec.default_max_uses, spec),
            })
        });
        let auto_builtin = mode == WebSearchMode::Builtin && web_search.is_none();
        let deepseek = self.deepseek_web_search && (raw.deepseek_web_search || auto_builtin);
        (web_search, deepseek)
    }

    fn resolve_stop_sequences(&self, raw: &[String]) -> Vec<String> {
        let Some(spec) = self.stop_sequences else {
            return Vec::new();
        };
        let cap = if spec.max_sequences == 0 {
            DEFAULT_MAX_STOP_SEQUENCES
        } else {
            spec.max_sequences
        } as usize;
        raw.iter()
            .filter(|s| !s.is_empty())
            .take(cap)
            .cloned()
            .collect()
    }
}

fn clamp_max_uses(value: Option<u32>, spec: AnthropicWebSearchFeature) -> Option<u32> {
    value.map(|v| match spec.max_uses_limit {
        Some(limit) if limit > 0 => v.clamp(1, limit),
        _ => v.max(1),
    })
}

fn clamp_token_limit(value: Option<u32>, spec: Option<AnthropicTokenLimitFeature>) -> Option<u32> {
    let spec = spec?;
    value.map(|v| {
        if spec.max > 0 {
            v.clamp(1, spec.max)
        } else {
            v.max(1)
        }
    })
}

fn clamp_int(value: Option<u32>, spec: Option<AnthropicIntRangeFeature>) -> Option<u32> {
    let spec = spec?;
    value.map(|v| {
        if spec.max >= spec.min {
            v.clamp(spec.min, spec.max)
        } else {
            v.max(spec.min)
        }
    })
}

fn clamp_float(value: Option<f64>, spec: Option<AnthropicFloatRangeFeature>) -> Option<f64> {
    let spec = spec?;
    value.map(|v| {
        if spec.max >= spec.min {
            v.clamp(spec.min, spec.max)
        } else {
            v
        }
    })
}
