use crate::request_options::WebSearchMode;

use super::enums::{
    OpenaiPromptCacheOptions, OpenaiReasoningEffort, OpenaiThinkingType, OpenaiWebSearchOptions,
};
use super::features::{OpenaiChatFeatures, OpenaiFloatRangeFeature, OpenaiTokenLimitFeature};
use super::options::{OpenaiChatOptions, OpenaiChatRequest};

const DEFAULT_MAX_STOP_SEQUENCES: u32 = 4;

/// Intersected turn behavior produced from [`OpenaiChatFeatures`] and caller options.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedOpenaiChat {
    /// Whether function tools and tool history are active.
    pub tool_calling: bool,
    /// Whether historical thinking blocks may be replayed in context.
    pub thinking_enabled: bool,
    /// Whether a server-side built-in web search mechanism is active on this turn.
    pub builtin_web_search: bool,
    /// Whether a server-side built-in URL fetch mechanism is active on this turn.
    pub builtin_web_fetch: bool,
    /// Adapter wire request parameters.
    pub request: OpenaiChatRequest,
}

impl OpenaiChatFeatures {
    /// Intersects `raw` caller options and `web_search_mode` against this model's capabilities.
    #[must_use]
    pub fn resolve(
        &self,
        web_search_mode: WebSearchMode,
        raw: Option<&OpenaiChatOptions>,
    ) -> ResolvedOpenaiChat {
        let defaults;
        let raw = match raw {
            Some(opts) => opts,
            None => {
                defaults = self.default_options();
                &defaults
            }
        };
        let reasoning_effort = filter_allowed(
            raw.reasoning_effort,
            self.reasoning_effort.as_ref().map(|f| f.values.as_slice()),
        );
        let thinking = filter_allowed(
            raw.thinking,
            self.thinking.as_ref().map(|f| f.types.as_slice()),
        );
        let enable_thinking = self.enable_thinking.and(raw.enable_thinking);
        let (web_search_options, deepseek_web_search, glm_web_search) =
            self.resolve_web_search(web_search_mode, raw);
        let options = OpenaiChatOptions {
            reasoning_effort,
            thinking,
            enable_thinking,
            service_tier: filter_allowed(
                raw.service_tier,
                self.service_tier.as_ref().map(|f| f.values.as_slice()),
            ),
            web_search_options,
            deepseek_web_search,
            glm_web_search,
            max_completion_tokens: clamp_limit(
                raw.max_completion_tokens,
                self.max_completion_tokens,
            ),
            max_tokens: clamp_limit(raw.max_tokens, self.max_tokens),
            verbosity: filter_allowed(
                raw.verbosity,
                self.verbosity.as_ref().map(|f| f.values.as_slice()),
            ),
            prompt_cache_options: self.prompt_cache_options.as_ref().and_then(|spec| {
                raw.prompt_cache_options
                    .map(|opts| OpenaiPromptCacheOptions {
                        mode: opts.mode,
                        ttl: opts
                            .ttl
                            .filter(|t| spec.ttls.is_empty() || spec.ttls.contains(t)),
                    })
            }),
            prompt_cache_retention: filter_allowed(
                raw.prompt_cache_retention,
                self.prompt_cache_retention
                    .as_ref()
                    .map(|f| f.values.as_slice()),
            ),
            temperature: clamp_float(raw.temperature, self.temperature),
            top_p: clamp_float(raw.top_p, self.top_p),
            top_k: self
                .top_k
                .and_then(|spec| raw.top_k.map(|v| v.clamp(spec.min, spec.max))),
            frequency_penalty: clamp_float(raw.frequency_penalty, self.frequency_penalty),
            presence_penalty: clamp_float(raw.presence_penalty, self.presence_penalty),
            parallel_tool_calls: self.parallel_tool_calls.and(raw.parallel_tool_calls),
            stop: self.resolve_stop(&raw.stop),
            stream: self.stream.and(raw.stream),
            store: self.store.and(raw.store),
            tool_choice: filter_allowed(
                raw.tool_choice,
                self.tool_choice.as_ref().map(|f| f.values.as_slice()),
            ),
        };
        let has_thinking = self.reasoning_effort.is_some()
            || self.thinking.is_some()
            || self.enable_thinking.is_some();
        let thinking_disabled = reasoning_effort == Some(OpenaiReasoningEffort::None)
            || thinking == Some(OpenaiThinkingType::Disabled)
            || enable_thinking == Some(false);
        let builtin_web_search = options.web_search_options.is_some()
            || options.deepseek_web_search
            || options.glm_web_search;
        let builtin_web_fetch = options.deepseek_web_search;
        ResolvedOpenaiChat {
            tool_calling: self.tools,
            thinking_enabled: has_thinking && !thinking_disabled,
            builtin_web_search,
            builtin_web_fetch,
            request: OpenaiChatRequest {
                developer_role: self.developer_role,
                stream_include_usage: self.stream_include_usage,
                prompt_cache_key: self.prompt_cache_key,
                options,
            },
        }
    }

    fn default_options(&self) -> OpenaiChatOptions {
        OpenaiChatOptions {
            reasoning_effort: self.reasoning_effort.as_ref().and_then(|f| f.default_value),
            thinking: self.thinking.as_ref().and_then(|f| f.default_type),
            enable_thinking: self.enable_thinking.and_then(|f| f.default_value),
            service_tier: self.service_tier.as_ref().and_then(|f| f.default_value),
            web_search_options: None,
            deepseek_web_search: false,
            glm_web_search: false,
            max_completion_tokens: self.max_completion_tokens.and_then(|f| f.default_value),
            max_tokens: self.max_tokens.and_then(|f| f.default_value),
            verbosity: self.verbosity.as_ref().and_then(|f| f.default_value),
            prompt_cache_options: self
                .prompt_cache_options
                .as_ref()
                .and_then(|f| f.default_value),
            prompt_cache_retention: self
                .prompt_cache_retention
                .as_ref()
                .and_then(|f| f.default_value),
            temperature: self.temperature.and_then(|f| f.default_value),
            top_p: self.top_p.and_then(|f| f.default_value),
            top_k: self.top_k.and_then(|f| f.default_value),
            frequency_penalty: self.frequency_penalty.and_then(|f| f.default_value),
            presence_penalty: self.presence_penalty.and_then(|f| f.default_value),
            parallel_tool_calls: self.parallel_tool_calls.and_then(|f| f.default_value),
            stop: Vec::new(),
            stream: self.stream.and_then(|f| f.default_value),
            store: self.store.and_then(|f| f.default_value),
            tool_choice: self.tool_choice.as_ref().and_then(|f| f.default_value),
        }
    }

    fn resolve_web_search(
        &self,
        mode: WebSearchMode,
        raw: &OpenaiChatOptions,
    ) -> (Option<OpenaiWebSearchOptions>, bool, bool) {
        if matches!(mode, WebSearchMode::Off | WebSearchMode::Tool) {
            return (None, false, false);
        }
        let mut opts = self.web_search_options.as_ref().and_then(|spec| {
            raw.web_search_options.map(|req| OpenaiWebSearchOptions {
                search_context_size: req
                    .search_context_size
                    .filter(|s| spec.context_sizes.is_empty() || spec.context_sizes.contains(s)),
            })
        });
        let mut deepseek = self.deepseek_web_search && raw.deepseek_web_search;
        let mut glm = self.glm_web_search && raw.glm_web_search;
        if mode == WebSearchMode::Builtin && opts.is_none() && !deepseek && !glm {
            if let Some(spec) = &self.web_search_options {
                opts = Some(OpenaiWebSearchOptions {
                    search_context_size: spec.default_context_size,
                });
            } else if self.deepseek_web_search {
                deepseek = true;
            } else if self.glm_web_search {
                glm = true;
            }
        }
        (opts, deepseek, glm)
    }

    fn resolve_stop(&self, raw: &[String]) -> Vec<String> {
        let Some(spec) = self.stop else {
            return Vec::new();
        };
        let limit = if spec.max_sequences == 0 {
            DEFAULT_MAX_STOP_SEQUENCES as usize
        } else {
            spec.max_sequences as usize
        };
        raw.iter()
            .filter(|s| !s.is_empty())
            .take(limit)
            .cloned()
            .collect()
    }
}

pub(crate) fn filter_allowed<T: Copy + PartialEq>(
    value: Option<T>,
    allowed: Option<&[T]>,
) -> Option<T> {
    let allowed = allowed?;
    value.filter(|v| allowed.is_empty() || allowed.contains(v))
}

pub(crate) fn clamp_limit(
    value: Option<u32>,
    spec: Option<OpenaiTokenLimitFeature>,
) -> Option<u32> {
    let spec = spec?;
    let v = value.filter(|&v| v >= 1)?;
    Some(if spec.max > 0 { v.min(spec.max) } else { v })
}

pub(crate) fn clamp_float(
    value: Option<f64>,
    spec: Option<OpenaiFloatRangeFeature>,
) -> Option<f64> {
    let spec = spec?;
    let v = value.filter(|v| v.is_finite())?;
    Some(v.clamp(spec.min, spec.max))
}
