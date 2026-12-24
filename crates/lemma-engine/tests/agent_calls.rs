//! Turns through an engine's calls and watches: streamed blocks, tools, queued inputs,
//! aborts, branches, request parameters of every API format, and the failures clients
//! receive.

mod chat;
mod common;

use std::collections::HashMap;
use std::error::Error;
use std::fs;

use chat::{Chat, events_until, remaining_events, remaining_frames, started, streaming_model};
use common::{
    DataDir, assert_internal, broken_fields, call, choice, flag, list_sessions, next_list,
    open_engine, param, rejected, text_block,
};
use lemma_core::wire::{
    AbortSessionRequest, BranchTarget, ContentBlock, CreateProviderRequest, CreateSessionRequest,
    DeleteSessionRequest, InputDelivery, InputDisposition, Message, MessageRole, MessageStatus,
    Model, Reply, Request, SendInputRequest, SessionEvent, SessionEventKind, SessionFrame,
    SetMessageLabelRequest, SetSessionDirectoriesRequest, SetSessionLeafRequest, TurnOutcome,
    UpdateProviderRequest, WatchRequest, WatchSessionRequest,
};
use lemma_core::{
    ApiFormat, Failure, FailureReason, Field, FieldRule, ModelCapabilities, ParamDomain, ParamSpec,
    ParamValue, TurnParams, WebSearchMode,
};
use lemma_store::session::{MessageStatus as StoredStatus, SessionLogWriter};
use serde_json::{Value, json};

const UNKNOWN: &str = "00000000-0000-4000-8000-000000000000";

fn label(event: &SessionEvent) -> String {
    match &event.kind {
        SessionEventKind::TurnStarted(_) => "turnStarted".to_owned(),
        SessionEventKind::StepStarted(_) => "stepStarted".to_owned(),
        SessionEventKind::TextDelta(delta) => {
            format!("text:{}:{}", delta.block_index, delta.content)
        }
        SessionEventKind::ThinkingDelta(delta) => {
            format!("thinking:{}:{}", delta.block_index, delta.content)
        }
        SessionEventKind::ToolCallStarted(call) => format!(
            "toolStarted:{}:{}:{}",
            call.block_index, call.name, call.arguments
        ),
        SessionEventKind::ToolCallUpdated(update) => format!("toolUpdated:{}", update.call_id),
        SessionEventKind::WebSearchStarted(search) => format!("searchStarted:{}", search.id),
        SessionEventKind::WebSearchFinished(search) => {
            format!("searchFinished:{}:{}", search.id, search.sources.len())
        }
        SessionEventKind::MessageSettled(message) => match &message.tool_result {
            Some(result) => format!("toolSettled:{}:{}", result.tool_call_id, result.is_error),
            None => format!("settled:{:?}", message.role),
        },
        SessionEventKind::QueueUpdated(items) => format!("queueUpdated:{}", items.len()),
        SessionEventKind::TurnDone => "turnDone".to_owned(),
        SessionEventKind::TurnAborted => "turnAborted".to_owned(),
        SessionEventKind::TurnError(failure) => format!("turnError:{:?}", failure.reason),
    }
}

fn labels(events: &[SessionEvent]) -> Vec<String> {
    events.iter().map(label).collect()
}

fn has_label(events: &[SessionEvent], wanted: &str) -> bool {
    events.iter().any(|event| label(event) == wanted)
}

fn by_role(messages: &[Message], role: MessageRole) -> Vec<&Message> {
    messages
        .iter()
        .filter(|message| message.role == role)
        .collect()
}

fn text(content: &str) -> ContentBlock {
    ContentBlock::Text(content.to_owned())
}

fn abort(session_id: &str) -> Request {
    Request::AbortSession(AbortSessionRequest {
        session_id: session_id.to_owned(),
    })
}

fn set_leaf(chat: &Chat, leaf_id: Option<&str>) -> Request {
    Request::SetSessionLeaf(SetSessionLeafRequest {
        session_id: chat.session_id.clone(),
        leaf_id: leaf_id.map(str::to_owned),
    })
}

/// Replaces the models of the chat's provider with `models`.
async fn replace_models(chat: &Chat, models: Vec<Model>) {
    call!(
        chat.engine,
        UpdateProvider(UpdateProviderRequest {
            id: chat.provider_id.clone(),
            api_format: None,
            name: None,
            base_url: None,
            api_key: None,
            enabled: None,
            api_path: None,
            models_path: None,
            models: Some(models),
        })
    );
}

fn delivered(input: SendInputRequest, delivery: InputDelivery) -> SendInputRequest {
    SendInputRequest { delivery, ..input }
}

#[tokio::test]
async fn a_turn_streams_indexed_blocks_and_stores_them_in_order() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let untouched = remaining_frames(&chat.watch(0, 0)).await;
    assert!(
        matches!(
            untouched.as_slice(),
            [SessionFrame { reset: true, last_outcome: None, events, .. }] if events.is_empty()
        ),
        "a session that never ran has nothing to replay: {untouched:?}"
    );

    let sent = chat.send(chat.input("answer", "hi")).await;
    let events = remaining_events(&chat.watch(0, 0)).await;

    assert_eq!(sent.disposition, InputDisposition::Started);
    assert_eq!(
        labels(&events),
        [
            "turnStarted",
            "settled:User",
            "stepStarted",
            "thinking:0:thinking it over",
            "text:1:pong:hi",
            "settled:Assistant",
            "turnDone"
        ]
    );
    assert_eq!(events[0].seq, 1, "a run is numbered from 1");
    assert!(events.is_sorted_by_key(|event| event.seq), "{events:?}");

    let tree = chat.tree().await;
    let [question, answer] = tree.messages.as_slice() else {
        panic!("{tree:?}");
    };
    assert_eq!(
        (&question.id, question.blocks.as_slice()),
        (&sent.message_id, [text("hi")].as_slice())
    );
    assert_eq!((&question.model, &question.provider_id), (&None, &None));
    assert_eq!(
        (&answer.model, &answer.provider_id, answer.status),
        (
            &Some("answer".to_owned()),
            &Some(chat.provider_id.clone()),
            MessageStatus::Done
        )
    );
    assert_eq!(answer.parent_id.as_ref(), Some(&question.id));
    assert_eq!(tree.leaf_id.as_ref(), Some(&answer.id));
    assert!(
        matches!(
            answer.blocks.as_slice(),
            [ContentBlock::Thinking(thinking), ContentBlock::Text(content)]
                if thinking.thinking == "thinking it over"
                    && thinking.started_at.is_some()
                    && thinking.finished_at >= thinking.started_at
                    && content == "pong:hi"
        ),
        "{answer:?}"
    );
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn the_session_list_reports_running_turns_and_their_outcome() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let list = started(chat.engine.watch(WatchRequest::WatchSessions));
    let first = next_list(&list).await;
    assert!(first.reset && first.deleted.is_empty(), "{first:?}");
    let ids: Vec<_> = first.sessions.iter().map(|session| &session.id).collect();
    assert_eq!(ids, [&chat.session_id]);

    let sent = chat.send(chat.input("hang", "hi")).await;
    let running = next_list(&list).await;
    assert!(!running.reset, "{running:?}");
    let session = &running.sessions[0];
    assert_eq!(session.active_message_id.as_ref(), Some(&sent.message_id));
    assert_eq!(session.leaf_id.as_ref(), Some(&sent.message_id));
    assert_eq!(session.last_run, None);

    let abort = AbortSessionRequest {
        session_id: chat.session_id.clone(),
    };
    chat.engine.call(Request::AbortSession(abort)).await.ok();
    let ended = next_list(&list).await;
    let session = &ended.sessions[0];
    assert_eq!(session.active_message_id, None);
    assert_ne!(session.leaf_id.as_ref(), Some(&sent.message_id));
    let last_run = session.last_run.as_ref();
    assert!(
        last_run.is_some_and(|run| run.outcome == TurnOutcome::Aborted && run.ended_at > 0),
        "{last_run:?}"
    );

    chat.engine.close().await;
    assert_eq!(list.next().await, None, "closing ends the watch");
    Ok(())
}

#[tokio::test]
async fn tool_calls_store_ordered_blocks_and_tool_messages() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;

    let events = chat.run("tools").await;

    assert_eq!(
        labels(&events),
        [
            "turnStarted",
            "settled:User",
            "stepStarted",
            "thinking:0:use tools",
            "text:1:working",
            "settled:Assistant",
            r#"toolStarted:2:write_file:{"content":"hi","path":"notes.txt"}"#,
            "toolSettled:c1:false",
            r#"toolStarted:3:read_file:{"path":"missing.txt"}"#,
            "toolSettled:c2:true",
            "toolStarted:4:fly:{}",
            "toolSettled:c3:true",
            "stepStarted",
            "text:0:saved",
            "settled:Assistant",
            "turnDone",
        ]
    );
    assert_eq!(
        fs::read_to_string(chat.workspace().join("notes.txt"))?,
        "hi"
    );
    let tree = chat.tree().await;
    let tools = by_role(&tree.messages, MessageRole::Tool);
    let results: Vec<_> = tools
        .iter()
        .filter_map(|message| message.tool_result.as_ref())
        .collect();
    assert_eq!((tools.len(), results.len()), (3, 3), "{tools:?}");
    assert_eq!(tools[0].blocks, [text("wrote 2 bytes to notes.txt")]);
    let details: Value = serde_json::from_str(results[0].details.as_deref().unwrap_or_default())?;
    assert_eq!(details, json!({ "path": "notes.txt", "bytes": 2 }));
    assert_eq!(results[2].details, None, "an unknown tool has no details");
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_failing_model_ends_the_turn_with_its_failure() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;

    chat.send(chat.input("fail", "hi")).await;
    let frames = remaining_frames(&chat.watch(0, 0)).await;

    let events: Vec<_> = frames
        .iter()
        .flat_map(|frame| frame.events.clone())
        .collect();
    assert_eq!(
        labels(&events),
        [
            "turnStarted",
            "settled:User",
            "stepStarted",
            "settled:Assistant",
            "turnError:ProviderFailure"
        ]
    );
    let tree = chat.tree().await;
    let [reply] = by_role(&tree.messages, MessageRole::Assistant)[..] else {
        panic!("{tree:?}");
    };
    let Some(failure) = &reply.failure else {
        panic!("{reply:?}");
    };
    assert_eq!(reply.status, MessageStatus::Error);
    assert!(failure.detail.contains("boom"), "{failure:?}");
    assert_eq!(
        events.last().map(|event| &event.kind),
        Some(&SessionEventKind::TurnError(failure.clone()))
    );
    assert_eq!(
        frames.last().and_then(|frame| frame.last_outcome.as_ref()),
        Some(&TurnOutcome::Error(failure.clone()))
    );
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_watch_resumes_after_its_cursor_while_inputs_queue_and_the_run_aborts()
-> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let started = chat.send(chat.input("hang", "hi")).await;
    let watch = chat.watch(0, 0);
    let seen = events_until(&watch, |event| label(event) == "text:0:partial").await;
    let epoch = chat::next_frame(&chat.watch(0, 0))
        .await
        .map_or(0, |frame| frame.epoch);
    assert!((1..1 << 53).contains(&epoch), "epoch {epoch}");
    let step = seen
        .iter()
        .find(|event| label(event) == "stepStarted")
        .map_or(0, |event| event.seq);

    let streaming = chat.tree().await;
    assert_eq!(
        streaming.active_message_id.as_ref(),
        Some(&started.message_id)
    );
    assert!(by_role(&streaming.messages, MessageRole::Assistant).is_empty());
    let sessions = list_sessions(&chat.engine).await;
    assert_eq!(sessions[0].active_message_id, Some(started.message_id));

    let from_root = SendInputRequest {
        branch: BranchTarget::Root,
        ..delivered(chat.input("answer", "branched"), InputDelivery::Steer)
    };
    for request in [
        set_leaf(&chat, None),
        Request::SendInput(chat.input("answer", "conflict")),
        Request::SendInput(from_root),
    ] {
        assert_eq!(
            chat.engine.call(request).await,
            Err(rejected(FailureReason::SessionBusy))
        );
    }
    let follow = delivered(chat.input("answer", "follow"), InputDelivery::FollowUp);
    let steer = delivered(chat.input("answer", "steer"), InputDelivery::Steer);
    assert_eq!(
        chat.send(follow).await.disposition,
        InputDisposition::QueuedFollowUp
    );
    assert_eq!(
        chat.send(steer).await.disposition,
        InputDisposition::QueuedSteer
    );

    let resumed = chat.watch(step, epoch);
    assert_eq!(
        chat.engine.call(abort(&chat.session_id)).await,
        Ok(Reply::AbortSession)
    );
    let ending = [
        "queueUpdated:1",
        "queueUpdated:2",
        "queueUpdated:0",
        "settled:Assistant",
        "turnAborted",
    ];
    assert_eq!(labels(&remaining_events(&watch).await), ending);
    let replayed = remaining_events(&resumed).await;
    assert_eq!(
        labels(&replayed),
        [&["text:0:partial"], ending.as_slice()].concat(),
        "only events after the cursor"
    );
    assert_eq!(replayed[0].seq, step + 1);
    let tree = chat.tree().await;
    let [reply] = by_role(&tree.messages, MessageRole::Assistant)[..] else {
        panic!("{tree:?}");
    };
    assert_eq!(reply.status, MessageStatus::Aborted);
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn the_directories_of_a_session_change_only_between_runs() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let bound = DataDir::new();
    fs::create_dir_all(&bound.0)?;
    let change = Request::SetSessionDirectories(SetSessionDirectoriesRequest {
        session_id: chat.session_id.clone(),
        directories: vec![bound.0.display().to_string()],
    });
    chat.send(chat.input("hang", "hi")).await;
    let watch = chat.watch(0, 0);

    let during = chat.engine.call(change.clone()).await;
    assert_eq!(during, Err(rejected(FailureReason::SessionBusy)));
    assert!(
        list_sessions(&chat.engine).await[0].directories.is_empty(),
        "a refused change leaves the session as it is"
    );

    chat.engine.call(abort(&chat.session_id)).await.ok();
    remaining_events(&watch).await;
    let after = chat.engine.call(change).await;
    assert!(
        matches!(&after, Ok(Reply::SetSessionDirectories(session)) if session.directories.len() == 1),
        "{after:?}"
    );
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_cursor_of_another_epoch_resets_the_client() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    chat.send(chat.input("hang", "hi")).await;
    let watch = chat.watch(0, 0);
    events_until(&watch, |event| label(event) == "text:0:partial").await;
    chat.engine.call(abort(&chat.session_id)).await.ok();
    remaining_events(&watch).await;

    let frames = remaining_frames(&chat.watch(1, 999_999)).await;

    assert!(
        matches!(
            frames.as_slice(),
            [SessionFrame { reset: true, events, last_outcome: Some(TurnOutcome::Aborted), .. }]
                if events.is_empty()
        ),
        "{frames:?}"
    );
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_steer_skips_the_remaining_tools_and_a_follow_up_runs_after_the_turn()
-> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    chat.send(chat.input("wait", "run wait")).await;
    let watch = chat.watch(0, 0);
    events_until(&watch, |event| label(event) == "toolUpdated:w1").await;

    let steer = delivered(chat.input("wait", "steered"), InputDelivery::Steer);
    let follow = delivered(chat.input("answer", "followed"), InputDelivery::FollowUp);
    chat.send(steer).await;
    chat.send(follow).await;
    chat.release_tool()?;

    let rest = remaining_events(&watch).await;
    for wanted in [
        "toolSettled:w2:true",
        "text:0:after-wait:steered",
        "text:1:pong:followed",
    ] {
        assert!(has_label(&rest, wanted), "{wanted} in {:?}", labels(&rest));
    }
    assert!(!chat.workspace().join("skipped.txt").exists());
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_follow_up_on_an_idle_session_starts_and_the_next_one_waits_for_it()
-> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let first = delivered(chat.input("wait", "hi"), InputDelivery::FollowUp);
    assert_eq!(
        chat.send(first).await.disposition,
        InputDisposition::Started
    );
    let watch = chat.watch(0, 0);
    events_until(&watch, |event| label(event).starts_with("toolStarted")).await;

    let second = delivered(chat.input("answer", "after"), InputDelivery::FollowUp);
    let queued = chat.send(second).await;
    chat.release_tool()?;
    let rest = remaining_events(&watch).await;

    assert_eq!(queued.disposition, InputDisposition::QueuedFollowUp);
    let waiting = rest.iter().find_map(|event| match &event.kind {
        SessionEventKind::QueueUpdated(items) => items.first(),
        _ => None,
    });
    assert!(
        waiting.is_some_and(|input| {
            input.message_id == queued.message_id
                && input.content == "after"
                && input.model == "answer"
                && input.provider_id == chat.provider_id
        }),
        "{waiting:?}"
    );
    assert!(has_label(&rest, "queueUpdated:0"), "{:?}", labels(&rest));
    assert_eq!(rest.last().map(label).as_deref(), Some("turnDone"));
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn aborting_while_a_tool_runs_settles_its_siblings_and_asks_the_model_no_more()
-> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    chat.send(chat.input("wait", "hi")).await;
    let watch = chat.watch(0, 0);
    events_until(&watch, |event| label(event).starts_with("toolStarted")).await;

    let aborted = chat.engine.call(abort(&chat.session_id)).await;
    let mut rest = labels(&remaining_events(&watch).await);
    rest.retain(|label| !label.starts_with("toolUpdated"));

    assert_eq!(aborted, Ok(Reply::AbortSession));
    assert_eq!(
        rest,
        [
            "toolSettled:w1:false",
            "toolSettled:w2:true",
            "settled:Assistant",
            "turnAborted"
        ]
    );
    let tree = chat.tree().await;
    assert_eq!(
        by_role(&tree.messages, MessageRole::Assistant).len(),
        2,
        "the aborted turn closes with an aborted reply: {tree:?}"
    );
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn deleting_a_session_while_a_tool_runs_leaves_no_log_behind() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    chat.send(chat.input("wait", "hi")).await;
    let watch = chat.watch(0, 0);
    events_until(&watch, |event| label(event).starts_with("toolStarted")).await;

    let delete = Request::DeleteSession(DeleteSessionRequest {
        id: chat.session_id.clone(),
    });
    assert_eq!(
        chat.engine.call(delete).await,
        Ok(Reply::DeleteSession),
        "deleting stops the run first"
    );
    remaining_events(&watch).await;

    assert!(!chat.session_log().exists());
    assert_eq!(list_sessions(&chat.engine).await, []);
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_model_without_tools_sees_neither_tools_nor_earlier_tool_calls()
-> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    chat.run("tools").await;
    let plain = Model {
        capabilities: ModelCapabilities::default(),
        ..streaming_model("plain")
    };
    replace_models(&chat, vec![plain]).await;

    let events = chat.run("plain").await;

    assert!(
        has_label(&events, "text:0:tools:false history:false"),
        "{:?}",
        labels(&events)
    );
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn an_input_is_rejected_once_the_bound_directory_is_gone() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    let bound = dunce::canonicalize(&dir.0)?.display().to_string();
    let session = call!(
        chat.engine,
        CreateSession(CreateSessionRequest {
            directories: vec![bound.clone()],
        })
    );
    drop(dir);

    let input = SendInputRequest {
        session_id: session.id,
        ..chat.input("answer", "hi")
    };
    assert_eq!(
        chat.engine.call(Request::SendInput(input)).await,
        Err(Failure::new(FailureReason::DirectoryNotFound, bound))
    );
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn invalid_inputs_carry_their_failures() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let input = || chat.input("answer", "hi");
    let malformed = [
        SendInputRequest {
            session_id: "x".to_owned(),
            ..input()
        },
        SendInputRequest {
            provider_id: "x".to_owned(),
            ..input()
        },
        SendInputRequest {
            branch: BranchTarget::Message("x".to_owned()),
            ..input()
        },
    ];
    for input in malformed {
        let answer = chat.engine.call(Request::SendInput(input)).await;
        assert_internal(&answer, "invalid id `x`");
    }
    assert_internal(&chat.engine.call(abort("x")).await, "invalid id `x`");

    for (input, expected) in [
        (
            chat.input("m", " "),
            broken_fields(vec![(Field::MessageContent, FieldRule::Required)]),
        ),
        (
            chat.input(" ", "hi"),
            broken_fields(vec![(Field::Model, FieldRule::Required)]),
        ),
        (
            chat.input("unlisted", "hi"),
            rejected(FailureReason::ModelNotFound),
        ),
        (
            SendInputRequest {
                session_id: UNKNOWN.to_owned(),
                ..input()
            },
            rejected(FailureReason::SessionNotFound),
        ),
        (
            SendInputRequest {
                provider_id: UNKNOWN.to_owned(),
                ..input()
            },
            rejected(FailureReason::ProviderNotFound),
        ),
        (
            SendInputRequest {
                branch: BranchTarget::Message(UNKNOWN.to_owned()),
                ..input()
            },
            rejected(FailureReason::MessageNotFound),
        ),
    ] {
        let answer = chat.engine.call(Request::SendInput(input.clone())).await;
        assert_eq!(answer, Err(expected), "answer to {input:?}");
    }
    assert_eq!(
        chat.engine.call(abort(UNKNOWN)).await,
        Ok(Reply::AbortSession),
        "nothing runs on an unknown session"
    );

    let workspaces = chat.dir.0.join("workspaces");
    fs::remove_dir_all(&workspaces)?;
    fs::write(&workspaces, "not a directory")?;
    let answer = chat.engine.call(Request::SendInput(input())).await;
    assert_internal(&answer, "create workspace");
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn invalid_watches_carry_their_failures() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let session = call!(
        engine,
        CreateSession(CreateSessionRequest {
            directories: Vec::new()
        })
    );
    let watch = |session_id: &str, after_seq: i64, epoch: i64| {
        engine.watch(WatchRequest::WatchSession(WatchSessionRequest {
            session_id: session_id.to_owned(),
            after_seq,
            epoch,
        }))
    };

    assert_internal(&watch("x", 0, 0), "invalid id `x`");
    assert_internal(&watch(&session.id, -1, 0), "invalid after_seq `-1`");
    assert_internal(&watch(&session.id, 0, i64::MIN), "invalid epoch `-9");
    let unknown = watch(UNKNOWN, 0, 0);
    assert!(
        matches!(&unknown, Err(failure) if *failure == rejected(FailureReason::SessionNotFound)),
        "{unknown:?}"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn branches_labels_and_the_leaf_shape_the_message_tree() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    chat.run("answer").await;
    let tree = chat.tree().await;
    let [question, answer] = tree.messages.as_slice() else {
        panic!("{tree:?}");
    };
    assert_eq!(question.parent_id, None);

    let set_label = |label: &str| SetMessageLabelRequest {
        session_id: chat.session_id.clone(),
        message_id: answer.id.clone(),
        label: label.to_owned(),
    };
    let labeled = call!(chat.engine, SetMessageLabel(set_label(" main branch ")));
    assert_eq!(labeled.label.as_deref(), Some("main branch"));
    assert_eq!(chat.tree().await.messages[1], labeled);
    let cleared = call!(chat.engine, SetMessageLabel(set_label("  ")));
    assert_eq!(cleared.label, None);

    for (branch, parent) in [
        (BranchTarget::Root, None),
        (
            BranchTarget::Message(answer.id.clone()),
            Some(answer.id.clone()),
        ),
    ] {
        let input = SendInputRequest {
            branch,
            ..chat.input("answer", "branched")
        };
        chat.send(input).await;
        let events = remaining_events(&chat.watch(0, 0)).await;
        assert!(
            matches!(&events[0].kind, SessionEventKind::TurnStarted(turn)
                if turn.parent_id == parent && turn.content == "branched"),
            "{:?}",
            events[0]
        );
    }

    let rewound = chat.engine.call(set_leaf(&chat, Some(&answer.id))).await;
    assert!(
        matches!(&rewound, Ok(Reply::SetSessionLeaf(session))
            if session.leaf_id.as_ref() == Some(&answer.id)),
        "{rewound:?}"
    );
    let bad_leaf = chat.engine.call(set_leaf(&chat, Some(&question.id))).await;
    assert_internal(&bad_leaf, "invalid branch point");
    let bad_branch = SendInputRequest {
        branch: BranchTarget::Message(question.id.clone()),
        ..chat.input("answer", "bad")
    };
    let bad_branch = chat.engine.call(Request::SendInput(bad_branch)).await;
    assert_internal(&bad_branch, "invalid branch point");
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn explicit_parameters_reach_the_provider_in_its_request() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let search = Model {
        capabilities: ModelCapabilities {
            tools: true,
            developer_role: true,
            stream_include_usage: true,
            prompt_cache_key: true,
            ..ModelCapabilities::default()
        },
        params: vec![
            param("stream", flag(true)),
            param("reasoning_effort", choice(&["high"], None)),
            param("service_tier", choice(&["flex"], None)),
            param(
                "web_search_context_size",
                choice(&["high", "medium"], Some("high")),
            ),
            param("thinking", choice(&["enabled"], None)),
            param("verbosity", choice(&["low"], None)),
            param("prompt_cache_retention", choice(&["24h"], None)),
            param("tool_choice", choice(&["required"], None)),
            param(
                "temperature",
                ParamDomain::FloatRange {
                    min: 0.0,
                    max: 2.0,
                    default_value: None,
                },
            ),
            param(
                "max_completion_tokens",
                ParamDomain::IntRange {
                    min: Some(1),
                    max: Some(8192),
                    default_value: None,
                },
            ),
            param("stop", ParamDomain::StringList { max_items: 2 }),
        ],
        ..streaming_model("search")
    };
    replace_models(&chat, vec![search]).await;
    let word = |value: &str| ParamValue::Str(value.to_owned());
    let params = HashMap::from(
        [
            ("stream", ParamValue::Bool(true)),
            ("reasoning_effort", word("high")),
            ("service_tier", word("flex")),
            ("thinking", word("enabled")),
            ("web_search_context_size", word("medium")),
            ("verbosity", word("low")),
            ("prompt_cache_retention", word("24h")),
            ("tool_choice", word("required")),
            ("temperature", ParamValue::Float(0.5)),
            ("max_completion_tokens", ParamValue::Int(2048)),
            ("stop", ParamValue::Strings(vec!["END".to_owned()])),
        ]
        .map(|(key, value)| (key.to_owned(), value)),
    );

    chat.send(SendInputRequest {
        web_search_mode: WebSearchMode::Builtin,
        params: TurnParams::Explicit(params),
        ..chat.input("search", "find docs")
    })
    .await;
    let events = remaining_events(&chat.watch(0, 0)).await;

    let request = "text:0:role:developer effort:high tier:flex key:true ws:medium think:enabled \
                   verb:low ret:24h choice:required temp:0.5 max:2048 stop:[\"END\"]";
    assert!(has_label(&events, request), "{:?}", labels(&events));
    let sources = events.iter().find_map(|event| match &event.kind {
        SessionEventKind::WebSearchFinished(search) => Some(&search.sources),
        _ => None,
    });
    assert!(
        sources.is_some_and(|sources| matches!(sources.as_slice(),
            [source] if source.title == "OpenAI API" && source.url == "https://openai.com/api")),
        "{sources:?}"
    );
    chat.engine.close().await;
    Ok(())
}

/// A turn with vendor web search on a new session, using the defaults of a model of
/// `api_format` with `params`.
async fn run_with_defaults(
    chat: &Chat,
    api_format: ApiFormat,
    base_url: String,
    model: &str,
    capabilities: ModelCapabilities,
    params: Vec<ParamSpec>,
) -> Vec<String> {
    let provider = call!(
        chat.engine,
        CreateProvider(CreateProviderRequest {
            identifier: api_format.as_str().to_owned(),
            name: String::new(),
            api_format,
            base_url,
            api_key: "sk-1".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![Model {
                capabilities,
                params,
                ..common::model(model)
            }],
        })
    );
    let session = call!(
        chat.engine,
        CreateSession(CreateSessionRequest {
            directories: Vec::new()
        })
    );
    chat.send(SendInputRequest {
        session_id: session.id.clone(),
        provider_id: provider.id,
        web_search_mode: WebSearchMode::Builtin,
        ..chat.input(model, "go")
    })
    .await;
    let watch = chat
        .engine
        .watch(WatchRequest::WatchSession(WatchSessionRequest {
            session_id: session.id,
            after_seq: 0,
            epoch: 0,
        }));
    labels(&remaining_events(&started(watch)).await)
}

#[tokio::test]
async fn model_defaults_reach_the_provider_in_every_other_api_format() -> Result<(), Box<dyn Error>>
{
    let chat = Chat::open().await?;
    let tools = ModelCapabilities {
        tools: true,
        ..ModelCapabilities::default()
    };
    let only = |key: &str, value: &str| param(key, choice(&[value], Some(value)));
    let from_one = |key: &str, default_value: i64| {
        let (min, max, default_value) = (Some(1), None, Some(default_value));
        let domain = ParamDomain::IntRange {
            min,
            max,
            default_value,
        };
        param(key, domain)
    };

    let responses = run_with_defaults(
        &chat,
        ApiFormat::OpenAiResponses,
        format!("{}/v1", chat.vendor),
        "gpt-5.4",
        ModelCapabilities {
            encrypted_reasoning: true,
            ..tools
        },
        vec![
            param("stream", flag(true)),
            param("store", flag(false)),
            only("reasoning_effort", "high"),
            only("reasoning_summary", "auto"),
            only("service_tier", "priority"),
            param("prompt_cache", flag(true)),
            only("prompt_cache_mode", "implicit"),
            only("web_search_context_size", "high"),
        ],
    )
    .await;
    let request = "text:1:effort:high summary:auto tier:priority store:Some(false) inc:true \
                   cache:implicit ws:high";
    assert!(responses.iter().any(|l| l == request), "{responses:?}");

    let anthropic = run_with_defaults(
        &chat,
        ApiFormat::AnthropicMessages,
        chat.vendor.clone(),
        "claude-opus-5-5",
        tools,
        vec![
            param("stream", flag(true)),
            from_one("max_tokens", 16_000),
            only("effort", "high"),
            only("thinking", "adaptive"),
            only("thinking_display", "summarized"),
            param("cache_control", flag(true)),
            only("cache_control_ttl", "1h"),
            from_one("web_search_max_uses", 5),
            only("tool_choice", "any"),
        ],
    )
    .await;
    let request = "text:1:effort:high think:adaptive/summarized ttl:1h ws:true uses:5 choice:auto";
    assert!(
        anthropic.iter().any(|l| l == request),
        "thinking turns a forced tool choice into `auto`: {anthropic:?}"
    );

    let gemini = run_with_defaults(
        &chat,
        ApiFormat::GoogleGenerativeAi,
        chat.vendor.clone(),
        "gemini-4-carbon",
        ModelCapabilities {
            google_search: true,
            url_context: true,
            ..tools
        },
        vec![
            param("stream", flag(false)),
            only("thinking_level", "HIGH"),
            param("include_thoughts", flag(true)),
        ],
    )
    .await;
    let request = "text:0:level:HIGH inc:true gs:true uc:true";
    assert!(gemini.iter().any(|l| l == request), "{gemini:?}");
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn closing_the_engine_saves_the_partial_reply_of_a_running_turn() -> Result<(), Box<dyn Error>>
{
    let chat = Chat::open().await?;
    chat.send(chat.input("hang", "hi")).await;
    let watch = chat.watch(0, 0);
    events_until(&watch, |event| label(event) == "text:0:partial").await;

    chat.engine.close().await;

    let (_, messages, _) = SessionLogWriter::load(chat.session_log()).await?;
    let statuses: Vec<_> = messages
        .iter()
        .map(|message| (message.status, message.body.content()))
        .collect();
    assert_eq!(
        statuses,
        [
            (StoredStatus::Done, [text_block("hi")].as_slice()),
            (StoredStatus::Aborted, [text_block("partial")].as_slice())
        ]
    );
    Ok(())
}
