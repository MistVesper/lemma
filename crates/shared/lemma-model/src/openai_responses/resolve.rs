use crate::openai_chat::{
    OpenaiReasoningEffort, OpenaiWebSearchOptions, clamp_float, clamp_limit, filter_allowed,
};
use crate::request_options::WebSearchMode;

use super::enums::OpenaiResponsesPromptCacheOptions;
use super::features::OpenaiResponsesFeatures;
use super::options::{OpenaiResponsesOptions, OpenaiResponsesRequest};

/// Intersected turn behavior produced from [`OpenaiResponsesFeatures`] and caller options.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedOpenaiResponses {
    /// Whether function tools and tool history are active.
    pub tool_calling: bool,
    /// Whether historical thinking blocks may be replayed in context.
    pub thinking_enabled: bool,
    /// Whether OpenAI built-in `web_search` is active on this turn.
    pub builtin_web_search: bool,
    /// Whether OpenAI built-in `open_page` fetch (bundled inside `web_search`) is active.
    pub builtin_web_fetch: bool,
    /// Adapter wire request parameters.
    pub request: OpenaiResponsesRequest,
}

impl OpenaiResponsesFeatures {
    /// Intersects `raw` caller options and `web_search_mode` against this model's capabilities.
    #[must_use]
    pub fn resolve(
        &self,
        web_search_mode: WebSearchMode,
        raw: Option<&OpenaiResponsesOptions>,
    ) -> ResolvedOpenaiResponses {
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
        let options = OpenaiResponsesOptions {
            stream: self.stream.and(raw.stream),
            store: self.store.and(raw.store),
            reasoning_effort,
            reasoning_summary: filter_allowed(
                raw.reasoning_summary,
                self.reasoning_summary.as_ref().map(|f| f.values.as_slice()),
            ),
            reasoning_context: filter_allowed(
                raw.reasoning_context,
                self.reasoning_context.as_ref().map(|f| f.values.as_slice()),
            ),
            reasoning_mode: filter_allowed(
                raw.reasoning_mode,
                self.reasoning_mode.as_ref().map(|f| f.values.as_slice()),
            ),
            service_tier: filter_allowed(
                raw.service_tier,
                self.service_tier.as_ref().map(|f| f.values.as_slice()),
            ),
            web_search: self.resolve_web_search(web_search_mode, raw),
            tool_choice: filter_allowed(
                raw.tool_choice,
                self.tool_choice.as_ref().map(|f| f.values.as_slice()),
            ),
            max_output_tokens: clamp_limit(raw.max_output_tokens, self.max_output_tokens),
            max_tool_calls: clamp_limit(raw.max_tool_calls, self.max_tool_calls),
            text_verbosity: filter_allowed(
                raw.text_verbosity,
                self.text_verbosity.as_ref().map(|f| f.values.as_slice()),
            ),
            prompt_cache_options: self.prompt_cache_options.as_ref().and_then(|spec| {
                raw.prompt_cache_options
                    .map(|opts| OpenaiResponsesPromptCacheOptions {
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
            parallel_tool_calls: self.parallel_tool_calls.and(raw.parallel_tool_calls),
        };
        let has_thinking = self.encrypted_reasoning
            || self.reasoning_effort.is_some()
            || self.reasoning_summary.is_some()
            || self.reasoning_context.is_some()
            || self.reasoning_mode.is_some();
        let thinking_disabled = reasoning_effort == Some(OpenaiReasoningEffort::None);
        let builtin_web_search = options.web_search.is_some();
        ResolvedOpenaiResponses {
            tool_calling: self.tools,
            thinking_enabled: has_thinking && !thinking_disabled,
            builtin_web_search,
            builtin_web_fetch: builtin_web_search,
            request: OpenaiResponsesRequest {
                encrypted_reasoning: self.encrypted_reasoning,
                prompt_cache_key: self.prompt_cache_key,
                options,
            },
        }
    }

    fn default_options(&self) -> OpenaiResponsesOptions {
        OpenaiResponsesOptions {
            stream: self.stream.and_then(|f| f.default_value),
            store: self.store.and_then(|f| f.default_value),
            reasoning_effort: self.reasoning_effort.as_ref().and_then(|f| f.default_value),
            reasoning_summary: self
                .reasoning_summary
                .as_ref()
                .and_then(|f| f.default_value),
            reasoning_context: self
                .reasoning_context
                .as_ref()
                .and_then(|f| f.default_value),
            reasoning_mode: self.reasoning_mode.as_ref().and_then(|f| f.default_value),
            service_tier: self.service_tier.as_ref().and_then(|f| f.default_value),
            web_search: None,
            tool_choice: self.tool_choice.as_ref().and_then(|f| f.default_value),
            max_output_tokens: self.max_output_tokens.and_then(|f| f.default_value),
            max_tool_calls: self.max_tool_calls.and_then(|f| f.default_value),
            text_verbosity: self.text_verbosity.as_ref().and_then(|f| f.default_value),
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
            parallel_tool_calls: self.parallel_tool_calls.and_then(|f| f.default_value),
        }
    }

    fn resolve_web_search(
        &self,
        mode: WebSearchMode,
        raw: &OpenaiResponsesOptions,
    ) -> Option<OpenaiWebSearchOptions> {
        if matches!(mode, WebSearchMode::Off | WebSearchMode::Tool) {
            return None;
        }
        let spec = self.web_search.as_ref()?;
        let explicit = raw.web_search.map(|req| OpenaiWebSearchOptions {
            search_context_size: req
                .search_context_size
                .filter(|s| spec.context_sizes.is_empty() || spec.context_sizes.contains(s)),
        });
        if explicit.is_some() {
            return explicit;
        }
        (mode == WebSearchMode::Builtin).then_some(OpenaiWebSearchOptions {
            search_context_size: spec.default_context_size,
        })
    }
}
