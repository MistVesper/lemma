use bytes::Bytes;
use lemma_core::{CapabilityKey, ToolSpec};
use lemma_http::HttpTransport;
use serde::Serialize;
use serde_json::Value;

use crate::endpoint::Endpoint;
use crate::event_stream::BoxEventStream;
use crate::model_error::ModelError;
use crate::model_request::ModelRequest;
use crate::param_resolve::{BuiltinWebSearchWire, ResolvedWireParams};
use crate::{connection, sse, upstream_request};

use super::messages::{self, AnthropicMessage};
use super::parser::Parser;
use super::snapshot;

const FAST_MODE_BETA: &str = "fast-mode-2026-02-01";
const THINKING_BINDING_BETA: &str = "thinking-binding-controls-2026-08-01";

/// Adapter for the Anthropic Messages API (`POST /v1/messages`).
#[derive(Debug)]
pub(crate) struct AnthropicMessages {
    transport: HttpTransport,
    endpoint: Endpoint,
}

impl AnthropicMessages {
    pub(crate) fn new(transport: HttpTransport, endpoint: Endpoint) -> Self {
        Self {
            transport,
            endpoint,
        }
    }

    pub(crate) async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let endpoint = &self.endpoint;
        let path = if endpoint.api_path.is_empty() {
            "/v1/messages"
        } else {
            &endpoint.api_path
        };
        let url = format!("{}{}", connection::base_url(endpoint), path);
        let streaming = req.wire.stream == Some(true);
        let body = build_body(&req)?;
        let mut headers = connection::credential_headers(endpoint);
        let betas = beta_features(&req);
        if !betas.is_empty() {
            headers.push(("anthropic-beta".to_string(), betas.join(",")));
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
struct BlockBinding {
    prefix_mismatch_behavior: &'static str,
}

#[derive(Serialize)]
struct ThinkingSpec<'req> {
    #[serde(rename = "type")]
    kind: &'req str,
    #[serde(skip_serializing_if = "Option::is_none")]
    budget_tokens: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    block_binding: Option<BlockBinding>,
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

fn beta_features(req: &ModelRequest) -> Vec<&'static str> {
    let mut betas = Vec::new();
    if req.wire.speed.as_deref() == Some("fast") {
        betas.push(FAST_MODE_BETA);
    }
    if binds_thinking_blocks(req) {
        betas.push(THINKING_BINDING_BETA);
    }
    betas
}

/// Whether the request turns thinking on for a model that binds thinking blocks to their
/// conversation prefix.
fn binds_thinking_blocks(req: &ModelRequest) -> bool {
    let thinks = match req.wire.thinking.as_deref() {
        Some(kind) => kind != "disabled",
        None => req.wire.thinking_display.is_some(),
    };
    req.capabilities
        .contains(&CapabilityKey::ThinkingBlockBinding)
        && thinks
}

fn build_body(req: &ModelRequest) -> Result<Bytes, ModelError> {
    let opts = &req.wire;
    let tools = encode_tools(&req.tools, opts);
    let tool_choice = (!tools.is_empty())
        .then(|| encode_tool_choice(opts))
        .flatten();
    let body = MessagesBody {
        model: &req.model,
        messages: messages::encode(req),
        system: req.system_prompt.as_deref(),
        tools,
        tool_choice,
        stream: opts.stream,
        max_tokens: opts.max_tokens,
        output_config: opts.effort.as_deref().map(|effort| OutputConfig { effort }),
        thinking: encode_thinking(req),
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
    lemma_http::serialize_body(&body).map_err(ModelError::new)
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

fn encode_thinking(req: &ModelRequest) -> Option<ThinkingSpec<'_>> {
    let opts = &req.wire;
    let display = opts.thinking_display.as_deref();
    let kind = opts
        .thinking
        .as_deref()
        .or_else(|| display.map(|_| "adaptive"))?;
    Some(ThinkingSpec {
        kind,
        budget_tokens: opts.thinking_budget_tokens.filter(|_| kind == "enabled"),
        block_binding: binds_thinking_blocks(req).then_some(BlockBinding {
            prefix_mismatch_behavior: "drop_block",
        }),
        display: display.filter(|_| matches!(kind, "adaptive" | "enabled")),
    })
}
