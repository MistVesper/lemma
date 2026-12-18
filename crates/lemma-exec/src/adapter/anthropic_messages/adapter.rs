use bytes::Bytes;
use lemma_core::{
    Adapter, BoxEventStream, BuiltinWebSearchWire, Endpoint, ModelError, ModelRequest,
    ResolvedWireParams, ToolSpec,
};
use serde::Serialize;
use serde_json::Value;

use crate::adapter::http_transport::{self, HttpTransport};
use crate::adapter::request::{self, AnthropicMessage};
use crate::adapter::{connection, sse, upstream_request};

use super::parser::Parser;
use super::snapshot;

const FAST_MODE_BETA_HEADER: &str = "fast-mode-2026-02-01";

/// Adapter for the Anthropic Messages API (`POST /v1/messages`).
#[derive(Debug)]
pub(crate) struct AnthropicMessages<T> {
    transport: T,
    endpoint: Endpoint,
}

impl<T: HttpTransport> AnthropicMessages<T> {
    pub(crate) fn new(transport: T, endpoint: Endpoint) -> Self {
        Self {
            transport,
            endpoint,
        }
    }
}

impl<T: HttpTransport> Adapter for AnthropicMessages<T> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let endpoint = &self.endpoint;
        let path = if endpoint.api_path.is_empty() {
            "/v1/messages"
        } else {
            &endpoint.api_path
        };
        let url = format!("{}{}", connection::base_url(endpoint), path);
        let streaming = req.wire.stream == Some(true);
        let fast_mode = req.wire.speed.as_deref() == Some("fast");
        let body = build_body(&req)?;
        let mut headers = connection::credential_headers(endpoint);
        if fast_mode {
            headers.push((
                "anthropic-beta".to_string(),
                FAST_MODE_BETA_HEADER.to_string(),
            ));
        }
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
#[serde(untagged)]
enum AnthropicTool<'req> {
    Client {
        name: &'req str,
        description: &'req str,
        input_schema: &'req Value,
    },
    Server {
        #[serde(rename = "type")]
        kind: &'static str,
        name: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        max_uses: Option<i64>,
    },
}

#[derive(Serialize)]
struct ToolChoiceSpec<'req> {
    #[serde(rename = "type")]
    kind: &'req str,
    #[serde(skip_serializing_if = "Option::is_none")]
    disable_parallel_tool_use: Option<bool>,
}

#[derive(Serialize)]
struct OutputConfig<'req> {
    effort: &'req str,
}

#[derive(Serialize)]
struct ThinkingSpec<'req> {
    #[serde(rename = "type")]
    kind: &'req str,
    #[serde(skip_serializing_if = "Option::is_none")]
    budget_tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    display: Option<&'req str>,
}

#[derive(Serialize)]
struct CacheControlSpec<'req> {
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    ttl: Option<&'req str>,
}

#[derive(Serialize)]
struct MessagesBody<'req> {
    model: &'req str,
    messages: Vec<AnthropicMessage<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<&'req str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tools: Vec<AnthropicTool<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<ToolChoiceSpec<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output_config: Option<OutputConfig<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<ThinkingSpec<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_control: Option<CacheControlSpec<'req>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    service_tier: Option<&'req str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    speed: Option<&'req str>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    stop_sequences: &'req [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_k: Option<i64>,
}

fn build_body(req: &ModelRequest) -> Result<Bytes, ModelError> {
    let opts = &req.wire;
    let tools = encode_tools(&req.tools, opts);
    let tool_choice = (!tools.is_empty())
        .then(|| encode_tool_choice(opts))
        .flatten();
    let body = MessagesBody {
        model: &req.model,
        messages: request::anthropic_messages(&req.messages),
        system: req.system_prompt.as_deref(),
        tools,
        tool_choice,
        stream: opts.stream,
        max_tokens: opts.max_tokens,
        output_config: opts.effort.as_deref().map(|effort| OutputConfig { effort }),
        thinking: encode_thinking(opts),
        cache_control: opts.cache_control.as_ref().map(|c| CacheControlSpec {
            kind: "ephemeral",
            ttl: c.ttl.as_deref(),
        }),
        service_tier: opts.service_tier.as_deref(),
        speed: opts.speed.as_deref(),
        stop_sequences: &opts.stop_sequences,
        temperature: opts.temperature,
        top_p: opts.top_p,
        top_k: opts.top_k,
    };
    http_transport::serialize_body(&body)
}

fn encode_tools<'req>(
    specs: &'req [ToolSpec],
    opts: &'req ResolvedWireParams,
) -> Vec<AnthropicTool<'req>> {
    let mut tools: Vec<AnthropicTool<'req>> = specs
        .iter()
        .map(|t| AnthropicTool::Client {
            name: &t.name,
            description: &t.description,
            input_schema: &t.parameters,
        })
        .collect();
    match &opts.builtin_web_search {
        Some(BuiltinWebSearchWire::Anthropic { max_uses }) => {
            tools.push(AnthropicTool::Server {
                kind: "web_search_20250305",
                name: "web_search",
                max_uses: *max_uses,
            });
        }
        Some(BuiltinWebSearchWire::DeepSeek) => {
            tools.push(AnthropicTool::Server {
                kind: "deepseek_web_search",
                name: "deepseek_web_search",
                max_uses: None,
            });
            tools.push(AnthropicTool::Server {
                kind: "deepseek_read_url",
                name: "deepseek_read_url",
                max_uses: None,
            });
        }
        _ => {}
    }
    tools
}

fn encode_tool_choice(opts: &ResolvedWireParams) -> Option<ToolChoiceSpec<'_>> {
    match (opts.tool_choice.as_deref(), opts.disable_parallel_tool_use) {
        (Some("none"), _) => Some(ToolChoiceSpec {
            kind: "none",
            disable_parallel_tool_use: None,
        }),
        (Some(kind), disable_parallel_tool_use) => Some(ToolChoiceSpec {
            kind,
            disable_parallel_tool_use,
        }),
        (None, Some(flag)) => Some(ToolChoiceSpec {
            kind: "auto",
            disable_parallel_tool_use: Some(flag),
        }),
        (None, None) => None,
    }
}

fn encode_thinking(opts: &ResolvedWireParams) -> Option<ThinkingSpec<'_>> {
    match (opts.thinking.as_deref(), opts.thinking_display.as_deref()) {
        (Some(kind), display) => Some(ThinkingSpec {
            kind,
            budget_tokens: (kind == "enabled")
                .then_some(opts.thinking_budget_tokens)
                .flatten(),
            display: matches!(kind, "adaptive" | "enabled")
                .then_some(display)
                .flatten(),
        }),
        (None, Some(display)) => Some(ThinkingSpec {
            kind: "adaptive",
            budget_tokens: None,
            display: Some(display),
        }),
        (None, None) => None,
    }
}
