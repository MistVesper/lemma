use lemma_model::{
    OpenaiChatOptions, OpenaiPromptCacheOptions, OpenaiResponsesOptions, OpenaiWebSearchOptions,
    RequestOptions,
};
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::request_options::FormatView;

use crate::anthropic_mapping::anthropic_options_from_proto;
use crate::gemini_mapping::gemini_options_from_proto;
use crate::openai_chat_enums::{
    cache_mode_from_proto, cache_mode_to_proto, cache_ttl_from_proto, cache_ttl_to_proto,
    context_size_from_proto, effort_from_proto, retention_from_proto, thinking_from_proto,
    tier_from_proto, tool_choice_from_proto, verbosity_from_proto,
};
use crate::openai_responses_enums::{
    reasoning_context_from_proto, reasoning_mode_from_proto, responses_cache_options_from_proto,
    responses_tier_from_proto, summary_from_proto,
};

pub(crate) fn request_options_from_proto(
    options: Option<&v1::RequestOptionsView<'_>>,
) -> RequestOptions {
    let Some(opts) = options else {
        return RequestOptions::None;
    };
    match &opts.format {
        Some(FormatView::OpenaiChat(chat)) => {
            RequestOptions::OpenaiChat(Box::new(chat_options_from_proto(chat)))
        }
        Some(FormatView::OpenaiResponses(resp)) => {
            RequestOptions::OpenaiResponses(Box::new(responses_options_from_proto(resp)))
        }
        Some(FormatView::Anthropic(anth)) => {
            RequestOptions::Anthropic(Box::new(anthropic_options_from_proto(anth)))
        }
        Some(FormatView::Gemini(gem)) => {
            RequestOptions::Gemini(Box::new(gemini_options_from_proto(gem)))
        }
        None => RequestOptions::None,
    }
}

pub(crate) fn cache_options_from_proto(
    p: &v1::OpenaiPromptCacheOptionsView<'_>,
) -> OpenaiPromptCacheOptions {
    OpenaiPromptCacheOptions {
        mode: p
            .mode
            .and_then(|v| v.as_known())
            .and_then(cache_mode_from_proto),
        ttl: p
            .ttl
            .and_then(|v| v.as_known())
            .and_then(cache_ttl_from_proto),
    }
}

pub(crate) fn cache_options_to_proto(p: OpenaiPromptCacheOptions) -> v1::OpenaiPromptCacheOptions {
    v1::OpenaiPromptCacheOptions {
        mode: p.mode.map(|v| cache_mode_to_proto(v).into()),
        ttl: p.ttl.map(|v| cache_ttl_to_proto(v).into()),
        ..Default::default()
    }
}

fn web_search_options_from_proto(w: &v1::OpenaiWebSearchOptionsView<'_>) -> OpenaiWebSearchOptions {
    OpenaiWebSearchOptions {
        search_context_size: w
            .search_context_size
            .and_then(|v| v.as_known())
            .and_then(context_size_from_proto),
    }
}

fn chat_options_from_proto(o: &v1::OpenaiChatOptionsView<'_>) -> OpenaiChatOptions {
    OpenaiChatOptions {
        reasoning_effort: o
            .reasoning_effort
            .and_then(|v| v.as_known())
            .and_then(effort_from_proto),
        thinking: o
            .thinking
            .and_then(|v| v.as_known())
            .and_then(thinking_from_proto),
        enable_thinking: o.enable_thinking,
        service_tier: o
            .service_tier
            .and_then(|v| v.as_known())
            .and_then(tier_from_proto),
        web_search_options: o
            .web_search_options
            .as_option()
            .map(web_search_options_from_proto),
        deepseek_web_search: o.deepseek_web_search,
        glm_web_search: o.glm_web_search,
        max_completion_tokens: o.max_completion_tokens,
        max_tokens: o.max_tokens,
        verbosity: o
            .verbosity
            .and_then(|v| v.as_known())
            .and_then(verbosity_from_proto),
        prompt_cache_options: o
            .prompt_cache_options
            .as_option()
            .map(cache_options_from_proto),
        prompt_cache_retention: o
            .prompt_cache_retention
            .and_then(|v| v.as_known())
            .and_then(retention_from_proto),
        temperature: o.temperature,
        top_p: o.top_p,
        top_k: o.top_k,
        frequency_penalty: o.frequency_penalty,
        presence_penalty: o.presence_penalty,
        parallel_tool_calls: o.parallel_tool_calls,
        stop: o.stop.iter().map(|s| (*s).to_owned()).collect(),
        stream: o.stream,
        store: o.store,
        tool_choice: o
            .tool_choice
            .and_then(|v| v.as_known())
            .and_then(tool_choice_from_proto),
    }
}

fn responses_options_from_proto(o: &v1::OpenaiResponsesOptionsView<'_>) -> OpenaiResponsesOptions {
    OpenaiResponsesOptions {
        stream: o.stream,
        store: o.store,
        reasoning_effort: o
            .reasoning_effort
            .and_then(|v| v.as_known())
            .and_then(effort_from_proto),
        reasoning_summary: o
            .reasoning_summary
            .and_then(|v| v.as_known())
            .and_then(summary_from_proto),
        reasoning_context: o
            .reasoning_context
            .and_then(|v| v.as_known())
            .and_then(reasoning_context_from_proto),
        reasoning_mode: o
            .reasoning_mode
            .and_then(|v| v.as_known())
            .and_then(reasoning_mode_from_proto),
        service_tier: o
            .service_tier
            .and_then(|v| v.as_known())
            .and_then(responses_tier_from_proto),
        web_search: o.web_search.as_option().map(web_search_options_from_proto),
        tool_choice: o
            .tool_choice
            .and_then(|v| v.as_known())
            .and_then(tool_choice_from_proto),
        max_output_tokens: o.max_output_tokens,
        max_tool_calls: o.max_tool_calls,
        text_verbosity: o
            .text_verbosity
            .and_then(|v| v.as_known())
            .and_then(verbosity_from_proto),
        prompt_cache_options: o
            .prompt_cache_options
            .as_option()
            .map(responses_cache_options_from_proto),
        prompt_cache_retention: o
            .prompt_cache_retention
            .and_then(|v| v.as_known())
            .and_then(retention_from_proto),
        temperature: o.temperature,
        top_p: o.top_p,
        parallel_tool_calls: o.parallel_tool_calls,
    }
}
