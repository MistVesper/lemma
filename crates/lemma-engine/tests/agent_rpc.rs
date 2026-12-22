//! `AgentService` over Connect on an engine: `SendInput` (`branch`, `params`),
//! batched `WatchSession` (`events`, `epoch`, `reset`, `lastOutcome`),
//! `WatchSessionStatuses`, `AbortSession`, `MessageSettled`, safe `DeleteSession`,
//! and clean stream termination on `Engine::close`.

mod common;

use std::error::Error;
use std::fs;
use std::io;

use axum::Router;
use axum::body::Body;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use common::{
    DataDir, Expected, Frame, Frames, Reply, TestEngine, assert_expected, assert_failure,
    assert_internal, assert_stream_expected, data_loss_failure, directory_failure, field_failure,
    not_found_failure, precondition_failure, serve,
};
use futures::{StreamExt, stream};
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::field_violation::{Field, Rule};
use lemma_proto::lemma::v1::not_found::Resource;
use lemma_store::session::{MessageStatus, SessionLogWriter};
use serde_json::{Value, json};

const SEND_INPUT: &str = "/lemma.v1.AgentService/SendInput";
const WATCH_SESSION: &str = "/lemma.v1.AgentService/WatchSession";
const WATCH_STATUSES: &str = "/lemma.v1.AgentService/WatchSessionStatuses";
const ABORT_SESSION: &str = "/lemma.v1.AgentService/AbortSession";
const CREATE_PROVIDER: &str = "/lemma.v1.ProviderService/CreateProvider";
const CREATE_SESSION: &str = "/lemma.v1.SessionService/CreateSession";
const LIST_SESSIONS: &str = "/lemma.v1.SessionService/ListSessions";
const SET_LEAF: &str = "/lemma.v1.SessionService/SetSessionLeaf";
const SET_LABEL: &str = "/lemma.v1.SessionService/SetMessageLabel";
const MESSAGES: &str = "/lemma.v1.SessionService/ListMessages";
const DELETE_SESSION: &str = "/lemma.v1.SessionService/DeleteSession";
const UPDATE_PROVIDER: &str = "/lemma.v1.ProviderService/UpdateProvider";

#[cfg(windows)]
const WAIT_FOR_GO: &str =
    "echo progress&& for /L %i in (1,1,60) do @if not exist go ping -n 2 127.0.0.1 >nul";
#[cfg(not(windows))]
const WAIT_FOR_GO: &str =
    "echo progress; i=0; while [ ! -e go ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done";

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
        "tools" if answered_tools => {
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
            tool_call(0, "w1", "bash", &json!({ "command": WAIT_FOR_GO })),
            tool_call(
                1,
                "w2",
                "write_file",
                &json!({ "content": "skip", "path": "skipped.txt" }),
            ),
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

struct Setup {
    engine: TestEngine,
    provider_id: String,
    session_id: String,
}

async fn setup() -> Result<Setup, Box<dyn Error>> {
    let engine = TestEngine::open().await?;
    let base_url = serve(
        Router::new()
            .route("/v1/chat/completions", post(completions))
            .route("/v1/responses", post(responses_endpoint)),
    )
    .await?;
    let models: Vec<Value> = ["answer", "tools", "fail", "hang", "wait", "m"]
        .iter()
        .map(|id| {
            json!({
                "id": id,
                "enabled": true,
                "contextWindow": 128000,
                "capabilities": { "tools": true, "streamIncludeUsage": true },
                "params": [{ "key": "stream", "flag": { "defaultValue": true } }],
            })
        })
        .collect();
    let provider = engine
        .call(
            CREATE_PROVIDER,
            &json!({
                "apiFormat": "API_FORMAT_OPENAI",
                "identifier": "vendor",
                "baseUrl": format!("{base_url}/v1"),
                "apiKey": "sk-1",
                "models": models,
            }),
        )
        .await?;
    let session = engine.call(CREATE_SESSION, &json!({})).await?;
    let id = |reply: &Value, field: &str| {
        reply[field]["id"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("no {field} id in {reply}"))
    };
    Ok(Setup {
        provider_id: id(&provider.body, "provider")?,
        session_id: id(&session.body, "session")?,
        engine,
    })
}

fn flatten_events(frames: &[Value]) -> Vec<Value> {
    frames
        .iter()
        .flat_map(|frame| frame["events"].as_array().cloned().unwrap_or_default())
        .collect()
}

impl Setup {
    async fn send_input(&self, model: &str, content: &str) -> Result<Reply, Box<dyn Error>> {
        self.engine
            .call(
                SEND_INPUT,
                &json!({
                    "sessionId": self.session_id,
                    "providerId": self.provider_id,
                    "model": model,
                    "content": content,
                }),
            )
            .await
    }

    async fn send_branch(
        &self,
        model: &str,
        content: &str,
        from_root: bool,
        parent_message_id: Option<&str>,
    ) -> Result<Reply, Box<dyn Error>> {
        let mut body = json!({
            "sessionId": self.session_id,
            "providerId": self.provider_id,
            "model": model,
            "content": content,
            "delivery": "INPUT_DELIVERY_START",
        });
        if from_root {
            body["fromRoot"] = json!(true);
        } else if let Some(pid) = parent_message_id {
            body["parentMessageId"] = json!(pid);
        }
        self.engine.call(SEND_INPUT, &body).await
    }

    async fn watch(&self, after_seq: u64) -> Result<Frames, Box<dyn Error>> {
        self.engine
            .stream(
                WATCH_SESSION,
                &json!({
                    "sessionId": self.session_id,
                    "afterSeq": after_seq,
                }),
            )
            .await
    }

    async fn send_and_watch(
        &self,
        model: &str,
    ) -> Result<(Reply, Vec<Value>, Value), Box<dyn Error>> {
        let sent = self.send_input(model, "hi").await?;
        assert_eq!(sent.status, 200, "send_input failed: {sent:?}");
        let mut frames = self.watch(0).await?;
        let (raw_frames, end) = self.engine.finish(&mut frames).await?;
        Ok((sent, flatten_events(&raw_frames), end))
    }

    async fn tree(&self) -> Result<Value, Box<dyn Error>> {
        Ok(self
            .engine
            .call(MESSAGES, &json!({ "sessionId": self.session_id }))
            .await?
            .body)
    }

    async fn messages(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let reply = self
            .engine
            .call(MESSAGES, &json!({ "sessionId": self.session_id }))
            .await?;
        Ok(reply.body["messages"]
            .as_array()
            .cloned()
            .unwrap_or_default())
    }

    async fn until_tool_started(&self, frames: &mut Frames) -> Result<Vec<Value>, Box<dyn Error>> {
        let mut seen: Vec<Value> = Vec::new();
        while !seen
            .iter()
            .any(|event| event.get("toolCallStarted").is_some())
        {
            match self.engine.next_frame(frames).await? {
                Some(Frame::Message(frame)) => {
                    if let Some(arr) = frame["events"].as_array() {
                        seen.extend(arr.iter().cloned());
                    }
                }
                other => return Err(format!("turn ended before the tool ran: {other:?}").into()),
            }
        }
        Ok(seen)
    }

    fn release_tool(&self) -> io::Result<()> {
        fs::write(
            self.engine
                .data_dir()
                .join("workspaces")
                .join(&self.session_id)
                .join("go"),
            "",
        )
    }
}

fn label(event: &Value) -> String {
    if let Some(block) = event.get("blockDelta") {
        let idx = block["blockIndex"].as_u64().unwrap_or(0);
        if let Some(text) = block["text"]["content"].as_str() {
            return format!("text:{idx}:{text}");
        }
        if let Some(thinking) = block["thinking"]["content"].as_str() {
            return format!("thinking:{idx}:{thinking}");
        }
    }
    if let Some(call) = event.get("toolCallStarted") {
        let idx = call["blockIndex"].as_u64().unwrap_or(0);
        return format!(
            "toolCallStarted:{idx}:{}:{}",
            call["name"], call["arguments"]
        );
    }
    if let Some(update) = event.get("toolCallUpdated") {
        return format!("toolCallUpdated:{}", update["callId"]);
    }
    if let Some(settled) = event.get("messageSettled") {
        let msg = &settled["message"];
        let role = msg["role"].as_str().unwrap_or("UNKNOWN");
        if role == "MESSAGE_ROLE_TOOL" {
            let tr = &msg["toolResult"];
            let is_err = tr["isError"].as_bool().unwrap_or(false);
            return format!("toolSettled:{}:{is_err}", tr["toolCallId"]);
        }
        return format!("settled:{role}");
    }
    if let Some(queue) = event.get("queueUpdated") {
        let count = queue["items"].as_array().map_or(0, Vec::len);
        return format!("queueUpdated:{count}");
    }
    if let Some(error) = event.get("turnError") {
        return format!(
            "turnError:{}",
            error["failure"]["detail"].as_str().unwrap_or_default()
        );
    }
    ["turnStarted", "stepStarted", "turnDone", "turnAborted"]
        .into_iter()
        .find(|kind| event.get(*kind).is_some())
        .unwrap_or("unknown")
        .to_owned()
}

fn labels(events: &[Value]) -> Vec<String> {
    events.iter().map(label).collect()
}

fn by_role<'list>(messages: &'list [Value], role: &str) -> Vec<&'list Value> {
    messages.iter().filter(|m| m["role"] == role).collect()
}

#[tokio::test]
async fn a_turn_streams_indexed_blocks_and_persists_ordered_content_blocks()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;

    let mut untouched = setup.watch(0).await?;
    let (untouched_frames, untouched_end) = setup.engine.finish(&mut untouched).await?;
    assert!(
        matches!(untouched_frames.as_slice(), [frame] if frame["reset"] == true),
        "a session that never ran has nothing to replay: {untouched_frames:?}"
    );
    assert_eq!(untouched_end, json!({}));

    let mut status_stream = setup.engine.stream(WATCH_STATUSES, &json!({})).await?;

    let (sent, events, end) = setup.send_and_watch("answer").await?;
    let messages = setup.messages().await?;

    assert_eq!(sent.body["disposition"], "INPUT_DISPOSITION_STARTED");
    assert_eq!(
        labels(&events),
        [
            "turnStarted",
            "settled:MESSAGE_ROLE_USER",
            "stepStarted",
            "thinking:0:thinking it over",
            "text:1:pong:hi",
            "settled:MESSAGE_ROLE_ASSISTANT",
            "turnDone"
        ]
    );
    assert_eq!(end, json!({}));

    let Some(Frame::Message(status_msg)) = setup.engine.next_frame(&mut status_stream).await?
    else {
        return Err("expected WatchSessionStatuses frame".into());
    };
    assert_eq!(
        status_msg["changed"][0]["sessionId"],
        json!(setup.session_id)
    );

    let assistant = by_role(&messages, "MESSAGE_ROLE_ASSISTANT");
    let [answer] = assistant.as_slice() else {
        return Err(format!("one assistant message expected: {messages:?}").into());
    };
    assert_eq!(
        (&answer["model"], &answer["providerId"], &answer["status"]),
        (
            &json!("answer"),
            &json!(setup.provider_id),
            &json!("MESSAGE_STATUS_DONE"),
        )
    );
    let blocks = answer["blocks"].as_array().ok_or("missing blocks")?;
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0]["thinking"]["thinking"], "thinking it over");
    assert!(
        blocks[0]["thinking"]["startedAt"].is_string()
            && blocks[0]["thinking"]["finishedAt"].is_string()
    );
    assert_eq!(blocks[1]["text"]["text"], "pong:hi");
    assert_eq!(
        by_role(&messages, "MESSAGE_ROLE_USER")[0]["blocks"][0]["text"]["text"],
        "hi"
    );

    setup.engine.close().await;
    let (_, status_end) = setup.engine.finish(&mut status_stream).await?;
    assert_eq!(
        status_end,
        json!({}),
        "Engine::close immediately closes WatchSessionStatuses stream"
    );
    Ok(())
}

#[tokio::test]
async fn tool_calls_persist_ordered_blocks_and_settled_tool_messages() -> Result<(), Box<dyn Error>>
{
    let mut setup = setup().await?;

    let (_, events, _) = setup.send_and_watch("tools").await?;
    let messages = setup.messages().await?;
    let written = fs::read_to_string(
        setup
            .engine
            .data_dir()
            .join("workspaces")
            .join(&setup.session_id)
            .join("notes.txt"),
    )?;

    assert_eq!(
        labels(&events),
        [
            "turnStarted",
            "settled:MESSAGE_ROLE_USER",
            "stepStarted",
            "thinking:0:use tools",
            "text:1:working",
            "settled:MESSAGE_ROLE_ASSISTANT",
            r#"toolCallStarted:2:"write_file":"{\"content\":\"hi\",\"path\":\"notes.txt\"}""#,
            "toolSettled:\"c1\":false",
            r#"toolCallStarted:3:"read_file":"{\"path\":\"missing.txt\"}""#,
            "toolSettled:\"c2\":true",
            r#"toolCallStarted:4:"fly":"{}""#,
            "toolSettled:\"c3\":true",
            "stepStarted",
            "text:0:saved",
            "settled:MESSAGE_ROLE_ASSISTANT",
            "turnDone",
        ]
    );
    assert_eq!(written, "hi");

    let c1_settled = events
        .iter()
        .find_map(|e| {
            let m = &e.get("messageSettled")?["message"];
            (m["toolResult"]["toolCallId"] == "c1").then_some(m)
        })
        .ok_or("missing c1 settled event")?;
    assert_eq!(
        c1_settled["blocks"][0]["text"]["text"],
        "wrote 2 bytes to notes.txt"
    );
    let c1_details: Value = serde_json::from_str(
        c1_settled["toolResult"]["details"]
            .as_str()
            .unwrap_or_default(),
    )?;
    assert_eq!(c1_details, json!({ "path": "notes.txt", "bytes": 2 }));

    let tool_msgs = by_role(&messages, "MESSAGE_ROLE_TOOL");
    assert_eq!(tool_msgs.len(), 3);
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_failing_model_ends_the_turn_with_turn_error() -> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;

    let (_, events, _) = setup.send_and_watch("fail").await?;
    let messages = setup.messages().await?;

    let labels = labels(&events);
    let [
        turn_started,
        user_settled,
        step_started,
        assistant_settled,
        turn_error,
    ] = labels.as_slice()
    else {
        return Err(format!("the turn ends in a turn error: {labels:?}").into());
    };
    assert_eq!(
        [turn_started, user_settled, step_started, assistant_settled],
        [
            "turnStarted",
            "settled:MESSAGE_ROLE_USER",
            "stepStarted",
            "settled:MESSAGE_ROLE_ASSISTANT"
        ]
    );
    assert!(
        turn_error.starts_with("turnError:") && turn_error.contains("boom"),
        "the turn error carries the upstream failure: {labels:?}"
    );
    let assistant = by_role(&messages, "MESSAGE_ROLE_ASSISTANT");
    let failure = &assistant[0]["failure"];
    assert_eq!(assistant[0]["status"], json!("MESSAGE_STATUS_ERROR"));
    assert_eq!(
        failure["unavailable"]["reason"],
        json!("REASON_PROVIDER_FAILURE"),
        "an upstream 500 is a provider failure: {failure}"
    );
    assert!(
        failure["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("boom")),
        "the failure keeps the upstream answer: {failure}"
    );
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn watch_session_resumes_by_after_seq_and_epoch_queues_inputs_and_aborts()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    let started = setup.send_input("hang", "hi").await?;
    let message_id = started.body["messageId"].clone();
    let mut frames = setup.watch(0).await?;
    let mut seen = Vec::new();
    let mut epoch_str = String::new();
    while !seen
        .iter()
        .any(|ev| label(ev).starts_with("text:0:partial"))
    {
        match setup.engine.next_frame(&mut frames).await? {
            Some(Frame::Message(frame)) => {
                if epoch_str.is_empty() {
                    epoch_str = frame["epoch"].as_str().unwrap_or_default().to_owned();
                }
                if let Some(arr) = frame["events"].as_array() {
                    seen.extend(arr.iter().cloned());
                }
            }
            other => return Err(format!("turn ended early: {other:?}").into()),
        }
    }
    assert!(
        !epoch_str.is_empty(),
        "non-zero epoch returned on WatchSessionResponse"
    );

    let streaming_tree = setup.tree().await?;
    let streaming = streaming_tree["messages"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let sessions = setup.engine.call(LIST_SESSIONS, &json!({})).await?;
    let busy_leaf = setup
        .engine
        .call(SET_LEAF, &json!({ "sessionId": setup.session_id }))
        .await?;
    let busy_send = setup.send_input("answer", "conflict").await?;
    let busy_branch = setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": setup.session_id,
                "providerId": setup.provider_id,
                "model": "answer",
                "content": "branched",
                "delivery": "INPUT_DELIVERY_STEER",
                "fromRoot": true,
            }),
        )
        .await?;
    let queued_follow = setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": setup.session_id,
                "providerId": setup.provider_id,
                "model": "answer",
                "content": "follow",
                "delivery": "INPUT_DELIVERY_FOLLOW_UP",
            }),
        )
        .await?;
    let queued_steer = setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": setup.session_id,
                "providerId": setup.provider_id,
                "model": "answer",
                "content": "steer",
                "delivery": "INPUT_DELIVERY_STEER",
            }),
        )
        .await?;
    assert_eq!(
        queued_follow.body["disposition"],
        "INPUT_DISPOSITION_QUEUED_FOLLOW_UP"
    );
    assert_eq!(
        queued_steer.body["disposition"],
        "INPUT_DISPOSITION_QUEUED_STEER"
    );

    let mut resumed = setup.watch(2).await?;
    let aborted = setup
        .engine
        .call(ABORT_SESSION, &json!({ "sessionId": setup.session_id }))
        .await?;
    let (rest_frames, end) = setup.engine.finish(&mut frames).await?;
    let (replayed_frames, resumed_end) = setup.engine.finish(&mut resumed).await?;
    let rest = flatten_events(&rest_frames);
    let replayed = flatten_events(&replayed_frames);
    let after = setup.messages().await?;

    assert!(by_role(&streaming, "MESSAGE_ROLE_ASSISTANT").is_empty());
    assert_eq!(streaming_tree["activeMessageId"], message_id);
    assert_eq!(sessions.body["sessions"][0]["activeMessageId"], message_id);
    let busy = precondition_failure(v1::failed_precondition::Reason::SessionBusy);
    assert_failure(&busy_leaf, &busy);
    assert_failure(&busy_send, &busy);
    assert_failure(&busy_branch, &busy);
    assert_eq!(aborted.status, 200);
    assert_eq!(
        labels(&rest),
        [
            "queueUpdated:1",
            "queueUpdated:2",
            "queueUpdated:0",
            "settled:MESSAGE_ROLE_ASSISTANT",
            "turnAborted"
        ]
    );
    assert_eq!(end, json!({}));
    assert_eq!(
        labels(&replayed),
        [
            "stepStarted",
            "text:0:partial",
            "queueUpdated:1",
            "queueUpdated:2",
            "queueUpdated:0",
            "settled:MESSAGE_ROLE_ASSISTANT",
            "turnAborted"
        ]
    );
    assert_eq!(resumed_end, json!({}));
    assert_eq!(
        by_role(&after, "MESSAGE_ROLE_ASSISTANT")[0]["status"],
        "MESSAGE_STATUS_ABORTED"
    );

    let mut bad_epoch = setup
        .engine
        .stream(
            WATCH_SESSION,
            &json!({
                "sessionId": setup.session_id,
                "afterSeq": 1,
                "epoch": "999999",
            }),
        )
        .await?;
    let (reset_frames, _) = setup.engine.finish(&mut bad_epoch).await?;
    assert_eq!(reset_frames.len(), 1);
    assert_eq!(reset_frames[0]["reset"], true);
    assert!(reset_frames[0]["lastOutcome"].get("aborted").is_some());

    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn steer_mid_tool_streams_live_bash_updates_skips_sibling_tool_and_chains_follow_up()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    setup.send_input("wait", "run wait").await?;
    let mut frames = setup.watch(0).await?;

    let mut seen_update = false;
    while !seen_update {
        match setup.engine.next_frame(&mut frames).await? {
            Some(Frame::Message(frame)) => {
                if frame["events"]
                    .as_array()
                    .is_some_and(|arr| arr.iter().any(|ev| ev.get("toolCallUpdated").is_some()))
                {
                    seen_update = true;
                }
            }
            other => return Err(format!("ended before ToolCallUpdated: {other:?}").into()),
        }
    }

    let steer = setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": setup.session_id,
                "providerId": setup.provider_id,
                "model": "wait",
                "content": "steered",
                "delivery": "INPUT_DELIVERY_STEER",
            }),
        )
        .await?;
    let follow = setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": setup.session_id,
                "providerId": setup.provider_id,
                "model": "answer",
                "content": "followed",
                "delivery": "INPUT_DELIVERY_FOLLOW_UP",
            }),
        )
        .await?;
    assert_eq!(steer.status, 200);
    assert_eq!(follow.status, 200);

    setup.release_tool()?;
    let (rest_frames, end) = setup.engine.finish(&mut frames).await?;
    assert_eq!(end, json!({}));
    let rest_labels = labels(&flatten_events(&rest_frames));
    assert!(rest_labels.contains(&"toolSettled:\"w2\":true".to_owned()));
    assert!(rest_labels.contains(&"text:0:after-wait:steered".to_owned()));
    assert!(rest_labels.contains(&"text:1:pong:followed".to_owned()));
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn aborting_while_a_tool_runs_settles_cancelled_siblings_and_calls_the_model_no_more()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    setup.send_input("wait", "hi").await?;
    let mut frames = setup.watch(0).await?;
    setup.until_tool_started(&mut frames).await?;

    let aborted = setup
        .engine
        .call(ABORT_SESSION, &json!({ "sessionId": setup.session_id }))
        .await?;
    let (rest_frames, end) = setup.engine.finish(&mut frames).await?;
    let messages = setup.messages().await?;

    assert_eq!(aborted.status, 200);
    let rest_labels: Vec<_> = labels(&flatten_events(&rest_frames))
        .into_iter()
        .filter(|l| !l.starts_with("toolCallUpdated:"))
        .collect();
    assert_eq!(
        rest_labels,
        [
            r#"toolSettled:"w1":false"#,
            r#"toolSettled:"w2":true"#,
            "settled:MESSAGE_ROLE_ASSISTANT",
            "turnAborted"
        ]
    );
    assert_eq!(end, json!({}));
    assert_eq!(
        by_role(&messages, "MESSAGE_ROLE_ASSISTANT").len(),
        2,
        "the aborted turn closes with an aborted reply: {messages:?}"
    );
    let answered: Vec<&Value> = by_role(&messages, "MESSAGE_ROLE_TOOL")
        .into_iter()
        .map(|m| &m["toolResult"]["toolCallId"])
        .collect();
    assert_eq!(answered, [&json!("w1"), &json!("w2")]);
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn deleting_the_session_while_a_tool_runs_aborts_cleanly_without_leaving_a_ghost_jsonl()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    setup.send_input("wait", "hi").await?;
    let mut frames = setup.watch(0).await?;
    setup.until_tool_started(&mut frames).await?;

    let log_path = setup
        .engine
        .data_dir()
        .join("sessions")
        .join(format!("{}.jsonl", setup.session_id));

    let deleted = setup
        .engine
        .call(DELETE_SESSION, &json!({ "id": setup.session_id }))
        .await?;
    let (_, end) = setup.engine.finish(&mut frames).await?;

    assert_eq!(deleted.status, 200);
    assert_eq!(end, json!({}));
    assert!(
        !log_path.exists(),
        "no ghost .jsonl recreated after DeleteSession"
    );
    let listed = setup.engine.call(LIST_SESSIONS, &json!({})).await?;
    assert_eq!(listed.body, json!({}));
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_model_without_tool_calling_sees_no_tools_and_no_earlier_tool_calls()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    setup.send_and_watch("tools").await?;
    let updated = setup
        .engine
        .call(
            UPDATE_PROVIDER,
            &json!({
                "id": setup.provider_id,
                "models": {
                    "models": [{
                        "id": "plain",
                        "enabled": true,
                        "contextWindow": 128000,
                        "capabilities": { "tools": false },
                        "params": [{ "key": "stream", "flag": { "defaultValue": true } }],
                    }],
                },
            }),
        )
        .await?;

    let (_, events, _) = setup.send_and_watch("plain").await?;
    assert_eq!(updated.status, 200);
    assert!(labels(&events).contains(&"text:0:tools:false history:false".to_owned()));
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_turn_fails_before_it_starts_once_the_bound_directory_is_gone()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    let bound = dunce::canonicalize(&dir.0)?.to_string_lossy().into_owned();
    let session = setup
        .engine
        .call(CREATE_SESSION, &json!({ "directory": dir.0 }))
        .await?;
    drop(dir);

    let reply = setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": session.body["session"]["id"],
                "providerId": setup.provider_id,
                "model": "answer",
                "content": "hi",
            }),
        )
        .await?;

    assert_failure(&reply, &directory_failure(&bound));
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_follow_up_queued_while_a_tool_runs_starts_after_the_turn() -> Result<(), Box<dyn Error>>
{
    let mut setup = setup().await?;
    let started = setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": setup.session_id,
                "providerId": setup.provider_id,
                "model": "wait",
                "content": "hi",
                "delivery": "INPUT_DELIVERY_FOLLOW_UP",
            }),
        )
        .await?;
    assert_eq!(started.body["disposition"], "INPUT_DISPOSITION_STARTED");
    let mut frames = setup.watch(0).await?;
    setup.until_tool_started(&mut frames).await?;

    let queued = setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": setup.session_id,
                "providerId": setup.provider_id,
                "model": "answer",
                "content": "after",
                "delivery": "INPUT_DELIVERY_FOLLOW_UP",
            }),
        )
        .await?;
    assert_eq!(
        queued.body["disposition"],
        "INPUT_DISPOSITION_QUEUED_FOLLOW_UP"
    );

    setup.release_tool()?;
    let (rest_frames, end) = setup.engine.finish(&mut frames).await?;
    let rest = flatten_events(&rest_frames);
    let rest_labels = labels(&rest);
    assert!(
        rest_labels.contains(&"queueUpdated:1".to_owned())
            && rest_labels.contains(&"queueUpdated:0".to_owned())
    );
    let last = rest.last().map_or_default(label);
    assert_eq!(last, "turnDone", "{rest:?}");
    assert_eq!(end, json!({}));
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn invalid_requests_carry_their_failures_and_turns_fail_on_bad_workspaces()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    let unknown = "00000000-0000-4000-8000-000000000000";
    let send = |session: &str, provider: &str, model: &str, content: &str| {
        json!({
            "sessionId": session,
            "providerId": provider,
            "model": model,
            "content": content,
        })
    };
    let (session, provider) = (setup.session_id.clone(), setup.provider_id.clone());
    let unary_cases = [
        (
            SEND_INPUT,
            send("x", &provider, "m", "hi"),
            Expected::Internal("invalid id `x`"),
        ),
        (
            SEND_INPUT,
            send(&session, "x", "m", "hi"),
            Expected::Internal("invalid id `x`"),
        ),
        (
            SEND_INPUT,
            send(&session, &provider, "m", " "),
            Expected::Failure(field_failure(Field::MessageContent, Rule::Required)),
        ),
        (
            SEND_INPUT,
            send(&session, &provider, " ", "hi"),
            Expected::Failure(field_failure(Field::Model, Rule::Required)),
        ),
        (
            SEND_INPUT,
            send(unknown, &provider, "m", "hi"),
            Expected::Failure(not_found_failure(Resource::Session)),
        ),
        (
            SEND_INPUT,
            send(&session, unknown, "m", "hi"),
            Expected::Failure(not_found_failure(Resource::Provider)),
        ),
        (
            SEND_INPUT,
            send(&session, &provider, "unlisted", "hi"),
            Expected::Failure(not_found_failure(Resource::Model)),
        ),
        (
            SEND_INPUT,
            json!({
                "sessionId": session,
                "providerId": provider,
                "model": "answer",
                "content": "hi",
                "parentMessageId": "x",
            }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            SEND_INPUT,
            json!({
                "sessionId": session,
                "providerId": provider,
                "model": "answer",
                "content": "hi",
                "parentMessageId": unknown,
            }),
            Expected::Failure(not_found_failure(Resource::Message)),
        ),
        (
            ABORT_SESSION,
            json!({ "sessionId": "x" }),
            Expected::Internal("invalid id `x`"),
        ),
    ];

    for (path, body, expected) in unary_cases {
        let reply = setup.engine.call(path, &body).await?;
        assert_expected(&reply, &expected);
    }

    for (body, expected) in [
        (
            json!({ "sessionId": "x" }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            json!({ "sessionId": unknown }),
            Expected::Failure(not_found_failure(Resource::Session)),
        ),
    ] {
        let mut frames = setup.engine.stream(WATCH_SESSION, &body).await?;
        let (events, end) = setup.engine.finish(&mut frames).await?;
        assert!(events.is_empty());
        assert_stream_expected(&end, &expected);
    }

    let unknown_abort = setup
        .engine
        .call(ABORT_SESSION, &json!({ "sessionId": unknown }))
        .await?;
    assert_eq!(unknown_abort.status, 200);

    let workspaces = setup.engine.data_dir().join("workspaces");
    fs::remove_dir_all(&workspaces)?;
    fs::write(&workspaces, "not a directory")?;
    let without_workspace = setup.send_input("answer", "hi").await?;
    assert_internal(&without_workspace, "create workspace");
    setup.engine.reopen_with_secret_key("rotated").await?;
    let with_rotated_key = setup.send_input("answer", "hi").await?;
    assert_failure(
        &with_rotated_key,
        &data_loss_failure(v1::data_loss::Reason::ApiKeyUnreadable, "decrypt failed"),
    );

    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn branching_labels_and_leaf_updates_operate_on_the_message_tree()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;

    setup.send_branch("answer", "first", false, None).await?;
    let mut w1 = setup.watch(0).await?;
    setup.engine.finish(&mut w1).await?;
    let tree1 = setup.tree().await?;
    let msgs1 = tree1["messages"].as_array().ok_or("missing messages")?;
    let user1_id = msgs1[0]["id"].as_str().ok_or("no user1 id")?.to_owned();
    let assistant1_id = msgs1[1]["id"]
        .as_str()
        .ok_or("no assistant1 id")?
        .to_owned();
    assert_eq!(tree1["leafId"], assistant1_id);
    assert!(msgs1[0].get("parentId").is_none());
    assert_eq!(msgs1[1]["parentId"], user1_id);

    let labeled = setup
        .engine
        .call(
            SET_LABEL,
            &json!({
                "sessionId": setup.session_id,
                "messageId": assistant1_id,
                "label": " main branch ",
            }),
        )
        .await?;
    assert_eq!(labeled.body["message"]["label"], "main branch");
    let labeled_tree = setup.tree().await?;
    assert_eq!(labeled_tree["messages"][1]["label"], "main branch");
    let cleared = setup
        .engine
        .call(
            SET_LABEL,
            &json!({
                "sessionId": setup.session_id,
                "messageId": assistant1_id,
                "label": "   ",
            }),
        )
        .await?;
    assert!(cleared.body["message"].get("label").is_none());

    setup
        .send_branch("answer", "fresh root", true, None)
        .await?;
    let mut root_watch = setup.watch(0).await?;
    let (root_frames, _) = setup.engine.finish(&mut root_watch).await?;
    let root_events = flatten_events(&root_frames);
    assert!(root_events[0]["turnStarted"].get("parentId").is_none());

    setup
        .send_branch("answer", "forked", false, Some(&assistant1_id))
        .await?;
    let mut sub_watch = setup.watch(0).await?;
    let (sub_frames, _) = setup.engine.finish(&mut sub_watch).await?;
    let sub_events = flatten_events(&sub_frames);
    assert_eq!(sub_events[0]["turnStarted"]["parentId"], assistant1_id);

    let rewound = setup
        .engine
        .call(
            SET_LEAF,
            &json!({
                "sessionId": setup.session_id,
                "leafId": assistant1_id,
            }),
        )
        .await?;
    assert_eq!(rewound.body["session"]["leafId"], assistant1_id);

    let bad_leaf = setup
        .engine
        .call(
            SET_LEAF,
            &json!({
                "sessionId": setup.session_id,
                "leafId": user1_id,
            }),
        )
        .await?;
    assert_internal(&bad_leaf, "invalid branch point");

    let bad_branch = setup
        .send_branch("answer", "bad", false, Some(&user1_id))
        .await?;
    assert_internal(&bad_branch, "invalid branch point");

    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn algebraic_request_params_and_builtin_web_search_round_trip_across_all_formats()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    let updated = setup
        .engine
        .call(
            UPDATE_PROVIDER,
            &json!({
                "id": setup.provider_id,
                "models": {
                    "models": [{
                        "id": "search",
                        "name": "Search Model",
                        "enabled": true,
                        "contextWindow": 128000,
                        "capabilities": {
                            "tools": true,
                            "developerRole": true,
                            "streamIncludeUsage": true,
                            "promptCacheKey": true,
                        },
                        "params": [
                            { "key": "stream", "flag": { "defaultValue": true } },
                            { "key": "reasoning_effort", "choice": { "values": ["high"] } },
                            { "key": "service_tier", "choice": { "values": ["flex"] } },
                            { "key": "web_search_context_size", "choice": { "values": ["high", "medium"], "defaultValue": "high" } },
                            { "key": "thinking", "choice": { "values": ["enabled"] } },
                            { "key": "verbosity", "choice": { "values": ["low"] } },
                            { "key": "prompt_cache_retention", "choice": { "values": ["24h"] } },
                            { "key": "tool_choice", "choice": { "values": ["required"] } },
                            { "key": "temperature", "floatRange": { "min": 0.0, "max": 2.0 } },
                            { "key": "max_completion_tokens", "intRange": { "min": 1, "max": 8192 } },
                            { "key": "stop", "stringList": { "maxItems": 2 } },
                        ],
                    }],
                },
            }),
        )
        .await?;
    assert_eq!(updated.status, 200);

    let sent = setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": setup.session_id,
                "providerId": setup.provider_id,
                "model": "search",
                "content": "find docs",
                "webSearchMode": "WEB_SEARCH_MODE_BUILTIN",
                "params": {
                    "values": {
                        "stream": { "flag": true },
                        "reasoning_effort": { "strVal": "high" },
                        "service_tier": { "strVal": "flex" },
                        "thinking": { "strVal": "enabled" },
                        "web_search_context_size": { "strVal": "medium" },
                        "verbosity": { "strVal": "low" },
                        "prompt_cache_retention": { "strVal": "24h" },
                        "tool_choice": { "strVal": "required" },
                        "temperature": { "floatVal": 0.5 },
                        "max_completion_tokens": { "intVal": 2048 },
                        "stop": { "listVal": { "items": ["END"] } },
                    },
                },
            }),
        )
        .await?;
    assert_eq!(sent.status, 200);
    let mut frames = setup.watch(0).await?;
    let (raw_frames, _) = setup.engine.finish(&mut frames).await?;
    let events = flatten_events(&raw_frames);
    assert!(
        labels(&events).contains(
            &"text:0:role:developer effort:high tier:flex key:true ws:medium think:enabled verb:low ret:24h choice:required temp:0.5 max:2048 stop:[\"END\"]"
                .to_owned()
        ),
        "outbound wire fields matched: {:?}",
        labels(&events)
    );
    assert!(
        events
            .iter()
            .any(|ev| ev.get("webSearchFinished").is_some())
    );

    let base_url = serve(
        Router::new()
            .route("/v1/responses", post(responses_endpoint))
            .route("/v1/messages", post(anthropic_endpoint))
            .route(
                "/v1beta/models/gemini-4-carbon:generateContent",
                post(gemini_endpoint),
            ),
    )
    .await?;

    let resp_provider = setup
        .engine
        .call(
            CREATE_PROVIDER,
            &json!({
                "apiFormat": "API_FORMAT_OPENAI_RESPONSES",
                "identifier": "resp-v",
                "baseUrl": format!("{base_url}/v1"),
                "apiKey": "sk-1",
                "models": [{
                    "id": "gpt-5.4",
                    "enabled": true,
                    "contextWindow": 128000,
                    "capabilities": { "tools": true, "encryptedReasoning": true },
                    "params": [
                        { "key": "stream", "flag": { "defaultValue": true } },
                        { "key": "store", "flag": { "defaultValue": false } },
                        { "key": "reasoning_effort", "choice": { "values": ["high"], "defaultValue": "high" } },
                        { "key": "reasoning_summary", "choice": { "values": ["auto"], "defaultValue": "auto" } },
                        { "key": "service_tier", "choice": { "values": ["priority"], "defaultValue": "priority" } },
                        { "key": "prompt_cache", "flag": { "defaultValue": true } },
                        { "key": "prompt_cache_mode", "choice": { "values": ["implicit"], "defaultValue": "implicit" } },
                        { "key": "web_search_context_size", "choice": { "values": ["high"], "defaultValue": "high" } },
                    ],
                }],
            }),
        )
        .await?;
    let resp_pid = resp_provider.body["provider"]["id"]
        .as_str()
        .ok_or("no id")?;
    let s_resp = setup.engine.call(CREATE_SESSION, &json!({})).await?;
    let s_resp_id = s_resp.body["session"]["id"].as_str().ok_or("no sid")?;
    setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": s_resp_id,
                "providerId": resp_pid,
                "model": "gpt-5.4",
                "content": "go",
                "webSearchMode": "WEB_SEARCH_MODE_BUILTIN",
            }),
        )
        .await?;
    let mut wf = setup
        .engine
        .stream(WATCH_SESSION, &json!({ "sessionId": s_resp_id }))
        .await?;
    let (rf, _) = setup.engine.finish(&mut wf).await?;
    assert!(
        labels(&flatten_events(&rf))
            .contains(&"text:1:effort:high summary:auto tier:priority store:Some(false) inc:true cache:implicit ws:high".to_owned())
    );

    let anth_provider = setup
        .engine
        .call(
            CREATE_PROVIDER,
            &json!({
                "apiFormat": "API_FORMAT_ANTHROPIC",
                "identifier": "anth-v",
                "baseUrl": base_url,
                "apiKey": "sk-1",
                "models": [{
                    "id": "claude-opus-5-5",
                    "enabled": true,
                    "contextWindow": 128000,
                    "capabilities": { "tools": true },
                    "params": [
                        { "key": "stream", "flag": { "defaultValue": true } },
                        { "key": "max_tokens", "intRange": { "min": 1, "defaultValue": 16000 } },
                        { "key": "effort", "choice": { "values": ["high"], "defaultValue": "high" } },
                        { "key": "thinking", "choice": { "values": ["adaptive"], "defaultValue": "adaptive" } },
                        { "key": "thinking_display", "choice": { "values": ["summarized"], "defaultValue": "summarized" } },
                        { "key": "cache_control", "flag": { "defaultValue": true } },
                        { "key": "cache_control_ttl", "choice": { "values": ["1h"], "defaultValue": "1h" } },
                        { "key": "web_search_max_uses", "intRange": { "min": 1, "defaultValue": 5 } },
                        { "key": "tool_choice", "choice": { "values": ["any"], "defaultValue": "any" } },
                    ],
                }],
            }),
        )
        .await?;
    let anth_pid = anth_provider.body["provider"]["id"]
        .as_str()
        .ok_or("no id")?;
    let s_anth = setup.engine.call(CREATE_SESSION, &json!({})).await?;
    let s_anth_id = s_anth.body["session"]["id"].as_str().ok_or("no sid")?;
    setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": s_anth_id,
                "providerId": anth_pid,
                "model": "claude-opus-5-5",
                "content": "go",
                "webSearchMode": "WEB_SEARCH_MODE_BUILTIN",
            }),
        )
        .await?;
    let mut wf = setup
        .engine
        .stream(WATCH_SESSION, &json!({ "sessionId": s_anth_id }))
        .await?;
    let (af, _) = setup.engine.finish(&mut wf).await?;
    assert!(
        labels(&flatten_events(&af)).contains(
            &"text:1:effort:high think:adaptive/summarized ttl:1h ws:true uses:5 choice:auto"
                .to_owned()
        ),
        "Anthropic thinking downgrades forced tool_choice 'any' to 'auto'"
    );

    let gem_provider = setup
        .engine
        .call(
            CREATE_PROVIDER,
            &json!({
                "apiFormat": "API_FORMAT_GEMINI",
                "identifier": "gem-v",
                "baseUrl": base_url,
                "apiKey": "sk-1",
                "models": [{
                    "id": "gemini-4-carbon",
                    "enabled": true,
                    "contextWindow": 128000,
                    "capabilities": { "tools": true, "googleSearch": true, "urlContext": true },
                    "params": [
                        { "key": "stream", "flag": { "defaultValue": false } },
                        { "key": "thinking_level", "choice": { "values": ["HIGH"], "defaultValue": "HIGH" } },
                        { "key": "include_thoughts", "flag": { "defaultValue": true } },
                    ],
                }],
            }),
        )
        .await?;
    let gem_pid = gem_provider.body["provider"]["id"]
        .as_str()
        .ok_or("no id")?;
    let s_gem = setup.engine.call(CREATE_SESSION, &json!({})).await?;
    let s_gem_id = s_gem.body["session"]["id"].as_str().ok_or("no sid")?;
    setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": s_gem_id,
                "providerId": gem_pid,
                "model": "gemini-4-carbon",
                "content": "go",
                "webSearchMode": "WEB_SEARCH_MODE_BUILTIN",
            }),
        )
        .await?;
    let mut wf = setup
        .engine
        .stream(WATCH_SESSION, &json!({ "sessionId": s_gem_id }))
        .await?;
    let (gf, _) = setup.engine.finish(&mut wf).await?;
    assert!(
        labels(&flatten_events(&gf))
            .contains(&"text:0:level:HIGH inc:true gs:true uc:true".to_owned())
    );

    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn closing_the_engine_saves_the_partial_reply_of_a_running_turn() -> Result<(), Box<dyn Error>>
{
    let mut setup = setup().await?;
    setup.send_input("hang", "hi").await?;
    let mut frames = setup.watch(0).await?;
    let mut seen = Vec::new();
    while !seen.contains(&"text:0:partial".to_owned()) {
        match setup.engine.next_frame(&mut frames).await? {
            Some(Frame::Message(frame)) => seen.extend(labels(&flatten_events(&[frame]))),
            other => return Err(format!("turn ended early: {other:?}").into()),
        }
    }
    let log = setup
        .engine
        .data_dir()
        .join("sessions")
        .join(format!("{}.jsonl", setup.session_id));

    setup.engine.close().await;

    let (logged, _) = SessionLogWriter::load(log).await?;
    let statuses: Vec<_> = logged
        .messages
        .iter()
        .map(|message| (message.status, message.body.visible_text()))
        .collect();
    assert_eq!(
        statuses,
        [
            (MessageStatus::Done, "hi".to_owned()),
            (MessageStatus::Aborted, "partial".to_owned())
        ]
    );
    Ok(())
}
