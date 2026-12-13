use serde_json::{Map, Value, json};

use lemma_core::{
    Adapter, BoxEventStream, BuiltinWebSearchWire, Endpoint, ModelError, ModelRequest,
    ResolvedWireParams, StopReason, ToolSpec,
};

use crate::adapter::http_transport::HttpTransport;
use crate::adapter::{connection, request, sse};

use super::grounding::GroundingCollector;
use super::parser::Parser;

/// Calls `POST <base_url>/v1beta/models/{model}:streamGenerateContent?alt=sse`
/// when `wire.stream == Some(true)` or `:generateContent` otherwise, with an
/// `x-goog-api-key` header.
#[derive(Debug)]
pub(crate) struct GeminiGenerate<T> {
    transport: T,
    endpoint: Endpoint,
}

impl<T: HttpTransport> GeminiGenerate<T> {
    pub(crate) fn new(transport: T, endpoint: Endpoint) -> Self {
        Self {
            transport,
            endpoint,
        }
    }
}

impl<T: HttpTransport> Adapter for GeminiGenerate<T> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let endpoint = &self.endpoint;
        let streaming = req.wire.stream == Some(true);
        let path = resolve_path(&endpoint.api_path, &req.model, streaming);
        let url = format!("{}{}", connection::base_url(endpoint), path);
        let body = build_body(req);
        let headers = connection::credential_headers(endpoint);
        let bytes = self.transport.post_stream(url, headers, body).await?;
        if streaming {
            Ok(sse::events_from_sse(
                bytes,
                Parser {
                    usage: None,
                    stop: StopReason::Stop,
                    next_call: 0,
                    called_tool: false,
                    grounding: GroundingCollector::default(),
                },
            ))
        } else {
            super::json_response::parse(bytes).await
        }
    }
}

fn resolve_path(api_path: &str, model: &str, streaming: bool) -> String {
    if api_path.is_empty() {
        return if streaming {
            format!("/v1beta/models/{model}:streamGenerateContent?alt=sse")
        } else {
            format!("/v1beta/models/{model}:generateContent")
        };
    }
    let replaced = api_path.replace("{model}", model);
    if !streaming {
        return replaced
            .replace(":streamGenerateContent?alt=sse", ":generateContent")
            .replace(":streamGenerateContent", ":generateContent");
    }
    replaced
}

fn build_body(req: ModelRequest) -> Value {
    let mut body = json!({
        "contents": request::gemini_contents(&req.messages),
    });
    if let Some(prompt) = req.system_prompt {
        body["systemInstruction"] = json!({ "parts": [{ "text": prompt }] });
    }
    let opts = &req.wire;
    let tools = encode_tools(&req.tools, opts);
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
    }
    let tool_cfg = encode_tool_config(&req.tools, opts);
    if !tool_cfg.is_empty() {
        body["toolConfig"] = Value::Object(tool_cfg);
    }
    if let Some(ref tier) = opts.service_tier {
        body["serviceTier"] = json!(tier);
    }
    if let Some(store) = opts.store {
        body["store"] = json!(store);
    }
    let gen_cfg = encode_generation_config(opts);
    if !gen_cfg.is_empty() {
        body["generationConfig"] = Value::Object(gen_cfg);
    }
    body
}

fn encode_tools(client_tools: &[ToolSpec], opts: &ResolvedWireParams) -> Vec<Value> {
    let mut tools = Vec::new();
    if let Some(BuiltinWebSearchWire::Gemini {
        google_search,
        url_context,
    }) = &opts.builtin_web_search
    {
        if *google_search {
            tools.push(json!({ "googleSearch": {} }));
        }
        if *url_context {
            tools.push(json!({ "urlContext": {} }));
        }
    }
    if !client_tools.is_empty() {
        tools.push(json!({
            "functionDeclarations": client_tools.iter().map(|t| json!({
                "name": t.name,
                "description": t.description,
                "parameters": t.parameters,
            })).collect::<Vec<_>>(),
        }));
    }
    tools
}

fn encode_tool_config(client_tools: &[ToolSpec], opts: &ResolvedWireParams) -> Map<String, Value> {
    let mut cfg = Map::new();
    if client_tools.is_empty() {
        return cfg;
    }
    if matches!(
        opts.builtin_web_search,
        Some(
            BuiltinWebSearchWire::Gemini {
                google_search: true,
                ..
            } | BuiltinWebSearchWire::Gemini {
                url_context: true,
                ..
            }
        )
    ) {
        cfg.insert("includeServerSideToolInvocations".to_owned(), json!(true));
    }
    if let Some(ref mode) = opts.function_calling_mode {
        cfg.insert("functionCallingConfig".to_owned(), json!({ "mode": mode }));
    }
    cfg
}

fn encode_generation_config(opts: &ResolvedWireParams) -> Map<String, Value> {
    let mut cfg = Map::new();
    if let Some(max) = opts.max_output_tokens {
        cfg.insert("maxOutputTokens".to_owned(), json!(max));
    }
    if let Some(temp) = opts.temperature {
        cfg.insert("temperature".to_owned(), json!(temp));
    }
    if let Some(top_p) = opts.top_p {
        cfg.insert("topP".to_owned(), json!(top_p));
    }
    if let Some(top_k) = opts.top_k {
        cfg.insert("topK".to_owned(), json!(top_k));
    }
    if !opts.stop_sequences.is_empty() {
        cfg.insert("stopSequences".to_owned(), json!(opts.stop_sequences));
    }
    if let Some(pp) = opts.presence_penalty {
        cfg.insert("presencePenalty".to_owned(), json!(pp));
    }
    if let Some(fp) = opts.frequency_penalty {
        cfg.insert("frequencyPenalty".to_owned(), json!(fp));
    }
    if let Some(seed) = opts.seed {
        cfg.insert("seed".to_owned(), json!(seed));
    }
    if let Some(ref res) = opts.media_resolution {
        cfg.insert("mediaResolution".to_owned(), json!(res));
    }
    let mut think = Map::new();
    if let Some(ref level) = opts.thinking_level {
        think.insert("thinkingLevel".to_owned(), json!(level));
    }
    if let Some(budget) = opts.thinking_budget {
        think.insert("thinkingBudget".to_owned(), json!(budget));
    }
    if let Some(inc) = opts.include_thoughts {
        think.insert("includeThoughts".to_owned(), json!(inc));
    }
    if !think.is_empty() {
        cfg.insert("thinkingConfig".to_owned(), Value::Object(think));
    }
    cfg
}
