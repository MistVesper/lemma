use serde_json::{Map, Value, json};

use lemma_core::{
    Adapter, BoxEventStream, BuiltinWebSearchWire, Endpoint, ModelError, ModelRequest,
    ResolvedWireParams, StopReason, ToolSpec,
};

use crate::adapter::http_transport::HttpTransport;
use crate::adapter::{connection, sse};

use super::input;
use super::parser::Parser;
use super::web_search::SearchTracker;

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
        let body = build_body(req);
        let headers = connection::credential_headers(endpoint);
        let bytes = self.transport.post_stream(url, headers, body).await?;
        if streaming {
            Ok(sse::events_from_sse(
                bytes,
                Parser {
                    usage: None,
                    stop: StopReason::Stop,
                    called_tool: false,
                    reasoning_streamed: false,
                    tools: Vec::new(),
                    searches: SearchTracker::default(),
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
        "input": input::encode(&req.messages),
    });
    if let Some(prompt) = req.system_prompt {
        body["instructions"] = prompt.into();
    }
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
    if !include.is_empty() {
        body["include"] = json!(include);
    }
    if req.capabilities.prompt_cache_key
        && let Some(session_id) = req.session_id.filter(|s| !s.is_empty())
    {
        body["prompt_cache_key"] = Value::String(session_id);
    }
    let tools = encode_tools(&req.tools, opts);
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
        if let Some(ref choice) = opts.tool_choice {
            body["tool_choice"] = json!(choice);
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
                "type": "function",
                "name": t.name,
                "description": t.description,
                "parameters": t.parameters,
            })
        })
        .collect();
    if let Some(BuiltinWebSearchWire::Openai { context_size }) = &opts.builtin_web_search {
        let mut obj = Map::new();
        obj.insert("type".to_owned(), json!("web_search"));
        if let Some(size) = context_size {
            obj.insert("search_context_size".to_owned(), json!(size));
        }
        tools.push(Value::Object(obj));
    }
    tools
}

fn apply_options(body: &mut Value, opts: &ResolvedWireParams) {
    if let Some(stream) = opts.stream {
        body["stream"] = json!(stream);
    }
    if let Some(store) = opts.store {
        body["store"] = json!(store);
    }
    let mut reasoning = Map::new();
    if let Some(ref effort) = opts.reasoning_effort {
        reasoning.insert("effort".to_owned(), json!(effort));
    }
    if let Some(ref summary) = opts.reasoning_summary {
        reasoning.insert("summary".to_owned(), json!(summary));
    }
    if let Some(ref context) = opts.reasoning_context {
        reasoning.insert("context".to_owned(), json!(context));
    }
    if let Some(ref mode) = opts.reasoning_mode {
        reasoning.insert("mode".to_owned(), json!(mode));
    }
    if !reasoning.is_empty() {
        body["reasoning"] = Value::Object(reasoning);
    }
    if let Some(ref tier) = opts.service_tier {
        body["service_tier"] = json!(tier);
    }
    if let Some(limit) = opts.max_output_tokens {
        body["max_output_tokens"] = json!(limit);
    }
    if let Some(limit) = opts.max_tool_calls {
        body["max_tool_calls"] = json!(limit);
    }
    if let Some(ref verbosity) = opts.text_verbosity {
        body["text"] = json!({ "verbosity": verbosity });
    }
    if let Some(ref cache) = opts.prompt_cache {
        let mut obj = Map::new();
        if let Some(ref mode) = cache.mode {
            obj.insert("mode".to_owned(), json!(mode));
        }
        if let Some(ref ttl) = cache.ttl {
            obj.insert("ttl".to_owned(), json!(ttl));
        }
        body["prompt_cache_options"] = Value::Object(obj);
    }
    if let Some(ref retention) = opts.prompt_cache_retention {
        body["prompt_cache_retention"] = json!(retention);
    }
    if let Some(temp) = opts.temperature {
        body["temperature"] = json!(temp);
    }
    if let Some(top_p) = opts.top_p {
        body["top_p"] = json!(top_p);
    }
    if let Some(parallel) = opts.parallel_tool_calls {
        body["parallel_tool_calls"] = json!(parallel);
    }
}
