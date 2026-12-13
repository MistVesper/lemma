use serde_json::{Map, Value, json};

use lemma_core::{
    Adapter, BoxEventStream, BuiltinWebSearchWire, Endpoint, ModelError, ModelRequest,
    ResolvedWireParams, StopReason, ToolSpec,
};

use crate::adapter::http_transport::HttpTransport;
use crate::adapter::{connection, request, sse};

use super::parser::{Block, Parser};
use super::web_search::ServerSearches;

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
        let body = build_body(req);
        let mut headers = connection::credential_headers(endpoint);
        if fast_mode {
            headers.push((
                "anthropic-beta".to_string(),
                FAST_MODE_BETA_HEADER.to_string(),
            ));
        }
        let bytes = self.transport.post_stream(url, headers, body).await?;
        if streaming {
            Ok(sse::events_from_sse(
                bytes,
                Parser {
                    input: None,
                    output: None,
                    stop: StopReason::Stop,
                    block: Block::None,
                    searches: ServerSearches::default(),
                },
            ))
        } else {
            super::json_response::parse(bytes).await
        }
    }
}

fn build_body(req: ModelRequest) -> Value {
    let mut body = json!({
        "model": req.model,
        "messages": request::anthropic_messages(&req.messages),
    });
    if let Some(prompt) = req.system_prompt {
        body["system"] = prompt.into();
    }
    let opts = &req.wire;
    let tools = encode_tools(&req.tools, opts);
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
        if let Some(choice) = encode_tool_choice(opts) {
            body["tool_choice"] = choice;
        }
    }
    apply_options(&mut body, opts);
    body
}

fn encode_tools(specs: &[ToolSpec], opts: &ResolvedWireParams) -> Vec<Value> {
    let mut tools: Vec<Value> = specs
        .iter()
        .map(|t| {
            json!({
                "name": t.name,
                "description": t.description,
                "input_schema": t.parameters,
            })
        })
        .collect();
    match &opts.builtin_web_search {
        Some(BuiltinWebSearchWire::Anthropic { max_uses }) => {
            let mut obj = Map::new();
            obj.insert("type".to_owned(), json!("web_search_20250305"));
            obj.insert("name".to_owned(), json!("web_search"));
            if let Some(cap) = max_uses {
                obj.insert("max_uses".to_owned(), json!(cap));
            }
            tools.push(Value::Object(obj));
        }
        Some(BuiltinWebSearchWire::DeepSeek) => {
            tools.push(json!({
                "type": "deepseek_web_search",
                "name": "deepseek_web_search",
            }));
            tools.push(json!({
                "type": "deepseek_read_url",
                "name": "deepseek_read_url",
            }));
        }
        _ => {}
    }
    tools
}

fn encode_tool_choice(opts: &ResolvedWireParams) -> Option<Value> {
    match (opts.tool_choice.as_deref(), opts.disable_parallel_tool_use) {
        (Some("none"), _) => Some(json!({ "type": "none" })),
        (Some(kind), disable) => {
            let mut obj = Map::new();
            obj.insert("type".to_owned(), json!(kind));
            if let Some(flag) = disable {
                obj.insert("disable_parallel_tool_use".to_owned(), json!(flag));
            }
            Some(Value::Object(obj))
        }
        (None, Some(flag)) => Some(json!({
            "type": "auto",
            "disable_parallel_tool_use": flag,
        })),
        (None, None) => None,
    }
}

fn apply_options(body: &mut Value, opts: &ResolvedWireParams) {
    if let Some(stream) = opts.stream {
        body["stream"] = json!(stream);
    }
    if let Some(max_tokens) = opts.max_tokens {
        body["max_tokens"] = json!(max_tokens);
    }
    if let Some(ref effort) = opts.effort {
        body["output_config"] = json!({ "effort": effort });
    }
    if let Some(thinking) = encode_thinking(opts) {
        body["thinking"] = thinking;
    }
    if let Some(ref cache) = opts.cache_control {
        let mut obj = Map::new();
        obj.insert("type".to_owned(), json!("ephemeral"));
        if let Some(ref ttl) = cache.ttl {
            obj.insert("ttl".to_owned(), json!(ttl));
        }
        body["cache_control"] = Value::Object(obj);
    }
    if let Some(ref tier) = opts.service_tier {
        body["service_tier"] = json!(tier);
    }
    if let Some(ref speed) = opts.speed {
        body["speed"] = json!(speed);
    }
    if !opts.stop_sequences.is_empty() {
        body["stop_sequences"] = json!(opts.stop_sequences);
    }
    if let Some(temp) = opts.temperature {
        body["temperature"] = json!(temp);
    }
    if let Some(top_p) = opts.top_p {
        body["top_p"] = json!(top_p);
    }
    if let Some(top_k) = opts.top_k {
        body["top_k"] = json!(top_k);
    }
}

fn encode_thinking(opts: &ResolvedWireParams) -> Option<Value> {
    match (opts.thinking.as_deref(), opts.thinking_display.as_deref()) {
        (Some(kind), display) => {
            let mut obj = Map::new();
            obj.insert("type".to_owned(), json!(kind));
            if kind == "enabled"
                && let Some(budget) = opts.thinking_budget_tokens
            {
                obj.insert("budget_tokens".to_owned(), json!(budget));
            }
            if matches!(kind, "adaptive" | "enabled")
                && let Some(disp) = display
            {
                obj.insert("display".to_owned(), json!(disp));
            }
            Some(Value::Object(obj))
        }
        (None, Some(disp)) => Some(json!({
            "type": "adaptive",
            "display": disp,
        })),
        (None, None) => None,
    }
}
