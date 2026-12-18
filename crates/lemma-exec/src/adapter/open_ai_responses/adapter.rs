use bytes::Bytes;
use lemma_core::{
    Adapter, BoxEventStream, BuiltinWebSearchWire, Endpoint, ModelError, ModelRequest,
    ResolvedWireParams, ToolSpec,
};
use serde::Serialize;
use serde_json::Value;

use crate::adapter::http_transport::{self, HttpTransport};
use crate::adapter::{connection, sse, upstream_request};

use super::input::{self, InputItem};
use super::parser::Parser;
use super::snapshot;

/// Calls `POST <base_url>/responses`, or the endpoint's `api_path`, with a bearer token.
#[derive(Debug)]
pub(crate) struct OpenAiResponses<T> {
    transport: T,
    endpoint: Endpoint,
}

impl<T: HttpTransport> OpenAiResponses<T> {
    pub(crate) fn new(transport: T, endpoint: Endpoint) -> Self {
        Self {
            transport,
            endpoint,
        }
    }
}

impl<T: HttpTransport> Adapter for OpenAiResponses<T> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let endpoint = &self.endpoint;
        let path = if endpoint.api_path.is_empty() {
            "/responses"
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
                    snapshot::parse_json(bytes).await
                }
            },
        )
        .await
    }
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum ResponsesTool<'req> {
    #[serde(rename = "function")]
    Function {
        name: &'req str,
        description: &'req str,
        parameters: &'req Value,
    },
    #[serde(rename = "web_search")]
    WebSearch {
        #[serde(skip_serializing_if = "Option::is_none")]
        search_context_size: Option<&'req str>,
    },
}

#[derive(Serialize)]
struct ReasoningOptions<'req> {
    #[serde(skip_serializing_if = "Option::is_none")]
    effort: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    context: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<&'req str>,
}

impl ReasoningOptions<'_> {
    fn is_empty(&self) -> bool {
        self.effort.is_none()
            && self.summary.is_none()
            && self.context.is_none()
            && self.mode.is_none()
    }
}

#[derive(Serialize)]
struct TextOptions<'req> {
    verbosity: &'req str,
}

#[derive(Serialize)]
struct PromptCacheOptions<'req> {
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ttl: Option<&'req str>,
}

#[derive(Serialize)]
struct ResponsesBody<'req> {
    model: &'req str,
    input: Vec<InputItem<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    instructions: Option<&'req str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    include: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prompt_cache_key: Option<&'req str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<ResponsesTool<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    store: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning: Option<ReasoningOptions<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    service_tier: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_output_tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tool_calls: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<TextOptions<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prompt_cache_options: Option<PromptCacheOptions<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prompt_cache_retention: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    parallel_tool_calls: Option<bool>,
}

fn build_body(req: &ModelRequest) -> Result<Bytes, ModelError> {
    let opts = &req.wire;
    let mut include = Vec::new();
    if req.capabilities.encrypted_reasoning {
        include.push("reasoning.encrypted_content");
    }
    if matches!(
        opts.builtin_web_search,
        Some(BuiltinWebSearchWire::Openai { .. })
    ) {
        include.push("web_search_call.action.sources");
    }
    let tools = encode_tools(&req.tools, opts);
    let tool_choice = (!tools.is_empty())
        .then_some(opts.tool_choice.as_deref())
        .flatten();
    let prompt_cache_key = req
        .capabilities
        .prompt_cache_key
        .then(|| req.session_id.as_deref().filter(|s| !s.is_empty()))
        .flatten();
    let reasoning = ReasoningOptions {
        effort: opts.reasoning_effort.as_deref(),
        summary: opts.reasoning_summary.as_deref(),
        context: opts.reasoning_context.as_deref(),
        mode: opts.reasoning_mode.as_deref(),
    };
    let body = ResponsesBody {
        model: &req.model,
        input: input::encode(&req.messages),
        instructions: req.system_prompt.as_deref(),
        include,
        prompt_cache_key,
        tools,
        tool_choice,
        stream: opts.stream,
        store: opts.store,
        reasoning: (!reasoning.is_empty()).then_some(reasoning),
        service_tier: opts.service_tier.as_deref(),
        max_output_tokens: opts.max_output_tokens,
        max_tool_calls: opts.max_tool_calls,
        text: opts
            .text_verbosity
            .as_deref()
            .map(|verbosity| TextOptions { verbosity }),
        prompt_cache_options: opts.prompt_cache.as_ref().map(|c| PromptCacheOptions {
            mode: c.mode.as_deref(),
            ttl: c.ttl.as_deref(),
        }),
        prompt_cache_retention: opts.prompt_cache_retention.as_deref(),
        temperature: opts.temperature,
        top_p: opts.top_p,
        parallel_tool_calls: opts.parallel_tool_calls,
    };
    http_transport::serialize_body(&body)
}

fn encode_tools<'req>(
    specs: &'req [ToolSpec],
    opts: &'req ResolvedWireParams,
) -> Vec<ResponsesTool<'req>> {
    let mut tools: Vec<ResponsesTool<'req>> = specs
        .iter()
        .map(|t| ResponsesTool::Function {
            name: &t.name,
            description: &t.description,
            parameters: &t.parameters,
        })
        .collect();
    if let Some(BuiltinWebSearchWire::Openai { context_size }) = &opts.builtin_web_search {
        tools.push(ResponsesTool::WebSearch {
            search_context_size: context_size.as_deref(),
        });
    }
    tools
}
