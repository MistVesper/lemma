//! `AgentService` over Connect on an engine: `SendInput`, `WatchSession`,
//! `AbortSession`, `steer` and `follow_up` queues, live `bash` output updates,
//! dual-channel tool results, and ordered `ContentBlock` persistence.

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
    DataDir, Frame, Frames, Reply, TestEngine, assert_reason, assert_stream_reason, serve,
};
use futures::{StreamExt, stream};
use lemma_proto::lemma::v1::ErrorReason;
use serde_json::{Value, json};

const SEND_INPUT: &str = "/lemma.v1.AgentService/SendInput";
const WATCH_SESSION: &str = "/lemma.v1.AgentService/WatchSession";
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
            let stop = &request["stop"];
            let summary = format!(
                "role:{role} effort:{effort} tier:{tier} key:{cache_key_set} ws:{ws_size} think:{thinking} verb:{verbosity} ret:{retention} choice:{choice} stop:{stop}"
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
    let context = request["reasoning"]["context"].as_str().unwrap_or_default();
    let mode = request["reasoning"]["mode"].as_str().unwrap_or_default();
    let choice = request["tool_choice"].as_str().unwrap_or_default();
    let verbosity = request["text"]["verbosity"].as_str().unwrap_or_default();
    let retention = request["prompt_cache_retention"]
        .as_str()
        .unwrap_or_default();
    let ws_size = request["tools"]
        .as_array()
        .and_then(|tools| tools.iter().find(|tool| tool["type"] == "web_search"))
        .and_then(|tool| tool["search_context_size"].as_str())
        .unwrap_or_default();
    let text = format!(
        "effort:{effort} summary:{summary} tier:{tier} store:{store:?} inc:{has_sources} ctx:{context} mode:{mode} choice:{choice} verb:{verbosity} ret:{retention} ws:{ws_size}"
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
    let tier = request["service_tier"].as_str().unwrap_or_default();
    let speed = request["speed"].as_str().unwrap_or_default();
    let stop = &request["stop_sequences"];
    let text = format!(
        "effort:{effort} think:{thinking}/{display} ttl:{ttl} ws:{has_ws} uses:{uses} choice:{choice} tier:{tier} speed:{speed} stop:{stop}"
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
    let provider = engine
        .call(
            CREATE_PROVIDER,
            &json!({
                "apiFormat": "API_FORMAT_OPENAI",
                "identifier": "vendor",
                "baseUrl": format!("{base_url}/v1"),
                "apiKey": "sk-1",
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

    async fn send_with_parent(
        &self,
        model: &str,
        content: &str,
        parent_id: Option<&str>,
    ) -> Result<Reply, Box<dyn Error>> {
        let mut body = json!({
            "sessionId": self.session_id,
            "providerId": self.provider_id,
            "model": model,
            "content": content,
            "delivery": "INPUT_DELIVERY_START",
        });
        if let Some(parent_id) = parent_id {
            body["parentId"] = json!(parent_id);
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
        let (events, end) = self.engine.finish(&mut frames).await?;
        Ok((sent, events, end))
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
            .last()
            .is_some_and(|event| event["event"].get("toolCallStarted").is_some())
        {
            match self.engine.next_frame(frames).await? {
                Some(Frame::Message(event)) => seen.push(event),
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
    let event = &event["event"];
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
    if let Some(call) = event.get("toolCallFinished") {
        let is_error = call["isError"].as_bool().unwrap_or(false);
        return format!("toolCallFinished:{}:{is_error}", call["callId"]);
    }
    if let Some(queue) = event.get("queueUpdated") {
        let count = queue["items"].as_array().map_or(0, Vec::len);
        return format!("queueUpdated:{count}");
    }
    if let Some(error) = event.get("turnError") {
        return format!(
            "turnError:{}",
            error["message"].as_str().unwrap_or_default()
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
    let (untouched_events, untouched_end) = setup.engine.finish(&mut untouched).await?;
    assert!(
        untouched_events.is_empty(),
        "watching an untouched idle session finishes immediately: {untouched_events:?}"
    );
    assert_eq!(untouched_end, json!({}), "clean end on untouched session");

    let (sent, events, end) = setup.send_and_watch("answer").await?;
    let messages = setup.messages().await?;

    assert_eq!(
        sent.body["disposition"], "INPUT_DISPOSITION_STARTED",
        "started disposition"
    );
    assert_eq!(
        labels(&events),
        [
            "turnStarted",
            "stepStarted",
            "thinking:0:thinking it over",
            "text:1:pong:hi",
            "turnDone"
        ],
        "events"
    );
    assert!(
        events.iter().enumerate().all(|(i, e)| {
            e["event"]["occurredAt"].is_string()
                && (e["event"]["seq"] == json!((i + 1).to_string())
                    || e["event"]["seq"] == json!(i + 1))
        }),
        "every event carries time and monotonic seq: {events:?}"
    );
    assert!(
        events[0]["event"]["turnStarted"].get("parentId").is_none(),
        "root TurnStarted omits parentId: {events:?}"
    );
    assert_eq!(
        events[1]["event"]["stepStarted"]["parentId"],
        events[0]["event"]["turnStarted"]["messageId"],
        "StepStarted references user message: {events:?}"
    );
    assert_eq!(end, json!({}), "clean end of stream");

    let assistant = by_role(&messages, "assistant");
    let [answer] = assistant.as_slice() else {
        return Err(format!("one assistant message expected: {messages:?}").into());
    };
    assert_eq!(
        (&answer["model"], &answer["providerId"], &answer["status"]),
        (
            &json!("answer"),
            &json!(setup.provider_id),
            &json!("MESSAGE_STATUS_DONE"),
        ),
        "persisted assistant metadata"
    );
    let blocks = answer["blocks"].as_array().ok_or("missing blocks")?;
    assert_eq!(
        blocks.len(),
        2,
        "ordered thinking then text blocks: {blocks:?}"
    );
    assert_eq!(
        blocks[0]["thinking"]["thinking"], "thinking it over",
        "block 0 thinking text"
    );
    assert!(
        blocks[0]["thinking"]["startedAt"].is_string()
            && blocks[0]["thinking"]["finishedAt"].is_string(),
        "thinking block timestamps: {blocks:?}"
    );
    assert_eq!(blocks[1]["text"]["text"], "pong:hi", "block 1 visible text");
    assert_eq!(
        by_role(&messages, "user")[0]["blocks"][0]["text"]["text"],
        "hi",
        "user message text block"
    );
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn tool_calls_persist_ordered_blocks_and_dual_channel_tool_results()
-> Result<(), Box<dyn Error>> {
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
            "stepStarted",
            "thinking:0:use tools",
            "text:1:working",
            r#"toolCallStarted:2:"write_file":"{\"content\":\"hi\",\"path\":\"notes.txt\"}""#,
            "toolCallFinished:\"c1\":false",
            r#"toolCallStarted:3:"read_file":"{\"path\":\"missing.txt\"}""#,
            "toolCallFinished:\"c2\":true",
            r#"toolCallStarted:4:"fly":"{}""#,
            "toolCallFinished:\"c3\":true",
            "stepStarted",
            "text:0:saved",
            "turnDone",
        ],
        "events"
    );
    assert_eq!(written, "hi", "file written by the tool");

    let c1_finished = events
        .iter()
        .find_map(|e| {
            let f = e["event"].get("toolCallFinished")?;
            (f["callId"] == "c1").then_some(f)
        })
        .ok_or("missing c1 finished event")?;
    assert_eq!(
        c1_finished["content"], "wrote 2 bytes to notes.txt",
        "model-facing write_file content"
    );
    let c1_event_details: Value =
        serde_json::from_str(c1_finished["details"].as_str().unwrap_or_default())?;
    assert_eq!(
        c1_event_details,
        json!({ "path": "notes.txt", "bytes": 2 }),
        "UI-only details on ToolCallFinished event"
    );

    let tool_msgs = by_role(&messages, "tool");
    assert_eq!(
        tool_msgs.len(),
        3,
        "three settled tool messages: {messages:?}"
    );
    assert_eq!(
        tool_msgs[0]["blocks"][0]["text"]["text"], "wrote 2 bytes to notes.txt",
        "stored tool message block content"
    );
    let stored_details: Value = serde_json::from_str(
        tool_msgs[0]["toolResult"]["details"]
            .as_str()
            .unwrap_or_default(),
    )?;
    assert_eq!(
        stored_details,
        json!({ "path": "notes.txt", "bytes": 2 }),
        "stored toolResult UI details"
    );
    assert!(
        tool_msgs[0]["toolResult"]["startedAt"].is_string()
            && tool_msgs[0]["toolResult"]["finishedAt"].is_string(),
        "toolResult timing fields: {:?}",
        tool_msgs[0]
    );
    assert_eq!(
        tool_msgs[0]["toolResult"]["toolName"], "write_file",
        "toolResult toolName"
    );
    assert_eq!(
        (
            &tool_msgs[2]["toolResult"]["toolCallId"],
            &tool_msgs[2]["toolResult"]["isError"]
        ),
        (&json!("c3"), &json!(true)),
        "unknown tool error result"
    );

    let first_assistant_blocks = by_role(&messages, "assistant")[0]["blocks"]
        .as_array()
        .ok_or("missing assistant blocks")?;
    assert_eq!(
        first_assistant_blocks.len(),
        5,
        "thinking, text, and 3 tool call blocks preserved in order"
    );
    assert_eq!(
        first_assistant_blocks[2]["toolCall"]["arguments"],
        r#"{"content":"hi","path":"notes.txt"}"#,
        "toolCall block arguments"
    );
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_failing_model_ends_the_turn_with_turn_error() -> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;

    let (_, events, _) = setup.send_and_watch("fail").await?;
    let messages = setup.messages().await?;

    assert_eq!(
        labels(&events),
        ["turnStarted", "stepStarted", "turnError:upstream 500: boom"],
        "events"
    );
    let assistant = by_role(&messages, "assistant");
    assert_eq!(
        (&assistant[0]["status"], &assistant[0]["error"]),
        (&json!("MESSAGE_STATUS_ERROR"), &json!("upstream 500: boom")),
        "settled error assistant"
    );
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn watch_session_resumes_by_after_seq_queues_inputs_and_aborts() -> Result<(), Box<dyn Error>>
{
    let mut setup = setup().await?;
    let started = setup.send_input("hang", "hi").await?;
    let message_id = started.body["messageId"].clone();
    let mut frames = setup.watch(0).await?;
    let mut seen = Vec::new();
    while seen.len() < 3 {
        match setup.engine.next_frame(&mut frames).await? {
            Some(Frame::Message(event)) => seen.push(event),
            other => return Err(format!("turn ended early: {other:?}").into()),
        }
    }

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
    let busy_parent = setup
        .engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": setup.session_id,
                "providerId": setup.provider_id,
                "model": "answer",
                "content": "branched",
                "delivery": "INPUT_DELIVERY_STEER",
                "parentId": "",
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
        queued_follow.body["disposition"], "INPUT_DISPOSITION_QUEUED_FOLLOW_UP",
        "queued follow-up disposition"
    );
    assert_eq!(
        queued_steer.body["disposition"], "INPUT_DISPOSITION_QUEUED_STEER",
        "queued steer disposition"
    );

    let mut resumed = setup.watch(1).await?;
    let aborted = setup
        .engine
        .call(ABORT_SESSION, &json!({ "sessionId": setup.session_id }))
        .await?;
    let (rest, end) = setup.engine.finish(&mut frames).await?;
    let (replayed, resumed_end) = setup.engine.finish(&mut resumed).await?;
    let after = setup.messages().await?;

    let mut post_idle = setup.watch(0).await?;
    let (post_idle_events, post_idle_end) = setup.engine.finish(&mut post_idle).await?;

    assert_eq!(
        labels(&seen),
        ["turnStarted", "stepStarted", "text:0:partial"],
        "first events"
    );
    assert!(
        by_role(&streaming, "assistant").is_empty(),
        "assistant message is not persisted while streaming"
    );
    assert_eq!(
        streaming_tree["activeMessageId"], message_id,
        "ListMessages reports activeMessageId while running"
    );
    assert_eq!(
        sessions.body["sessions"][0]["activeMessageId"], message_id,
        "ListSessions reports activeMessageId while running"
    );
    assert_reason(&busy_leaf, ErrorReason::SessionBusy);
    assert_reason(&busy_send, ErrorReason::SessionBusy);
    assert_reason(&busy_parent, ErrorReason::SessionBusy);
    assert_eq!(aborted.status, 200, "{aborted:?}");
    assert_eq!(
        labels(&rest),
        [
            "queueUpdated:1",
            "queueUpdated:2",
            "queueUpdated:0",
            "turnAborted"
        ],
        "events after queueing and aborting"
    );
    assert_eq!(end, json!({}), "clean end of stream");
    assert_eq!(
        labels(&replayed),
        [
            "stepStarted",
            "text:0:partial",
            "queueUpdated:1",
            "queueUpdated:2",
            "queueUpdated:0",
            "turnAborted"
        ],
        "resumed with afterSeq = 1"
    );
    assert_eq!(resumed_end, json!({}), "clean end of resumed stream");
    assert_eq!(
        by_role(&after, "assistant")[0]["status"],
        "MESSAGE_STATUS_ABORTED",
        "settled aborted assistant"
    );
    assert_eq!(
        post_idle_events.len(),
        7,
        "watching completed session replays latest run and terminates cleanly"
    );
    assert_eq!(post_idle_end, json!({}), "clean end on post-idle replay");
    let idle_tree = setup.tree().await?;
    assert!(
        idle_tree.get("activeMessageId").is_none(),
        "activeMessageId clears once turn ends: {idle_tree}"
    );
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
            Some(Frame::Message(ev)) => {
                if ev["event"].get("toolCallUpdated").is_some() {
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
    assert_eq!(steer.status, 200, "{steer:?}");
    assert_eq!(follow.status, 200, "{follow:?}");

    setup.release_tool()?;
    let (rest, end) = setup.engine.finish(&mut frames).await?;
    assert_eq!(end, json!({}), "clean end after steered + follow-up turns");
    let rest_labels = labels(&rest);
    assert!(
        rest_labels.contains(&"toolCallFinished:\"w2\":true".to_owned()),
        "w2 skipped with isError=true: {rest_labels:?}"
    );
    assert!(
        rest_labels.contains(&"text:0:after-wait:steered".to_owned()),
        "steered turn ran: {rest_labels:?}"
    );
    assert!(
        rest_labels.contains(&"text:1:pong:followed".to_owned()),
        "follow-up turn chained after TurnDone: {rest_labels:?}"
    );
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn aborting_while_a_tool_runs_keeps_its_result_and_calls_the_model_no_more()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    setup.send_input("wait", "hi").await?;
    let mut frames = setup.watch(0).await?;
    setup.until_tool_started(&mut frames).await?;

    let aborted = setup
        .engine
        .call(ABORT_SESSION, &json!({ "sessionId": setup.session_id }))
        .await?;
    let (rest, end) = setup.engine.finish(&mut frames).await?;
    let messages = setup.messages().await?;

    assert_eq!(aborted.status, 200, "{aborted:?}");
    let rest_labels: Vec<_> = labels(&rest)
        .into_iter()
        .filter(|l| !l.starts_with("toolCallUpdated:"))
        .collect();
    assert_eq!(
        rest_labels,
        [r#"toolCallFinished:"w1":false"#, "turnAborted"],
        "events after the abort"
    );
    assert_eq!(end, json!({}), "clean end of stream");
    assert_eq!(
        by_role(&messages, "assistant").len(),
        1,
        "no model call after the abort: {messages:?}"
    );
    let answered: Vec<&Value> = by_role(&messages, "tool")
        .into_iter()
        .map(|m| &m["toolResult"]["toolCallId"])
        .collect();
    assert_eq!(
        answered,
        [&json!("w1")],
        "w1 keeps its result and w2 does not start: {messages:?}"
    );
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn deleting_the_session_while_a_tool_runs_ends_the_turn_with_an_error_event()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    setup.send_input("wait", "hi").await?;
    let mut frames = setup.watch(0).await?;
    setup.until_tool_started(&mut frames).await?;

    let deleted = setup
        .engine
        .call(DELETE_SESSION, &json!({ "id": setup.session_id }))
        .await?;
    setup.release_tool()?;
    let (rest, end) = setup.engine.finish(&mut frames).await?;

    assert_eq!(deleted.status, 200, "{deleted:?}");
    assert!(
        rest.last()
            .is_some_and(|event| label(event).starts_with("turnError:")),
        "the turn ends with a turnError event: {:?}",
        labels(&rest)
    );
    assert_eq!(end, json!({}), "clean end of stream");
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
                        "openaiChat": {
                            "tools": false,
                            "stream": { "defaultValue": true },
                        },
                    }],
                },
            }),
        )
        .await?;

    let (_, events, _) = setup.send_and_watch("plain").await?;

    assert_eq!(updated.status, 200, "{updated:?}");
    assert!(
        labels(&events).contains(&"text:0:tools:false history:false".to_owned()),
        "the request carries neither tools nor tool history: {:?}",
        labels(&events)
    );
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_turn_fails_before_it_starts_once_the_bound_directory_is_gone()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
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

    assert_reason(&reply, ErrorReason::DirectoryNotFound);
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_database_failure_during_a_turn_ends_it_with_turn_error() -> Result<(), Box<dyn Error>> {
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
    assert_eq!(
        started.body["disposition"], "INPUT_DISPOSITION_STARTED",
        "follow-up on idle session starts immediately"
    );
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
        queued.body["disposition"], "INPUT_DISPOSITION_QUEUED_FOLLOW_UP",
        "follow-up queued before failure"
    );

    setup.engine.close().await;
    setup.release_tool()?;
    let (rest, end) = setup.engine.finish(&mut frames).await?;

    let rest_labels = labels(&rest);
    assert!(
        rest_labels.contains(&"queueUpdated:1".to_owned())
            && rest_labels.contains(&"queueUpdated:0".to_owned()),
        "terminal error drains pending queue: {rest_labels:?}"
    );
    let last = rest.last().map_or_default(label);
    assert!(last.starts_with("turnError:store error: "), "{rest:?}");
    assert_eq!(end, json!({}), "clean end of stream");
    Ok(())
}

#[tokio::test]
async fn invalid_requests_carry_their_reasons() -> Result<(), Box<dyn Error>> {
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
            ErrorReason::IdInvalid,
        ),
        (
            SEND_INPUT,
            send(&session, "x", "m", "hi"),
            ErrorReason::IdInvalid,
        ),
        (
            SEND_INPUT,
            send(&session, &provider, "m", " "),
            ErrorReason::ContentRequired,
        ),
        (
            SEND_INPUT,
            send(&session, &provider, " ", "hi"),
            ErrorReason::ModelRequired,
        ),
        (
            SEND_INPUT,
            send(unknown, &provider, "m", "hi"),
            ErrorReason::SessionNotFound,
        ),
        (
            SEND_INPUT,
            send(&session, unknown, "m", "hi"),
            ErrorReason::ProviderNotFound,
        ),
        (
            SEND_INPUT,
            json!({
                "sessionId": session,
                "providerId": provider,
                "model": "answer",
                "content": "hi",
                "parentId": "x",
            }),
            ErrorReason::IdInvalid,
        ),
        (
            SEND_INPUT,
            json!({
                "sessionId": session,
                "providerId": provider,
                "model": "answer",
                "content": "hi",
                "parentId": unknown,
            }),
            ErrorReason::MessageNotFound,
        ),
        (
            ABORT_SESSION,
            json!({ "sessionId": "x" }),
            ErrorReason::IdInvalid,
        ),
    ];

    for (path, body, reason) in unary_cases {
        let reply = setup.engine.call(path, &body).await?;
        assert_reason(&reply, reason);
    }

    for (body, reason) in [
        (json!({ "sessionId": "x" }), ErrorReason::IdInvalid),
        (
            json!({ "sessionId": unknown }),
            ErrorReason::SessionNotFound,
        ),
    ] {
        let mut frames = setup.engine.stream(WATCH_SESSION, &body).await?;
        let (events, end) = setup.engine.finish(&mut frames).await?;
        assert!(events.is_empty(), "{body}: {events:?}");
        assert_stream_reason(&end, reason);
    }

    let unknown_abort = setup
        .engine
        .call(ABORT_SESSION, &json!({ "sessionId": unknown }))
        .await?;
    assert_eq!(unknown_abort.status, 200, "{unknown_abort:?}");
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn turns_that_cannot_be_prepared_fail_as_internal_errors() -> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;
    fs::write(
        setup.engine.data_dir().join("workspaces"),
        "not a directory",
    )?;

    let without_workspace = setup.send_input("answer", "hi").await?;
    setup.engine.reopen_with_secret_key("rotated").await?;
    let with_rotated_key = setup.send_input("answer", "hi").await?;

    for (case, reply, prefix) in [
        ("workspace", &without_workspace, "create workspace: "),
        (
            "rotated key",
            &with_rotated_key,
            "provider: crypto: decrypt failed",
        ),
    ] {
        assert_eq!(reply.status, 500, "{case}: {reply:?}");
        assert_eq!(reply.body["code"], "internal", "{case}: {reply:?}");
        assert!(
            reply.body["message"]
                .as_str()
                .is_some_and(|m| m.starts_with(prefix)),
            "{case}: {reply:?}"
        );
    }
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn branching_labels_and_leaf_updates_operate_on_the_message_tree()
-> Result<(), Box<dyn Error>> {
    let mut setup = setup().await?;

    setup.send_with_parent("answer", "first", None).await?;
    let mut w1 = setup.watch(0).await?;
    setup.engine.finish(&mut w1).await?;
    let tree1 = setup.tree().await?;
    let msgs1 = tree1["messages"].as_array().ok_or("missing messages")?;
    let user1_id = msgs1[0]["id"].as_str().ok_or("no user1 id")?.to_owned();
    let assistant1_id = msgs1[1]["id"]
        .as_str()
        .ok_or("no assistant1 id")?
        .to_owned();
    assert_eq!(tree1["leafId"], assistant1_id, "leafId after first turn");
    assert!(msgs1[0].get("parentId").is_none(), "root has no parentId");
    assert_eq!(
        msgs1[1]["parentId"], user1_id,
        "assistant parentId points to user"
    );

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
    assert_eq!(
        labeled.body["message"]["label"], "main branch",
        "label trimmed and stored"
    );
    let labeled_tree = setup.tree().await?;
    assert_eq!(
        labeled_tree["messages"][1]["label"], "main branch",
        "ListMessages includes message label"
    );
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
    assert!(
        cleared.body["message"].get("label").is_none(),
        "blank label clears field"
    );

    setup
        .send_with_parent("answer", "fresh root", Some(""))
        .await?;
    let mut root_watch = setup.watch(0).await?;
    let (root_events, _) = setup.engine.finish(&mut root_watch).await?;
    assert!(
        root_events[0]["event"]["turnStarted"]
            .get("parentId")
            .is_none(),
        "Root branch omits parentId: {root_events:?}"
    );

    setup
        .send_with_parent("answer", "forked", Some(&assistant1_id))
        .await?;
    let mut sub_watch = setup.watch(0).await?;
    let (sub_events, _) = setup.engine.finish(&mut sub_watch).await?;
    assert_eq!(
        sub_events[0]["event"]["turnStarted"]["parentId"], assistant1_id,
        "Message branch carries parentId: {sub_events:?}"
    );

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
    assert_eq!(
        rewound.body["session"]["leafId"], assistant1_id,
        "SetSessionLeaf updates session leafId"
    );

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
    assert_reason(&bad_leaf, ErrorReason::InvalidBranchPoint);

    let bad_branch = setup
        .send_with_parent("answer", "bad", Some(&user1_id))
        .await?;
    assert_reason(&bad_branch, ErrorReason::InvalidBranchPoint);

    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn openai_chat_options_and_builtin_web_search_round_trip_through_agent_rpc()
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
                        "openaiChat": {
                            "tools": true,
                            "developerRole": true,
                            "streamIncludeUsage": true,
                            "promptCacheKey": true,
                            "stream": { "defaultValue": true },
                            "reasoningEffort": {
                                "values": ["OPENAI_REASONING_EFFORT_HIGH"],
                            },
                            "serviceTier": {
                                "values": ["OPENAI_SERVICE_TIER_FLEX"],
                            },
                            "webSearchOptions": {
                                "contextSizes": [
                                    "OPENAI_SEARCH_CONTEXT_SIZE_HIGH",
                                    "OPENAI_SEARCH_CONTEXT_SIZE_MEDIUM",
                                ],
                                "defaultContextSize": "OPENAI_SEARCH_CONTEXT_SIZE_HIGH",
                            },
                            "thinking": { "types": ["OPENAI_THINKING_TYPE_ENABLED"] },
                            "verbosity": { "values": ["OPENAI_VERBOSITY_LOW"] },
                            "promptCacheRetention": {
                                "values": ["OPENAI_PROMPT_CACHE_RETENTION_24H"],
                            },
                            "toolChoice": { "values": ["OPENAI_TOOL_CHOICE_REQUIRED"] },
                            "stop": { "maxSequences": 2 },
                        },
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
                "options": {
                    "openaiChat": {
                        "stream": true,
                        "reasoningEffort": "OPENAI_REASONING_EFFORT_HIGH",
                        "serviceTier": "OPENAI_SERVICE_TIER_FLEX",
                        "thinking": "OPENAI_THINKING_TYPE_ENABLED",
                        "webSearchOptions": {
                            "searchContextSize": "OPENAI_SEARCH_CONTEXT_SIZE_MEDIUM",
                        },
                        "verbosity": "OPENAI_VERBOSITY_LOW",
                        "promptCacheRetention": "OPENAI_PROMPT_CACHE_RETENTION_24H",
                        "toolChoice": "OPENAI_TOOL_CHOICE_REQUIRED",
                        "stop": ["END"],
                    },
                },
            }),
        )
        .await?;
    assert_eq!(sent.status, 200);
    let mut frames = setup.watch(0).await?;
    let (events, _) = setup.engine.finish(&mut frames).await?;

    assert!(
        labels(&events).contains(
            &"text:0:role:developer effort:high tier:flex key:true ws:medium think:enabled verb:low ret:24h choice:required stop:[\"END\"]"
                .to_owned()
        ),
        "outbound wire fields matched: {:?}",
        labels(&events)
    );
    assert!(
        events
            .iter()
            .any(|ev| ev["event"].get("webSearchFinished").is_some()),
        "webSearchFinished event emitted: {events:?}"
    );

    let msgs = setup.messages().await?;
    assert_eq!(
        msgs[1]["blocks"][1]["webSearch"]["sources"][0]["url"],
        "https://openai.com/api"
    );

    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn openai_responses_options_and_builtin_web_search_round_trip_through_agent_rpc()
-> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let base_url = serve(Router::new().route("/v1/responses", post(responses_endpoint))).await?;
    let created = engine
        .call(
            CREATE_PROVIDER,
            &json!({
                "apiFormat": "API_FORMAT_OPENAI_RESPONSES",
                "identifier": "resp-vendor",
                "baseUrl": format!("{base_url}/v1"),
                "apiKey": "sk-resp",
                "models": [{
                    "id": "gpt-5.6-sol",
                    "name": "GPT-5.6 Sol",
                    "enabled": true,
                    "openaiResponses": {
                        "tools": true,
                        "encryptedReasoning": true,
                        "promptCacheKey": true,
                        "stream": { "defaultValue": true },
                        "store": { "defaultValue": false },
                        "reasoningEffort": {
                            "values": ["OPENAI_REASONING_EFFORT_XHIGH"],
                        },
                        "reasoningSummary": {
                            "values": ["OPENAI_REASONING_SUMMARY_AUTO"],
                            "defaultValue": "OPENAI_REASONING_SUMMARY_AUTO",
                        },
                        "serviceTier": {
                            "values": ["OPENAI_RESPONSES_SERVICE_TIER_ULTRAFAST"],
                        },
                        "webSearch": {
                            "contextSizes": [
                                "OPENAI_SEARCH_CONTEXT_SIZE_HIGH",
                                "OPENAI_SEARCH_CONTEXT_SIZE_LOW",
                            ],
                            "defaultContextSize": "OPENAI_SEARCH_CONTEXT_SIZE_HIGH",
                        },
                        "reasoningContext": {
                            "values": ["OPENAI_REASONING_CONTEXT_CURRENT_TURN"],
                        },
                        "reasoningMode": { "values": ["OPENAI_REASONING_MODE_PRO"] },
                        "toolChoice": { "values": ["OPENAI_TOOL_CHOICE_AUTO"] },
                        "textVerbosity": { "values": ["OPENAI_VERBOSITY_HIGH"] },
                        "promptCacheRetention": {
                            "values": ["OPENAI_PROMPT_CACHE_RETENTION_IN_MEMORY"],
                        },
                    },
                }],
            }),
        )
        .await?;
    assert_eq!(created.status, 200, "{created:?}");
    let provider_id = created.body["provider"]["id"]
        .as_str()
        .ok_or("no provider id")?
        .to_owned();
    let session = engine.call(CREATE_SESSION, &json!({})).await?;
    let session_id = session.body["session"]["id"]
        .as_str()
        .ok_or("no session id")?
        .to_owned();

    let sent = engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": session_id,
                "providerId": provider_id,
                "model": "gpt-5.6-sol",
                "content": "search responses",
                "webSearchMode": "WEB_SEARCH_MODE_BUILTIN",
                "options": {
                    "openaiResponses": {
                        "stream": true,
                        "store": false,
                        "reasoningEffort": "OPENAI_REASONING_EFFORT_XHIGH",
                        "reasoningSummary": "OPENAI_REASONING_SUMMARY_AUTO",
                        "serviceTier": "OPENAI_RESPONSES_SERVICE_TIER_ULTRAFAST",
                        "reasoningContext": "OPENAI_REASONING_CONTEXT_CURRENT_TURN",
                        "reasoningMode": "OPENAI_REASONING_MODE_PRO",
                        "webSearch": { "searchContextSize": "OPENAI_SEARCH_CONTEXT_SIZE_LOW" },
                        "toolChoice": "OPENAI_TOOL_CHOICE_AUTO",
                        "textVerbosity": "OPENAI_VERBOSITY_HIGH",
                        "promptCacheRetention": "OPENAI_PROMPT_CACHE_RETENTION_IN_MEMORY",
                    },
                },
            }),
        )
        .await?;
    assert_eq!(sent.status, 200, "{sent:?}");
    let mut frames = engine
        .stream(
            WATCH_SESSION,
            &json!({ "sessionId": session_id, "afterSeq": 0 }),
        )
        .await?;
    let (events, _) = engine.finish(&mut frames).await?;
    assert!(
        labels(&events).contains(
            &"text:1:effort:xhigh summary:auto tier:ultrafast store:Some(false) inc:true ctx:current_turn mode:pro choice:auto verb:high ret:in_memory ws:low"
                .to_owned()
        ),
        "responses wire fields matched: {:?}",
        labels(&events)
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn anthropic_options_and_builtin_web_search_round_trip_through_agent_rpc()
-> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let base_url = serve(Router::new().route("/v1/messages", post(anthropic_endpoint))).await?;
    let created = engine
        .call(
            CREATE_PROVIDER,
            &json!({
                "apiFormat": "API_FORMAT_ANTHROPIC",
                "identifier": "anth-vendor",
                "baseUrl": base_url,
                "apiKey": "sk-ant",
                "models": [{
                    "id": "claude-opus-5-5",
                    "name": "Claude Opus 5.5",
                    "enabled": true,
                    "anthropic": {
                        "tools": true,
                        "stream": { "defaultValue": true },
                        "maxTokens": { "max": 128000, "defaultValue": 128000 },
                        "effort": {
                            "values": ["ANTHROPIC_EFFORT_XHIGH"],
                        },
                        "thinking": {
                            "types": ["ANTHROPIC_THINKING_TYPE_ADAPTIVE"],
                            "defaultType": "ANTHROPIC_THINKING_TYPE_ADAPTIVE",
                        },
                        "thinkingDisplay": {
                            "values": ["ANTHROPIC_THINKING_DISPLAY_SUMMARIZED"],
                            "defaultValue": "ANTHROPIC_THINKING_DISPLAY_SUMMARIZED",
                        },
                        "webSearch": { "maxUsesLimit": 5 },
                        "cacheControl": {
                            "ttls": ["ANTHROPIC_CACHE_TTL_1H"],
                        },
                        "toolChoice": { "values": ["ANTHROPIC_TOOL_CHOICE_ANY"] },
                        "serviceTier": {
                            "values": ["ANTHROPIC_SERVICE_TIER_STANDARD_ONLY"],
                        },
                        "speed": { "values": ["ANTHROPIC_SPEED_FAST"] },
                        "stopSequences": { "maxSequences": 2 },
                    },
                }],
            }),
        )
        .await?;
    assert_eq!(created.status, 200, "{created:?}");
    let provider_id = created.body["provider"]["id"]
        .as_str()
        .ok_or("no provider id")?
        .to_owned();
    let session = engine.call(CREATE_SESSION, &json!({})).await?;
    let session_id = session.body["session"]["id"]
        .as_str()
        .ok_or("no session id")?
        .to_owned();

    let sent = engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": session_id,
                "providerId": provider_id,
                "model": "claude-opus-5-5",
                "content": "search anthropic",
                "webSearchMode": "WEB_SEARCH_MODE_BUILTIN",
                "options": {
                    "anthropic": {
                        "stream": true,
                        "maxTokens": 64000,
                        "effort": "ANTHROPIC_EFFORT_XHIGH",
                        "thinking": "ANTHROPIC_THINKING_TYPE_ADAPTIVE",
                        "thinkingDisplay": "ANTHROPIC_THINKING_DISPLAY_SUMMARIZED",
                        "cacheControl": { "ttl": "ANTHROPIC_CACHE_TTL_1H" },
                        "webSearch": { "maxUses": 3 },
                        "toolChoice": "ANTHROPIC_TOOL_CHOICE_ANY",
                        "serviceTier": "ANTHROPIC_SERVICE_TIER_STANDARD_ONLY",
                        "speed": "ANTHROPIC_SPEED_FAST",
                        "stopSequences": ["END"],
                    },
                },
            }),
        )
        .await?;
    assert_eq!(sent.status, 200, "{sent:?}");
    let mut frames = engine
        .stream(
            WATCH_SESSION,
            &json!({ "sessionId": session_id, "afterSeq": 0 }),
        )
        .await?;
    let (events, _) = engine.finish(&mut frames).await?;
    assert!(
        labels(&events).contains(
            &"text:1:effort:xhigh think:adaptive/summarized ttl:1h ws:true uses:3 choice:any tier:standard_only speed:fast stop:[\"END\"]"
                .to_owned()
        ),
        "anthropic wire fields matched: {:?}",
        labels(&events)
    );
    engine.close().await;
    Ok(())
}

async fn gemini_generate_endpoint(axum::Json(request): axum::Json<Value>) -> Response {
    let level = request["generationConfig"]["thinkingConfig"]["thinkingLevel"]
        .as_str()
        .unwrap_or_default();
    let inc_thoughts = request["generationConfig"]["thinkingConfig"]["includeThoughts"]
        .as_bool()
        .unwrap_or(false);
    let tier = request["serviceTier"].as_str().unwrap_or_default();
    let store = request["store"].as_bool();
    let server_inv = request["toolConfig"]["includeServerSideToolInvocations"]
        .as_bool()
        .unwrap_or(false);
    let tools = request["tools"].as_array().cloned().unwrap_or_default();
    let has_gsearch = tools.iter().any(|t| t.get("googleSearch").is_some());
    let has_url_ctx = tools.iter().any(|t| t.get("urlContext").is_some());
    let has_local_fetch = tools
        .iter()
        .filter_map(|t| t["functionDeclarations"].as_array())
        .flatten()
        .any(|f| f["name"] == "web_fetch");
    let fc = request["toolConfig"]["functionCallingConfig"]["mode"]
        .as_str()
        .unwrap_or_default();
    let media = request["generationConfig"]["mediaResolution"]
        .as_str()
        .unwrap_or_default();
    let stop = &request["generationConfig"]["stopSequences"];
    let text = format!(
        "level:{level} thoughts:{inc_thoughts} tier:{tier} store:{store:?} inv:{server_inv} gs:{has_gsearch} url:{has_url_ctx} lfetch:{has_local_fetch} fc:{fc} media:{media} stop:{stop}"
    );
    axum::Json(json!({
        "candidates": [{
            "content": {
                "role": "model",
                "parts": [{ "text": text }],
            },
            "finishReason": "STOP",
            "groundingMetadata": {
                "webSearchQueries": ["gemini 4 carbon"],
                "groundingChunks": [{
                    "web": {
                        "uri": "https://aistudio.google.com/docs/models/gemini-4-carbon",
                        "title": "Gemini 4 Carbon",
                    },
                }],
            },
        }],
        "usageMetadata": { "promptTokenCount": 30, "candidatesTokenCount": 12 },
    }))
    .into_response()
}

#[tokio::test]
async fn gemini_options_builtin_web_tools_and_non_streaming_round_trip_through_agent_rpc()
-> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let base_url = serve(Router::new().route(
        "/v1beta/models/gemini-4-carbon:generateContent",
        post(gemini_generate_endpoint),
    ))
    .await?;
    let created = engine
        .call(
            CREATE_PROVIDER,
            &json!({
                "apiFormat": "API_FORMAT_GEMINI",
                "identifier": "gem-vendor",
                "baseUrl": base_url,
                "apiKey": "goog-key",
                "models": [{
                    "id": "gemini-4-carbon",
                    "name": "Gemini 4 Carbon",
                    "enabled": true,
                    "gemini": {
                        "tools": true,
                        "googleSearch": true,
                        "urlContext": true,
                        "stream": { "defaultValue": true },
                        "store": { "defaultValue": false },
                        "thinkingLevel": {
                            "values": ["GEMINI_THINKING_LEVEL_HIGH"],
                        },
                        "includeThoughts": { "defaultValue": true },
                        "serviceTier": {
                            "values": ["GEMINI_SERVICE_TIER_PRIORITY"],
                        },
                        "maxOutputTokens": { "max": 65536, "defaultValue": 65536 },
                        "functionCallingMode": {
                            "values": ["GEMINI_FUNCTION_CALLING_MODE_VALIDATED"],
                        },
                        "mediaResolution": { "values": ["GEMINI_MEDIA_RESOLUTION_LOW"] },
                        "stopSequences": { "maxSequences": 2 },
                    },
                }],
            }),
        )
        .await?;
    assert_eq!(created.status, 200, "{created:?}");
    let provider_id = created.body["provider"]["id"]
        .as_str()
        .ok_or("no provider id")?
        .to_owned();
    let session = engine.call(CREATE_SESSION, &json!({})).await?;
    let session_id = session.body["session"]["id"]
        .as_str()
        .ok_or("no session id")?
        .to_owned();

    let sent = engine
        .call(
            SEND_INPUT,
            &json!({
                "sessionId": session_id,
                "providerId": provider_id,
                "model": "gemini-4-carbon",
                "content": "search gemini 4 carbon",
                "webSearchMode": "WEB_SEARCH_MODE_BUILTIN",
                "options": {
                    "gemini": {
                        "stream": false,
                        "store": false,
                        "thinkingLevel": "GEMINI_THINKING_LEVEL_HIGH",
                        "includeThoughts": true,
                        "serviceTier": "GEMINI_SERVICE_TIER_PRIORITY",
                        "functionCallingMode": "GEMINI_FUNCTION_CALLING_MODE_VALIDATED",
                        "mediaResolution": "GEMINI_MEDIA_RESOLUTION_LOW",
                        "stopSequences": ["END"],
                    },
                },
            }),
        )
        .await?;
    assert_eq!(sent.status, 200, "{sent:?}");
    let mut frames = engine
        .stream(
            WATCH_SESSION,
            &json!({ "sessionId": session_id, "afterSeq": 0 }),
        )
        .await?;
    let (events, _) = engine.finish(&mut frames).await?;
    assert!(
        labels(&events).contains(
            &"text:0:level:HIGH thoughts:true tier:priority store:Some(false) inv:true gs:true url:true lfetch:false fc:VALIDATED media:MEDIA_RESOLUTION_LOW stop:[\"END\"]"
                .to_owned()
        ),
        "gemini wire fields matched: {:?}",
        labels(&events)
    );
    assert!(
        events
            .iter()
            .any(|ev| ev["event"].get("webSearchFinished").is_some()),
        "webSearchFinished event emitted: {events:?}"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn off_and_tool_web_search_modes_skip_builtin_web_tools() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let base_url = serve(Router::new().route(
        "/v1beta/models/gemini-4-carbon:generateContent",
        post(gemini_generate_endpoint),
    ))
    .await?;
    let created = engine
        .call(
            CREATE_PROVIDER,
            &json!({
                "apiFormat": "API_FORMAT_GEMINI",
                "identifier": "gem-modes",
                "baseUrl": base_url,
                "apiKey": "goog-key",
                "models": [{
                    "id": "gemini-4-carbon",
                    "name": "Gemini 4 Carbon",
                    "enabled": true,
                    "gemini": {
                        "tools": true,
                        "googleSearch": true,
                        "urlContext": true,
                        "thinkingLevel": {
                            "values": ["GEMINI_THINKING_LEVEL_LOW", "GEMINI_THINKING_LEVEL_HIGH"],
                            "defaultValue": "GEMINI_THINKING_LEVEL_LOW",
                        },
                    },
                }],
            }),
        )
        .await?;
    assert_eq!(created.status, 200, "{created:?}");
    let provider_id = created.body["provider"]["id"]
        .as_str()
        .ok_or("no provider id")?
        .to_owned();

    let mut texts = Vec::new();
    for mode in ["WEB_SEARCH_MODE_OFF", "WEB_SEARCH_MODE_TOOL"] {
        let session = engine.call(CREATE_SESSION, &json!({})).await?;
        let session_id = session.body["session"]["id"]
            .as_str()
            .ok_or("no session id")?
            .to_owned();
        let sent = engine
            .call(
                SEND_INPUT,
                &json!({
                    "sessionId": session_id,
                    "providerId": provider_id,
                    "model": "gemini-4-carbon",
                    "content": "look it up",
                    "webSearchMode": mode,
                    "options": {},
                }),
            )
            .await?;
        assert_eq!(sent.status, 200, "{sent:?}");
        let mut frames = engine
            .stream(
                WATCH_SESSION,
                &json!({ "sessionId": session_id, "afterSeq": 0 }),
            )
            .await?;
        let (events, _) = engine.finish(&mut frames).await?;
        texts.extend(
            labels(&events)
                .into_iter()
                .filter(|label| label.starts_with("text:")),
        );
    }
    assert_eq!(
        texts,
        [
            "text:0:level:LOW thoughts:false tier: store:None inv:false gs:false url:false lfetch:false fc: media: stop:null",
            "text:0:level:LOW thoughts:false tier: store:None inv:false gs:false url:false lfetch:true fc: media: stop:null",
        ]
    );
    engine.close().await;
    Ok(())
}
