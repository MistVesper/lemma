//! `AgentService` over Connect on an engine: turns against an OpenAI-compatible vendor served on the loopback
//! interface, their event streams, workspace tools, and the messages they persist.

use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::PathBuf;

use axum::body::Body;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use futures::{StreamExt, stream};
use lemma_proto::lemma::v1::ErrorReason;
use serde_json::{Value, json};

use crate::common::{DataDir, Frame, Frames, TestEngine, assert_reason, assert_stream_reason, serve};

const SEND: &str = "/lemma.v1.AgentService/SendMessage";
const ABORT: &str = "/lemma.v1.AgentService/AbortMessage";
const RESUME: &str = "/lemma.v1.AgentService/ResumeStream";
const CREATE_PROVIDER: &str = "/lemma.v1.ProviderService/CreateCustomProvider";
const UPDATE_PROVIDER: &str = "/lemma.v1.ProviderService/UpdateCustomProvider";
const CREATE_SESSION: &str = "/lemma.v1.SessionService/CreateSession";
const LIST_SESSIONS: &str = "/lemma.v1.SessionService/ListSessions";
const DELETE_SESSION: &str = "/lemma.v1.SessionService/DeleteSession";
const MESSAGES: &str = "/lemma.v1.SessionService/ListMessages";
const SET_LEAF: &str = "/lemma.v1.SessionService/SetSessionLeaf";
const SET_LABEL: &str = "/lemma.v1.SessionService/SetMessageLabel";
#[cfg(windows)]
const WAIT_FOR_GO: &str = "for /L %i in (1,1,60) do @if not exist go ping -n 2 127.0.0.1 >nul";
#[cfg(not(windows))]
const WAIT_FOR_GO: &str = "i=0; while [ ! -e go ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done";

/// The vendor's chat completions; the model name selects the answer.
async fn completions(Json(request): Json<Value>) -> Response {
    let messages = request["messages"].as_array().cloned().unwrap_or_default();
    match request["model"].as_str().unwrap_or_default() {
        "answer" => sse(&[
            delta(&json!({ "reasoning_content": "thinking it over" })),
            delta(&json!({ "content": "pong" })),
            finish("stop"),
        ]),
        "tools" if messages.iter().any(|m| m["role"] == "tool") => {
            sse(&[delta(&json!({ "content": "saved" })), finish("stop")])
        }
        "tools" => sse(&[
            delta(&json!({ "reasoning_content": "use tools" })),
            tool_call(0, "c1", "write_file", &json!({ "content": "hi", "path": "notes.txt" })),
            tool_call(1, "c2", "read_file", &json!({ "path": "missing.txt" })),
            tool_call(2, "c3", "fly", &json!({})),
            finish("tool_calls"),
        ]),
        "wait" => sse(&[tool_call(0, "w1", "bash", &json!({ "command": WAIT_FOR_GO })), finish("tool_calls")]),
        "plain" => {
            let tool_history = messages.iter().any(|m| m["role"] == "tool" || m.get("tool_calls").is_some());
            let seen = format!("tools:{} history:{tool_history}", request.get("tools").is_some());
            sse(&[delta(&json!({ "content": seen })), finish("stop")])
        }
        "prompt" => sse(&[delta(&json!({ "content": messages[0]["content"] })), finish("stop")]),
        "hang" => {
            let first = Ok::<_, io::Error>(format!("data: {}\n\n", delta(&json!({ "content": "partial" }))));
            Body::from_stream(stream::iter([first]).chain(stream::pending())).into_response()
        }
        _ => (StatusCode::INTERNAL_SERVER_ERROR, "boom").into_response(),
    }
}

fn sse(chunks: &[Value]) -> Response {
    let mut body: String = chunks.iter().map(|chunk| format!("data: {chunk}\n\n")).collect();
    body.push_str("data: [DONE]\n\n");
    body.into_response()
}

fn delta(delta: &Value) -> Value {
    json!({ "choices": [{ "delta": delta }] })
}

fn finish(reason: &str) -> Value {
    json!({ "choices": [{ "delta": {}, "finish_reason": reason }] })
}

fn tool_call(index: usize, id: &str, name: &str, arguments: &Value) -> Value {
    let function = json!({ "name": name, "arguments": arguments.to_string() });
    delta(&json!({ "tool_calls": [{ "index": index, "id": id, "function": function }] }))
}

/// An engine with the vendor as its provider and one session.
struct Setup {
    engine: TestEngine,
    provider_id: String,
    session_id: String,
}

impl Setup {
    async fn new() -> Result<Self, Box<dyn Error>> {
        let engine = TestEngine::open().await?;
        let base_url = serve(Router::new().route("/v1/chat/completions", post(completions))).await?;
        let vendor = json!({ "apiFormat": "API_FORMAT_OPENAI", "identifier": "vendor", "baseUrl": format!("{base_url}/v1"), "apiKey": "sk-1" });
        let provider_id = id(&engine.call(CREATE_PROVIDER, &vendor).await?.body["provider"])?;
        let session_id = id(&engine.call(CREATE_SESSION, &json!({})).await?.body["session"])?;
        Ok(Self { engine, provider_id, session_id })
    }

    /// A `SendMessage` request asking `model` to answer "hi" in the session.
    fn turn(&self, model: &str) -> Value {
        json!({ "sessionId": self.session_id, "providerId": self.provider_id, "model": model, "content": "hi" })
    }

    async fn send(&self, model: &str) -> Result<Frames, Box<dyn Error>> {
        self.engine.stream(SEND, &self.turn(model)).await
    }

    /// Streams `body` to `path` and reads the stream to its end.
    async fn run(&self, path: &str, body: &Value) -> Result<(Vec<Value>, Value), Box<dyn Error>> {
        let mut frames = self.engine.stream(path, body).await?;
        self.engine.finish(&mut frames).await
    }

    async fn tree(&self) -> Result<Value, Box<dyn Error>> {
        Ok(self.engine.call(MESSAGES, &json!({ "sessionId": self.session_id })).await?.body)
    }

    async fn until_tool_started(&self, frames: &mut Frames) -> Result<Vec<Value>, Box<dyn Error>> {
        let mut seen: Vec<Value> = Vec::new();
        while !seen.last().is_some_and(|event| event["event"].get("toolCallStarted").is_some()) {
            match self.engine.next_frame(frames).await? {
                Some(Frame::Message(event)) => seen.push(event),
                other => return Err(format!("turn ended before the tool ran: {other:?}").into()),
            }
        }
        Ok(seen)
    }

    fn workspace(&self) -> PathBuf {
        self.engine.data_dir().join("workspaces").join(&self.session_id)
    }

    /// Lets the command of the `wait` model finish.
    fn release_tool(&self) -> io::Result<()> {
        fs::write(self.workspace().join("go"), "")
    }
}

fn id(entity: &Value) -> Result<String, Box<dyn Error>> {
    Ok(entity["id"].as_str().ok_or_else(|| format!("no id in {entity}"))?.to_owned())
}

fn label(event: &Value) -> String {
    let event = &event["event"];
    if let Some(text) = event["delta"]["text"]["content"].as_str() {
        return format!("text:{text}");
    }
    if let Some(thinking) = event["delta"]["thinking"]["content"].as_str() {
        return format!("thinking:{thinking}");
    }
    if let Some(call) = event.get("toolCallStarted") {
        return format!("toolCallStarted:{}:{}", call["name"], call["arguments"]);
    }
    if let Some(call) = event.get("toolCallFinished") {
        return format!("toolCallFinished:{}:{}", call["callId"], call["isError"].as_bool().unwrap_or(false));
    }
    if let Some(error) = event.get("error") {
        return format!("error:{}", error["message"].as_str().unwrap_or_default());
    }
    let kind = ["started", "turnStarted", "done", "aborted"].into_iter().find(|kind| event.get(*kind).is_some());
    kind.unwrap_or("unknown").to_owned()
}

fn labels(events: &[Value]) -> Vec<String> {
    events.iter().map(label).collect()
}

#[tokio::test]
async fn a_turn_streams_thinking_and_text_and_persists_the_answer() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;

    let (events, end) = setup.run(SEND, &setup.turn("answer")).await?;
    let tree = setup.tree().await?;

    assert_eq!(labels(&events), ["started", "turnStarted", "thinking:thinking it over", "text:pong", "done"]);
    assert!(events.iter().all(|e| e["event"]["occurredAt"].is_string()), "every event carries its time: {events:?}");
    let (started, turn_started) = (&events[0]["event"]["started"], &events[1]["event"]["turnStarted"]);
    assert!(started.get("parentId").is_none(), "a root user message has no parent: {started}");
    assert_eq!(turn_started["parentId"], started["messageId"], "the answer continues the user message");
    assert_eq!(end, json!({}), "clean end of stream");
    let (user, answer) = (&tree["messages"][0], &tree["messages"][1]);
    assert_eq!(user["content"], "hi", "user message");
    assert_eq!(
        (&answer["content"], &answer["thinking"], &answer["model"], &answer["providerId"], &answer["status"]),
        (
            &json!("pong"),
            &json!("thinking it over"),
            &json!("answer"),
            &json!(setup.provider_id),
            &json!("MESSAGE_STATUS_DONE")
        ),
        "persisted answer"
    );
    assert!(answer["thinkingStartedAt"].is_string() && answer["thinkingFinishedAt"].is_string(), "{answer}");
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn tool_calls_run_in_the_session_workspace_and_chain_their_results() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;

    let (events, _) = setup.run(SEND, &setup.turn("tools")).await?;
    let tree = setup.tree().await?;
    let messages = tree["messages"].as_array().ok_or("no messages")?;

    assert_eq!(
        labels(&events),
        [
            "started",
            "turnStarted",
            "thinking:use tools",
            r#"toolCallStarted:"write_file":"{\"content\":\"hi\",\"path\":\"notes.txt\"}""#,
            "toolCallFinished:\"c1\":false",
            r#"toolCallStarted:"read_file":"{\"path\":\"missing.txt\"}""#,
            "toolCallFinished:\"c2\":true",
            r#"toolCallStarted:"fly":"{}""#,
            "toolCallFinished:\"c3\":true",
            "turnStarted",
            "text:saved",
            "done",
        ]
    );
    assert_eq!(fs::read_to_string(setup.workspace().join("notes.txt"))?, "hi", "file written by the tool");
    let ids: Vec<&Value> = messages.iter().map(|m| &m["id"]).collect();
    let parents: Vec<&Value> = messages.iter().map(|m| &m["parentId"]).collect();
    assert_eq!(parents, [&Value::Null, ids[0], ids[1], ids[2], ids[3], ids[4]], "each message continues the last");
    assert_eq!(&tree["leafId"], ids[5], "the final answer is the leaf");
    assert!(messages.iter().all(|m| m["status"] == "MESSAGE_STATUS_DONE"), "{messages:?}");
    let results: Vec<_> =
        messages[2..5].iter().map(|m| (&m["toolResult"]["toolCallId"], &m["toolResult"]["isError"])).collect();
    assert_eq!(results, [(&json!("c1"), &Value::Null), (&json!("c2"), &json!(true)), (&json!("c3"), &json!(true))]);
    let calls = messages[1]["toolCalls"].as_array().ok_or("no tool calls")?;
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert!(
        calls.iter().all(|c| c["startedAt"].is_string() && c["finishedAt"].is_string()),
        "tool call timing: {calls:?}"
    );
    assert_eq!(calls[0]["arguments"], r#"{"content":"hi","path":"notes.txt"}"#, "arguments");
    assert!(messages[1]["thinkingFinishedAt"].is_string(), "thinking ends as the tools start: {}", messages[1]);
    assert_eq!(messages[5]["content"], "saved", "final answer");
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_failing_model_ends_the_turn_with_its_error() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;

    let (events, _) = setup.run(SEND, &setup.turn("fail")).await?;
    let tree = setup.tree().await?;

    assert_eq!(labels(&events), ["started", "turnStarted", "error:upstream 500: boom"]);
    let answer = &tree["messages"][1];
    assert_eq!(
        (&answer["status"], &answer["error"]),
        (&json!("MESSAGE_STATUS_ERROR"), &json!("upstream 500: boom")),
        "settled placeholder"
    );
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_running_turn_resumes_from_an_offset_and_aborts() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;
    let mut frames = setup.send("hang").await?;
    let mut seen = Vec::new();
    while seen.len() < 3 {
        match setup.engine.next_frame(&mut frames).await? {
            Some(Frame::Message(event)) => seen.push(event),
            other => return Err(format!("turn ended early: {other:?}").into()),
        }
    }
    let message_id = seen[0]["event"]["started"]["messageId"].clone();

    let streaming = setup.tree().await?;
    let sessions = setup.engine.call(LIST_SESSIONS, &json!({})).await?;
    let busy_leaf = setup.engine.call(SET_LEAF, &json!({ "sessionId": setup.session_id })).await?;
    let (_, busy_end) = setup.run(SEND, &setup.turn("answer")).await?;
    let mut resumed = setup.engine.stream(RESUME, &json!({ "messageId": message_id, "offset": 1 })).await?;
    let aborted = setup.engine.call(ABORT, &json!({ "messageId": message_id })).await?;
    let (rest, end) = setup.engine.finish(&mut frames).await?;
    let (replayed, resumed_end) = setup.engine.finish(&mut resumed).await?;
    let after = setup.tree().await?;
    let (_, ended_end) = setup.run(RESUME, &json!({ "messageId": message_id })).await?;

    assert_eq!(labels(&seen), ["started", "turnStarted", "text:partial"], "first events");
    assert_eq!(streaming["messages"][1]["status"], "MESSAGE_STATUS_STREAMING", "placeholder while streaming");
    assert_eq!(streaming["activeMessageId"], message_id, "ListMessages reports the running turn");
    assert_eq!(sessions.body["sessions"][0]["activeMessageId"], message_id, "ListSessions reports the running turn");
    assert_reason(&busy_leaf, ErrorReason::SessionBusy);
    assert_stream_reason(&busy_end, ErrorReason::SessionBusy);
    assert_eq!(aborted.status, 200, "{aborted:?}");
    assert_eq!(labels(&rest), ["aborted"], "events after the abort");
    assert_eq!(end, json!({}), "clean end of stream");
    assert_eq!(labels(&replayed), ["turnStarted", "text:partial", "aborted"], "resumed from offset 1");
    assert_eq!(resumed_end, json!({}), "clean end of the resumed stream");
    let answer = &after["messages"][1];
    assert_eq!((&answer["status"], &answer["content"]), (&json!("MESSAGE_STATUS_ABORTED"), &json!("partial")));
    assert_eq!(after["leafId"], answer["id"], "the aborted answer is the leaf");
    assert!(after.get("activeMessageId").is_none(), "the session is free once the turn ends: {after}");
    assert_stream_reason(&ended_end, ErrorReason::TurnNotRunning);
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn aborting_while_a_tool_runs_keeps_its_result_and_calls_the_model_no_more() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;
    let mut frames = setup.send("wait").await?;
    let seen = setup.until_tool_started(&mut frames).await?;
    let message_id = seen[0]["event"]["started"]["messageId"].clone();

    let aborted = setup.engine.call(ABORT, &json!({ "messageId": message_id })).await?;
    setup.release_tool()?;
    let (rest, end) = setup.engine.finish(&mut frames).await?;
    let tree = setup.tree().await?;

    assert_eq!(aborted.status, 200, "{aborted:?}");
    assert_eq!(labels(&rest), [r#"toolCallFinished:"w1":false"#, "aborted"], "events after the abort");
    assert_eq!(end, json!({}), "clean end of stream");
    let roles: Vec<&Value> = tree["messages"].as_array().ok_or("no messages")?.iter().map(|m| &m["role"]).collect();
    assert_eq!(roles, ["user", "assistant", "tool"], "no model call after the abort");
    assert_eq!(tree["messages"][2]["toolResult"]["toolCallId"], "w1", "the tool call keeps its result");
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_model_without_tool_calling_sees_no_tools_and_no_earlier_tool_calls() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;
    setup.run(SEND, &setup.turn("tools")).await?;
    let models = json!({ "models": [{ "id": "plain", "toolCalling": false }] });
    let updated = setup.engine.call(UPDATE_PROVIDER, &json!({ "id": setup.provider_id, "models": models })).await?;

    let (events, _) = setup.run(SEND, &setup.turn("plain")).await?;

    assert_eq!(updated.status, 200, "{updated:?}");
    assert!(labels(&events).contains(&"text:tools:false history:false".to_owned()), "{:?}", labels(&events));
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_bound_session_runs_in_its_directory_until_the_directory_is_gone() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    let session = setup.engine.call(CREATE_SESSION, &json!({ "directory": dir.0 })).await?;
    setup.session_id = id(&session.body["session"])?;
    let directory = session.body["session"]["directory"].as_str().ok_or("no directory")?.to_owned();

    let (prompt, _) = setup.run(SEND, &setup.turn("prompt")).await?;
    setup.run(SEND, &setup.turn("tools")).await?;
    let written = fs::read_to_string(dir.0.join("notes.txt"))?;
    drop(dir);
    let (gone, gone_end) = setup.run(SEND, &setup.turn("answer")).await?;

    let prompt = labels(&prompt).into_iter().find_map(|label| label.strip_prefix("text:").map(str::to_owned));
    let prompt = prompt.unwrap_or_default();
    assert!(prompt.contains(&directory) && prompt.contains(env::consts::OS), "system prompt: {prompt}");
    assert_eq!(written, "hi", "tools run in the bound directory");
    assert!(!setup.workspace().exists(), "no generated workspace");
    assert!(gone.is_empty(), "{gone:?}");
    assert_stream_reason(&gone_end, ErrorReason::DirectoryNotFound);
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_store_failure_during_a_turn_ends_it_with_an_error_event() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;
    let mut frames = setup.send("wait").await?;
    setup.until_tool_started(&mut frames).await?;
    let deleted = setup.engine.call(DELETE_SESSION, &json!({ "id": setup.session_id })).await?;
    setup.release_tool()?;
    let (after_delete, deleted_end) = setup.engine.finish(&mut frames).await?;

    setup.session_id = id(&setup.engine.call(CREATE_SESSION, &json!({})).await?.body["session"])?;
    let mut frames = setup.send("wait").await?;
    setup.until_tool_started(&mut frames).await?;
    setup.engine.close().await;
    setup.release_tool()?;
    let (after_close, closed_end) = setup.engine.finish(&mut frames).await?;

    assert_eq!(deleted.status, 200, "{deleted:?}");
    let last = |events: &[Value]| events.last().map(label).unwrap_or_default();
    assert!(last(&after_delete).starts_with("error:"), "deleted session: {:?}", labels(&after_delete));
    assert!(last(&after_close).starts_with("error:store error: "), "closed store: {:?}", labels(&after_close));
    assert_eq!((deleted_end, closed_end), (json!({}), json!({})), "clean ends of stream");
    Ok(())
}

#[tokio::test]
async fn invalid_requests_carry_their_reasons() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;
    let unknown = "00000000-0000-4000-8000-000000000000";
    let with = |field: &str, value: &str| {
        let mut body = setup.turn("answer");
        body[field] = json!(value);
        body
    };
    let cases = [
        (SEND, with("sessionId", "x"), ErrorReason::IdInvalid),
        (SEND, with("providerId", "x"), ErrorReason::IdInvalid),
        (SEND, with("content", " "), ErrorReason::ContentRequired),
        (SEND, with("model", " "), ErrorReason::ModelRequired),
        (SEND, with("sessionId", unknown), ErrorReason::SessionNotFound),
        (SEND, with("providerId", unknown), ErrorReason::ProviderNotFound),
        (RESUME, json!({ "messageId": "x" }), ErrorReason::IdInvalid),
        (RESUME, json!({ "messageId": unknown }), ErrorReason::TurnNotRunning),
        (SEND, with("parentId", "x"), ErrorReason::IdInvalid),
        (SEND, with("parentId", unknown), ErrorReason::MessageNotFound),
    ];

    for (path, body, reason) in cases {
        let (events, end) = setup.run(path, &body).await?;
        assert!(events.is_empty(), "{path} {body}: {events:?}");
        assert_stream_reason(&end, reason);
    }
    let (_, negative) = setup.run(RESUME, &json!({ "messageId": unknown, "offset": -1 })).await?;
    assert_eq!(negative["error"]["code"], "invalid_argument", "negative offset: {negative}");
    assert_reason(&setup.engine.call(ABORT, &json!({ "messageId": "x" })).await?, ErrorReason::IdInvalid);
    let unknown_abort = setup.engine.call(ABORT, &json!({ "messageId": unknown })).await?;
    assert_eq!(unknown_abort.status, 200, "{unknown_abort:?}");
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn turns_that_cannot_be_prepared_fail_as_internal_errors() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;
    fs::write(setup.engine.data_dir().join("workspaces"), "not a directory")?;

    let mut without_workspace = setup.send("answer").await?;
    let (_, workspace_end) = setup.engine.finish(&mut without_workspace).await?;
    setup.engine.reopen_with_secret_key("rotated").await?;
    let (_, key_end) = setup.run(SEND, &setup.turn("answer")).await?;

    assert_eq!(without_workspace.status, 200, "streaming status");
    for (case, end, prefix) in [
        ("workspace", &workspace_end, "create workspace: "),
        ("rotated key", &key_end, "provider: crypto: decrypt failed"),
    ] {
        assert_eq!(end["error"]["code"], "internal", "{case}: {end}");
        assert!(end["error"]["message"].as_str().is_some_and(|m| m.starts_with(prefix)), "{case}: {end}");
    }
    setup.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn branching_labels_and_leaf_updates_operate_on_the_message_tree() -> Result<(), Box<dyn Error>> {
    let mut setup = Setup::new().await?;
    let under = |parent_id: &str| {
        let mut body = setup.turn("answer");
        body["parentId"] = json!(parent_id);
        body
    };

    setup.run(SEND, &setup.turn("answer")).await?;
    let tree = setup.tree().await?;
    let (user_id, answer_id) = (id(&tree["messages"][0])?, id(&tree["messages"][1])?);
    assert_eq!(tree["leafId"], answer_id, "leafId after the first turn");
    assert!(tree["messages"][0].get("parentId").is_none(), "the root has no parent");
    assert_eq!(tree["messages"][1]["parentId"], user_id, "the answer continues the user message");

    let labeling = |label: &str| json!({ "sessionId": setup.session_id, "messageId": answer_id, "label": label });
    let labeled = setup.engine.call(SET_LABEL, &labeling(" main branch ")).await?;
    let labeled_tree = setup.tree().await?;
    let cleared = setup.engine.call(SET_LABEL, &labeling("   ")).await?;
    assert_eq!(labeled.body["message"]["label"], "main branch", "label trimmed and stored");
    assert_eq!(labeled_tree["messages"][1]["label"], "main branch", "ListMessages includes the label");
    assert!(cleared.body["message"].get("label").is_none(), "a blank label clears it");

    let (root, _) = setup.run(SEND, &under("")).await?;
    let (fork, _) = setup.run(SEND, &under(&answer_id)).await?;
    assert!(root[0]["event"]["started"].get("parentId").is_none(), "a root branch has no parent: {root:?}");
    assert_eq!(fork[0]["event"]["started"]["parentId"], answer_id, "a message branch continues it: {fork:?}");

    let leaf = |leaf_id: &str| json!({ "sessionId": setup.session_id, "leafId": leaf_id });
    let rewound = setup.engine.call(SET_LEAF, &leaf(&answer_id)).await?;
    assert_eq!(rewound.body["session"]["leafId"], answer_id, "SetSessionLeaf moves the leaf");
    assert_reason(&setup.engine.call(SET_LEAF, &leaf(&user_id)).await?, ErrorReason::InvalidBranchPoint);
    let (_, bad_branch) = setup.run(SEND, &under(&user_id)).await?;
    assert_stream_reason(&bad_branch, ErrorReason::InvalidBranchPoint);
    setup.engine.close().await;
    Ok(())
}
