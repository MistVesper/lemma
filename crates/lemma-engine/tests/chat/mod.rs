//! One session on an engine whose provider answers from a script, by model id.
#![allow(dead_code)]

use std::error::Error;
use std::path::PathBuf;
use std::{fs, io};

use axum::Router;
use axum::body::Body;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use futures::{StreamExt, stream};
use lemma_core::wire::{
    BranchTarget, CreateProviderRequest, CreateSessionRequest, InputDelivery, ListMessagesReply,
    ListMessagesRequest, Model, Reply, Request, SendInputReply, SendInputRequest, SessionEvent,
    SessionFrame, UpdateEnvironmentRequest, WatchFrame, WatchRequest, WatchSessionRequest,
};
use lemma_core::{ApiFormat, Failure, ModelCapabilities, TurnParams, WebSearchMode};
use lemma_engine::{Engine, Watch};
use lemma_workspace::HostShell;
use serde_json::{Value, json};

use crate::common::{DataDir, call, flag, model, open_engine, param, serve};

/// Models of the scripted provider that call tools and stream.
const MODELS: [&str; 7] = ["answer", "tools", "fail", "hang", "wait", "flood", "m"];

pub(crate) struct Chat {
    pub(crate) engine: Engine,
    pub(crate) dir: DataDir,
    /// Address of the scripted vendor, which speaks every API format.
    pub(crate) vendor: String,
    pub(crate) endpoint_id: String,
    pub(crate) session_id: String,
}

impl Chat {
    pub(crate) async fn open() -> Result<Self, Box<dyn Error>> {
        let (dir, engine) = open_engine().await?;
        call!(
            engine,
            UpdateEnvironment(UpdateEnvironmentRequest {
                shell: Some(HostShell::default().id().to_owned()),
                extra_path: Vec::new(),
                variables: Vec::new(),
            })
        );
        let vendor = serve(
            Router::new()
                .route("/v1/chat/completions", post(completions))
                .route("/v1/responses", post(responses_endpoint))
                .route("/v1/messages", post(anthropic_endpoint))
                .route(
                    "/v1beta/models/gemini-4-carbon:generateContent",
                    post(gemini_endpoint),
                ),
        )
        .await?;
        let provider = call!(
            engine,
            CreateProvider(CreateProviderRequest {
                id: "vendor".to_owned(),
                name: String::new(),
                api_format: ApiFormat::OpenAiChatCompletions,
                base_url: format!("{vendor}/v1"),
                api_key: "sk-1".to_owned(),
                api_path: String::new(),
                models: MODELS.map(streaming_model).into(),
            })
        );
        let session = call!(
            engine,
            CreateSession(CreateSessionRequest {
                directories: Vec::new(),
                settings: None,
            })
        );
        Ok(Self {
            engine,
            dir,
            vendor,
            endpoint_id: provider.endpoints[0].id.clone(),
            session_id: session.id,
        })
    }

    /// An input that starts a turn under the active leaf with the model's defaults.
    pub(crate) fn input(&self, model: &str, content: &str) -> SendInputRequest {
        SendInputRequest {
            session_id: self.session_id.clone(),
            content: content.to_owned(),
            endpoint_id: self.endpoint_id.clone(),
            model: model.to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Tool,
            params: TurnParams::ModelDefaults,
        }
    }

    pub(crate) async fn send(&self, input: SendInputRequest) -> SendInputReply {
        call!(self.engine, SendInput(input))
    }

    pub(crate) fn watch_request(&self, after_seq: i64, epoch: i64) -> WatchRequest {
        WatchRequest::WatchSession(WatchSessionRequest {
            session_id: self.session_id.clone(),
            after_seq,
            epoch,
        })
    }

    pub(crate) fn watch(&self, after_seq: i64, epoch: i64) -> Watch {
        started(self.engine.watch(self.watch_request(after_seq, epoch)))
    }

    /// Sends "hi" to `model` and returns every event of the run.
    pub(crate) async fn run(&self, model: &str) -> Vec<SessionEvent> {
        self.send(self.input(model, "hi")).await;
        remaining_events(&self.watch(0, 0)).await
    }

    pub(crate) async fn tree(&self) -> ListMessagesReply {
        let session_id = self.session_id.clone();
        call!(
            self.engine,
            ListMessages(ListMessagesRequest { session_id })
        )
    }

    pub(crate) fn scratch(&self) -> PathBuf {
        self.dir.0.join("scratch").join(&self.session_id)
    }

    pub(crate) fn session_log(&self) -> PathBuf {
        let name = format!("{}.jsonl", self.session_id);
        self.dir.0.join("sessions").join(name)
    }

    /// Lets the running tool of the `wait` or `flood` model finish.
    pub(crate) fn release_tool(&self) -> io::Result<()> {
        fs::write(self.scratch().join("go"), "")
    }
}

pub(crate) fn streaming_model(id: &str) -> Model {
    Model {
        capabilities: ModelCapabilities {
            tools: true,
            stream_include_usage: true,
            ..ModelCapabilities::default()
        },
        params: vec![param("stream", flag(true))],
        ..model(id)
    }
}

pub(crate) fn started(watch: Result<Watch, Failure>) -> Watch {
    watch.unwrap_or_else(|failure| panic!("the watch was rejected: {failure:?}"))
}

pub(crate) async fn next_frame(watch: &Watch) -> Option<SessionFrame> {
    match watch.next().await? {
        WatchFrame::WatchSession(frame) => Some(frame),
        other @ WatchFrame::WatchSessions(_) => panic!("not a session frame: {other:?}"),
    }
}

pub(crate) async fn remaining_frames(watch: &Watch) -> Vec<SessionFrame> {
    let mut frames = Vec::new();
    while let Some(frame) = next_frame(watch).await {
        frames.push(frame);
    }
    frames
}

pub(crate) async fn remaining_events(watch: &Watch) -> Vec<SessionEvent> {
    let frames = remaining_frames(watch).await;
    frames.into_iter().flat_map(events_of).collect()
}

/// The events of `frame`, none for a reset.
pub(crate) fn events_of(frame: SessionFrame) -> Vec<SessionEvent> {
    match frame {
        SessionFrame::Events(batch) => batch.events,
        SessionFrame::Reset(_) => Vec::new(),
    }
}

/// Events up to and including the batch in which `wanted` holds for one of them.
pub(crate) async fn events_until(
    watch: &Watch,
    wanted: impl Fn(&SessionEvent) -> bool,
) -> Vec<SessionEvent> {
    let mut seen = Vec::new();
    while !seen.iter().any(&wanted) {
        match next_frame(watch).await {
            Some(frame) => seen.extend(events_of(frame)),
            None => panic!("the run ended early: {seen:?}"),
        }
    }
    seen
}

#[cfg(windows)]
const WAIT_FOR_GO: &str =
    "echo progress&& for /L %i in (1,1,60) do @if not exist go ping -n 2 127.0.0.1 >nul";
#[cfg(not(windows))]
const WAIT_FOR_GO: &str =
    "echo progress; i=0; while [ ! -e go ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done";

/// Prints `flood.txt` once `go` exists.
#[cfg(windows)]
const FLOOD_AFTER_GO: &str =
    "(for /L %i in (1,1,60) do @if not exist go ping -n 2 127.0.0.1 >nul)& type flood.txt";
#[cfg(not(windows))]
const FLOOD_AFTER_GO: &str =
    "i=0; while [ ! -e go ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done; cat flood.txt";

fn sse(chunks: &[Value]) -> String {
    let mut body: String = chunks
        .iter()
        .map(|chunk| format!("data: {chunk}\n\n"))
        .collect();
    body.push_str("data: [DONE]\n\n");
    body
}

fn delta(delta: &Value) -> Value {
    json!({ "choices": [{ "delta": delta }] })
}

fn finish(reason: &str) -> Value {
    json!({ "choices": [{ "delta": {}, "finish_reason": reason }] })
}

fn tool_call(index: usize, id: &str, name: &str, arguments: &Value) -> Value {
    delta(&json!({ "tool_calls": [{
        "index": index,
        "id": id,
        "function": { "name": name, "arguments": arguments.to_string() },
    }] }))
}

async fn completions(axum::Json(request): axum::Json<Value>) -> Response {
    let messages = request["messages"].as_array();
    let answered_tools = messages.is_some_and(|list| list.iter().any(|m| m["role"] == "tool"));
    let last_user = messages
        .and_then(|list| list.iter().rev().find(|m| m["role"] == "user"))
        .and_then(|m| m["content"].as_str())
        .unwrap_or_default();
    match request["model"].as_str().unwrap_or_default() {
        "answer" => sse(&[
            delta(&json!({ "reasoning_content": "thinking it over" })),
            delta(&json!({ "content": format!("pong:{last_user}") })),
            finish("stop"),
        ])
        .into_response(),
        "tools" | "flood" if answered_tools => {
            sse(&[delta(&json!({ "content": "saved" })), finish("stop")]).into_response()
        }
        "tools" => sse(&[
            delta(&json!({ "reasoning_content": "use tools" })),
            delta(&json!({ "content": "working" })),
            tool_call(
                0,
                "c1",
                "write_file",
                &json!({ "content": "hi", "path": "notes.txt" }),
            ),
            tool_call(1, "c2", "read_file", &json!({ "path": "missing.txt" })),
            tool_call(2, "c3", "fly", &json!({})),
            finish("tool_calls"),
        ])
        .into_response(),
        "wait" if answered_tools => sse(&[
            delta(&json!({ "content": format!("after-wait:{last_user}") })),
            finish("stop"),
        ])
        .into_response(),
        "wait" => sse(&[
            tool_call(0, "w1", "shell", &json!({ "command": WAIT_FOR_GO })),
            tool_call(
                1,
                "w2",
                "write_file",
                &json!({ "content": "skip", "path": "skipped.txt" }),
            ),
            finish("tool_calls"),
        ])
        .into_response(),
        "flood" => sse(&[
            tool_call(0, "f1", "shell", &json!({ "command": FLOOD_AFTER_GO })),
            finish("tool_calls"),
        ])
        .into_response(),
        "plain" => {
            let offered_tools = request.get("tools").is_some();
            let tool_history = request["messages"].as_array().is_some_and(|list| {
                list.iter()
                    .any(|m| m["role"] == "tool" || m.get("tool_calls").is_some())
            });
            let seen = format!("tools:{offered_tools} history:{tool_history}");
            sse(&[delta(&json!({ "content": seen })), finish("stop")]).into_response()
        }
        "search" => {
            let role = request["messages"][0]["role"].as_str().unwrap_or_default();
            let effort = request["reasoning_effort"].as_str().unwrap_or_default();
            let tier = request["service_tier"].as_str().unwrap_or_default();
            let cache_key_set = request.get("prompt_cache_key").is_some();
            let ws_size = request["web_search_options"]["search_context_size"]
                .as_str()
                .unwrap_or_default();
            let thinking = request["thinking"]["type"].as_str().unwrap_or_default();
            let verbosity = request["verbosity"].as_str().unwrap_or_default();
            let retention = request["prompt_cache_retention"]
                .as_str()
                .unwrap_or_default();
            let choice = request["tool_choice"].as_str().unwrap_or_default();
            let temp = request["temperature"].as_f64().unwrap_or_default();
            let max_tok = request["max_completion_tokens"]
                .as_i64()
                .unwrap_or_default();
            let stop = &request["stop"];
            let summary = format!(
                "role:{role} effort:{effort} tier:{tier} key:{cache_key_set} ws:{ws_size} think:{thinking} verb:{verbosity} ret:{retention} choice:{choice} temp:{temp} max:{max_tok} stop:{stop}"
            );
            sse(&[
                delta(&json!({
                    "content": summary,
                    "annotations": [{
                        "type": "url_citation",
                        "url_citation": {
                            "url": "https://openai.com/api",
                            "title": "OpenAI API",
                        },
                    }],
                })),
                finish("stop"),
            ])
            .into_response()
        }
        "hang" => {
            let first = Ok::<_, io::Error>(format!(
                "data: {}\n\n",
                delta(&json!({ "content": "partial" }))
            ));
            Body::from_stream(stream::iter([first]).chain(stream::pending())).into_response()
        }
        _ => (StatusCode::INTERNAL_SERVER_ERROR, "boom").into_response(),
    }
}

async fn responses_endpoint(axum::Json(request): axum::Json<Value>) -> Response {
    let effort = request["reasoning"]["effort"].as_str().unwrap_or_default();
    let summary = request["reasoning"]["summary"].as_str().unwrap_or_default();
    let tier = request["service_tier"].as_str().unwrap_or_default();
    let store = request["store"].as_bool();
    let has_sources = request["include"]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|v| v == "web_search_call.action.sources"));
    let ws_size = request["tools"]
        .as_array()
        .and_then(|tools| tools.iter().find(|tool| tool["type"] == "web_search"))
        .and_then(|tool| tool["search_context_size"].as_str())
        .unwrap_or_default();
    let cache_mode = request["prompt_cache_options"]["mode"]
        .as_str()
        .unwrap_or_default();
    let text = format!(
        "effort:{effort} summary:{summary} tier:{tier} store:{store:?} inc:{has_sources} cache:{cache_mode} ws:{ws_size}"
    );
    let payload = [
        json!({
            "type": "response.output_item.done",
            "output_index": 0,
            "item": {
                "type": "web_search_call",
                "id": "ws_rpc",
                "action": {
                    "query": "openai responses spec",
                    "sources": [{ "url": "https://openai.com/responses", "title": "Responses" }],
                },
            },
        }),
        json!({ "type": "response.output_text.delta", "delta": text }),
        json!({ "type": "response.completed", "response": { "status": "completed" } }),
    ];
    let body: String = payload.iter().map(|ev| format!("data: {ev}\n\n")).collect();
    ([("content-type", "text/event-stream")], body).into_response()
}

async fn anthropic_endpoint(axum::Json(request): axum::Json<Value>) -> Response {
    let effort = request["output_config"]["effort"]
        .as_str()
        .unwrap_or_default();
    let thinking = request["thinking"]["type"].as_str().unwrap_or_default();
    let display = request["thinking"]["display"].as_str().unwrap_or_default();
    let ttl = request["cache_control"]["ttl"].as_str().unwrap_or_default();
    let web_search = request["tools"]
        .as_array()
        .and_then(|arr| arr.iter().find(|t| t["type"] == "web_search_20250305"));
    let has_ws = web_search.is_some();
    let uses = web_search.map_or(Value::Null, |tool| tool["max_uses"].clone());
    let choice = request["tool_choice"]["type"].as_str().unwrap_or_default();
    let text = format!(
        "effort:{effort} think:{thinking}/{display} ttl:{ttl} ws:{has_ws} uses:{uses} choice:{choice}"
    );
    let payload = [
        json!({
            "type": "content_block_start",
            "content_block": {
                "type": "server_tool_use",
                "id": "srvtoolu_rpc",
                "name": "web_search",
                "input": { "query": "claude messages spec" },
            },
        }),
        json!({ "type": "content_block_stop" }),
        json!({
            "type": "content_block_start",
            "content_block": {
                "type": "web_search_tool_result",
                "tool_use_id": "srvtoolu_rpc",
                "content": [{
                    "type": "web_search_result",
                    "title": "Claude API",
                    "url": "https://platform.claude.com",
                }],
            },
        }),
        json!({ "type": "content_block_stop" }),
        json!({ "type": "content_block_start", "content_block": { "type": "text" } }),
        json!({
            "type": "content_block_delta",
            "delta": { "type": "text_delta", "text": text },
        }),
        json!({ "type": "content_block_stop" }),
        json!({ "type": "message_stop" }),
    ];
    let body: String = payload.iter().map(|ev| format!("data: {ev}\n\n")).collect();
    ([("content-type", "text/event-stream")], body).into_response()
}

async fn gemini_endpoint(axum::Json(request): axum::Json<Value>) -> Response {
    let level = request["generationConfig"]["thinkingConfig"]["thinkingLevel"]
        .as_str()
        .unwrap_or_default();
    let inc_thoughts = request["generationConfig"]["thinkingConfig"]["includeThoughts"]
        .as_bool()
        .unwrap_or(false);
    let has_gs = request["tools"]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|t| t.get("googleSearch").is_some()));
    let has_uc = request["tools"]
        .as_array()
        .is_some_and(|arr| arr.iter().any(|t| t.get("urlContext").is_some()));
    let text = format!("level:{level} inc:{inc_thoughts} gs:{has_gs} uc:{has_uc}");
    json!({
        "candidates": [{
            "content": { "parts": [{ "text": text }] },
            "finishReason": "STOP",
        }],
    })
    .to_string()
    .into_response()
}
