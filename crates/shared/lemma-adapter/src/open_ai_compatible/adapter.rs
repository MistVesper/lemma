use serde_json::{Map, Value, json};

use lemma_core::{StopReason, ToolSpec};
use lemma_model::{Adapter, BoxEventStream, Endpoint, ModelError, ModelRequest, OpenaiChatOptions};

use crate::http_transport::HttpTransport;
use crate::{connection, request, sse};

use super::parser::Parser;

/// Streams via `POST <base_url>/chat/completions`, or the endpoint's
/// `api_path` in place of the path, with a bearer token.
#[derive(Debug)]
pub(crate) struct OpenAiCompatible<T> {
    transport: T,
    endpoint: Endpoint,
}

impl<T: HttpTransport> OpenAiCompatible<T> {
    pub(crate) fn new(transport: T, endpoint: Endpoint) -> Self {
        Self {
            transport,
            endpoint,
        }
    }
}

impl<T: HttpTransport> Adapter for OpenAiCompatible<T> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let endpoint = &self.endpoint;
        let path = if endpoint.api_path.is_empty() {
            "/chat/completions"
        } else {
            &endpoint.api_path
        };
        let url = format!("{}{}", connection::base_url(endpoint), path);
        let streaming = req.openai_chat.options.stream == Some(true);
        let body = build_body(req);
        let headers = connection::credential_headers(endpoint);
        let bytes = self.transport.post_stream(url, headers, body).await?;
        if streaming {
            Ok(sse::events_from_sse(
                bytes,
                Parser {
                    usage: None,
                    stop: StopReason::Stop,
                    tools: Vec::new(),
                    citations: Vec::new(),
                },
            ))
        } else {
            super::json_response::parse(bytes).await
        }
    }
}

fn build_body(req: ModelRequest) -> Value {
    let mut messages = request::openai_messages(&req.messages);
    if let Some(prompt) = req.system_prompt {
        let role = if req.openai_chat.developer_role {
            "developer"
        } else {
            "system"
        };
        messages.insert(0, json!({ "role": role, "content": prompt }));
    }
    let mut body = json!({
        "model": req.model,
        "messages": messages,
    });
    let step = req.step;
    let opts = &req.openai_chat.options;
    if let Some(stream) = opts.stream {
        body["stream"] = json!(stream);
    }
    if req.openai_chat.stream_include_usage && opts.stream == Some(true) {
        body["stream_options"] = json!({ "include_usage": true });
    }
    if let Some(store) = opts.store {
        body["store"] = json!(store);
    }
    if req.openai_chat.prompt_cache_key
        && let Some(session_id) = req.session_id.filter(|s| !s.is_empty())
    {
        body["prompt_cache_key"] = Value::String(session_id);
    }
    let tools = encode_tools(&req.tools, opts);
    let has_tools = !tools.is_empty();
    if has_tools {
        body["tools"] = Value::Array(tools);
        if let Some(choice) = opts.tool_choice.and_then(|c| c.wire_str(step)) {
            body["tool_choice"] = json!(choice);
        }
    }
    apply_options(&mut body, opts);
    body
}

fn encode_tools(specs: &[ToolSpec], opts: &OpenaiChatOptions) -> Vec<Value> {
    let mut tools: Vec<Value> = specs
        .iter()
        .map(|t| {
            json!({
                "type": "function",
                "function": {
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.parameters,
                },
            })
        })
        .collect();
    if opts.deepseek_web_search {
        tools.push(json!({ "type": "deepseek_web_search" }));
        tools.push(json!({ "type": "deepseek_read_url" }));
    }
    if opts.glm_web_search {
        tools.push(json!({
            "type": "web_search",
            "web_search": {
                "enable": true,
                "search_result": true,
            },
        }));
    }
    tools
}

fn apply_options(body: &mut Value, opts: &OpenaiChatOptions) {
    if let Some(effort) = opts.reasoning_effort {
        body["reasoning_effort"] = json!(effort.as_str());
    }
    if let Some(thinking) = opts.thinking {
        body["thinking"] = json!({ "type": thinking.as_str() });
    }
    if let Some(enable) = opts.enable_thinking {
        body["enable_thinking"] = json!(enable);
    }
    if let Some(tier) = opts.service_tier {
        body["service_tier"] = json!(tier.as_str());
    }
    if let Some(ws) = opts.web_search_options {
        let mut obj = Map::new();
        if let Some(size) = ws.search_context_size {
            obj.insert("search_context_size".to_owned(), json!(size.as_str()));
        }
        body["web_search_options"] = Value::Object(obj);
    }
    if let Some(limit) = opts.max_completion_tokens {
        body["max_completion_tokens"] = json!(limit);
    }
    if let Some(limit) = opts.max_tokens {
        body["max_tokens"] = json!(limit);
    }
    if let Some(verbosity) = opts.verbosity {
        body["verbosity"] = json!(verbosity.as_str());
    }
    if let Some(cache) = opts.prompt_cache_options {
        let mut obj = Map::new();
        if let Some(mode) = cache.mode {
            obj.insert("mode".to_owned(), json!(mode.as_str()));
        }
        if let Some(ttl) = cache.ttl {
            obj.insert("ttl".to_owned(), json!(ttl.as_str()));
        }
        body["prompt_cache_options"] = Value::Object(obj);
    }
    if let Some(retention) = opts.prompt_cache_retention {
        body["prompt_cache_retention"] = json!(retention.as_str());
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
    if let Some(freq) = opts.frequency_penalty {
        body["frequency_penalty"] = json!(freq);
    }
    if let Some(pres) = opts.presence_penalty {
        body["presence_penalty"] = json!(pres);
    }
    if let Some(parallel) = opts.parallel_tool_calls {
        body["parallel_tool_calls"] = json!(parallel);
    }
    if !opts.stop.is_empty() {
        body["stop"] = json!(opts.stop);
    }
}
