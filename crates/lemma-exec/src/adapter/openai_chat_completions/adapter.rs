use bytes::Bytes;
use lemma_core::{
    Adapter, BoxEventStream, BuiltinWebSearchWire, Endpoint, ModelError, ModelRequest,
    ResolvedWireParams, ToolSpec,
};
use serde::Serialize;
use serde_json::Value;

use crate::adapter::http_transport::{self, HttpTransport};
use crate::adapter::request::{self, OpenAiMessage};
use crate::adapter::{connection, sse, upstream_request};

use super::parser::Parser;

/// Streams via `POST <base_url>/chat/completions`, or the endpoint's
/// `api_path` in place of the path, with a bearer token.
#[derive(Debug)]
pub(crate) struct OpenAiChatCompletions<T> {
    transport: T,
    endpoint: Endpoint,
}

impl<T: HttpTransport> OpenAiChatCompletions<T> {
    pub(crate) fn new(transport: T, endpoint: Endpoint) -> Self {
        Self {
            transport,
            endpoint,
        }
    }
}

impl<T: HttpTransport> Adapter for OpenAiChatCompletions<T> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let endpoint = &self.endpoint;
        let path = if endpoint.api_path.is_empty() {
            "/chat/completions"
        } else {
            &endpoint.api_path
        };
        let url = format!("{}{}", connection::base_url(endpoint), path);
        let streaming = req.wire.stream == Some(true);
        let body = build_body(&req)?;
        let headers = connection::credential_headers(endpoint);
        upstream_request::post_stream(
            &self.transport,
            endpoint,
            url,
            headers,
            body,
            |bytes| async move {
                if streaming {
                    Ok(sse::events_from_sse(bytes, Parser::default()))
                } else {
                    Parser::parse_json(bytes).await
                }
            },
        )
        .await
    }
}

#[derive(Serialize)]
struct StreamOptions {
    include_usage: bool,
}

#[derive(Serialize)]
struct ThinkingSpec<'req> {
    #[serde(rename = "type")]
    kind: &'req str,
}

#[derive(Serialize)]
struct WebSearchOptions<'req> {
    #[serde(skip_serializing_if = "Option::is_none")]
    search_context_size: Option<&'req str>,
}

#[derive(Serialize)]
struct PromptCacheOptions<'req> {
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ttl: Option<&'req str>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum ChatTool<'req> {
    #[serde(rename = "function")]
    Function { function: ChatFunction<'req> },
    #[serde(rename = "deepseek_web_search")]
    DeepSeekSearch,
    #[serde(rename = "deepseek_read_url")]
    DeepSeekReadUrl,
    #[serde(rename = "web_search")]
    GlmWebSearch { web_search: GlmSearchCfg },
}

#[derive(Serialize)]
struct ChatFunction<'req> {
    name: &'req str,
    description: &'req str,
    parameters: &'req Value,
}

#[derive(Serialize)]
struct GlmSearchCfg {
    enable: bool,
    search_result: bool,
}

#[derive(Serialize)]
struct ChatBody<'req> {
    model: &'req str,
    messages: Vec<OpenAiMessage<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream_options: Option<StreamOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    store: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prompt_cache_key: Option<&'req str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<ChatTool<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<ThinkingSpec<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enable_thinking: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    service_tier: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    web_search_options: Option<WebSearchOptions<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_completion_tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verbosity: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prompt_cache_options: Option<PromptCacheOptions<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prompt_cache_retention: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_k: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frequency_penalty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    presence_penalty: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    parallel_tool_calls: Option<bool>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    stop: &'req [String],
}

fn build_body(req: &ModelRequest) -> Result<Bytes, ModelError> {
    let sys_role = if req.capabilities.developer_role {
        "developer"
    } else {
        "system"
    };
    let system_prompt = req.system_prompt.as_deref().map(|p| (sys_role, p));
    let messages = request::openai_messages(&req.messages, system_prompt);
    let opts = &req.wire;
    let tools = encode_tools(&req.tools, opts);
    let tool_choice = (!tools.is_empty())
        .then_some(opts.tool_choice.as_deref())
        .flatten();
    let stream_options = (req.capabilities.stream_include_usage && opts.stream == Some(true))
        .then_some(StreamOptions {
            include_usage: true,
        });
    let prompt_cache_key = req
        .capabilities
        .prompt_cache_key
        .then(|| req.session_id.as_deref().filter(|s| !s.is_empty()))
        .flatten();
    let web_search_options = match &opts.builtin_web_search {
        Some(BuiltinWebSearchWire::Openai { context_size }) => Some(WebSearchOptions {
            search_context_size: context_size.as_deref(),
        }),
        _ => None,
    };
    let body = ChatBody {
        model: &req.model,
        messages,
        stream: opts.stream,
        stream_options,
        store: opts.store,
        prompt_cache_key,
        tools,
        tool_choice,
        reasoning_effort: opts.reasoning_effort.as_deref(),
        thinking: opts.thinking.as_deref().map(|kind| ThinkingSpec { kind }),
        enable_thinking: opts.enable_thinking,
        service_tier: opts.service_tier.as_deref(),
        web_search_options,
        max_completion_tokens: opts.max_completion_tokens,
        max_tokens: opts.max_tokens,
        verbosity: opts.verbosity.as_deref(),
        prompt_cache_options: opts.prompt_cache.as_ref().map(|c| PromptCacheOptions {
            mode: c.mode.as_deref(),
            ttl: c.ttl.as_deref(),
        }),
        prompt_cache_retention: opts.prompt_cache_retention.as_deref(),
        temperature: opts.temperature,
        top_p: opts.top_p,
        top_k: opts.top_k,
        frequency_penalty: opts.frequency_penalty,
        presence_penalty: opts.presence_penalty,
        parallel_tool_calls: opts.parallel_tool_calls,
        stop: &opts.stop,
    };
    http_transport::serialize_body(&body)
}

fn encode_tools<'req>(
    specs: &'req [ToolSpec],
    opts: &'req ResolvedWireParams,
) -> Vec<ChatTool<'req>> {
    let mut tools: Vec<ChatTool<'req>> = specs
        .iter()
        .map(|t| ChatTool::Function {
            function: ChatFunction {
                name: &t.name,
                description: &t.description,
                parameters: &t.parameters,
            },
        })
        .collect();
    match &opts.builtin_web_search {
        Some(BuiltinWebSearchWire::DeepSeek) => {
            tools.push(ChatTool::DeepSeekSearch);
            tools.push(ChatTool::DeepSeekReadUrl);
        }
        Some(BuiltinWebSearchWire::Glm) => {
            tools.push(ChatTool::GlmWebSearch {
                web_search: GlmSearchCfg {
                    enable: true,
                    search_result: true,
                },
            });
        }
        _ => {}
    }
    tools
}
