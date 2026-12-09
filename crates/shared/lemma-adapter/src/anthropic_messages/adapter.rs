use serde_json::{Map, Value, json};

use lemma_core::{StopReason, ToolSpec};
use lemma_model::{
    Adapter, AnthropicOptions, AnthropicSpeed, AnthropicThinkingType, BoxEventStream, Endpoint,
    ModelError, ModelRequest,
};

use crate::http_transport::HttpTransport;
use crate::{connection, request, sse};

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
        let streaming = req.anthropic.options.stream == Some(true);
        let fast_mode = req.anthropic.options.speed == Some(AnthropicSpeed::Fast);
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
    let step = req.step;
    let opts = &req.anthropic.options;
    let tools = encode_tools(&req.tools, opts);
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
        if let Some(choice) = encode_tool_choice(opts, step) {
            body["tool_choice"] = choice;
        }
    }
    apply_options(&mut body, opts);
    body
}

fn encode_tools(specs: &[ToolSpec], opts: &AnthropicOptions) -> Vec<Value> {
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
    if let Some(ws) = opts.web_search {
        let mut obj = Map::new();
        obj.insert("type".to_owned(), json!("web_search_20250305"));
        obj.insert("name".to_owned(), json!("web_search"));
        if let Some(max_uses) = ws.max_uses {
            obj.insert("max_uses".to_owned(), json!(max_uses));
        }
        tools.push(Value::Object(obj));
    }
    if opts.deepseek_web_search {
        tools.push(json!({
            "type": "deepseek_web_search",
            "name": "deepseek_web_search",
        }));
        tools.push(json!({
            "type": "deepseek_read_url",
            "name": "deepseek_read_url",
        }));
    }
    tools
}

fn encode_tool_choice(opts: &AnthropicOptions, step: u32) -> Option<Value> {
    let wire_type = opts.tool_choice.and_then(|c| c.wire_type_for_step(step));
    match (wire_type, opts.disable_parallel_tool_use) {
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

fn apply_options(body: &mut Value, opts: &AnthropicOptions) {
    if let Some(stream) = opts.stream {
        body["stream"] = json!(stream);
    }
    if let Some(max_tokens) = opts.max_tokens {
        body["max_tokens"] = json!(max_tokens);
    }
    if let Some(effort) = opts.effort {
        body["output_config"] = json!({ "effort": effort.as_str() });
    }
    if let Some(thinking) = encode_thinking(opts) {
        body["thinking"] = thinking;
    }
    if let Some(cache) = opts.cache_control {
        let mut obj = Map::new();
        obj.insert("type".to_owned(), json!("ephemeral"));
        if let Some(ttl) = cache.ttl {
            obj.insert("ttl".to_owned(), json!(ttl.as_str()));
        }
        body["cache_control"] = Value::Object(obj);
    }
    if let Some(tier) = opts.service_tier {
        body["service_tier"] = json!(tier.as_str());
    }
    if let Some(speed) = opts.speed {
        body["speed"] = json!(speed.as_str());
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

fn encode_thinking(opts: &AnthropicOptions) -> Option<Value> {
    match (opts.thinking, opts.thinking_display) {
        (Some(kind), display) => {
            let mut obj = Map::new();
            obj.insert("type".to_owned(), json!(kind.as_str()));
            if kind == AnthropicThinkingType::Enabled
                && let Some(budget) = opts.thinking_budget_tokens
            {
                obj.insert("budget_tokens".to_owned(), json!(budget));
            }
            if matches!(
                kind,
                AnthropicThinkingType::Adaptive | AnthropicThinkingType::Enabled
            ) && let Some(disp) = display
            {
                obj.insert("display".to_owned(), json!(disp.as_str()));
            }
            Some(Value::Object(obj))
        }
        (None, Some(disp)) => Some(json!({
            "type": "adaptive",
            "display": disp.as_str(),
        })),
        (None, None) => None,
    }
}
