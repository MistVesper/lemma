//! Session calls on an engine: the session lifecycle, drafts, and the failures clients
//! receive.

mod common;

use std::error::Error;
use std::fs;

use common::{DataDir, assert_internal, broken_fields, call, list_sessions, open_engine, rejected};
use lemma_core::wire::{
    CreateSessionRequest, DeleteSessionRequest, GetDraftRequest, ListMessagesReply,
    ListMessagesRequest, RenameSessionRequest, Reply, Request, Session, SessionControl,
    SetDraftRequest, SetMessageLabelRequest, SetSessionLeafRequest,
};
use lemma_core::{Failure, FailureReason, Field, FieldRule};
use lemma_engine::Engine;

const UNKNOWN: &str = "00000000-0000-4000-8000-000000000000";

async fn create(engine: &Engine) -> Session {
    call!(
        engine,
        CreateSession(CreateSessionRequest { directory: None })
    )
}

fn rename(id: &str, title: &str) -> Request {
    Request::RenameSession(RenameSessionRequest {
        id: id.to_owned(),
        title: title.to_owned(),
    })
}

fn list_messages(session_id: &str) -> Request {
    Request::ListMessages(ListMessagesRequest {
        session_id: session_id.to_owned(),
    })
}

fn set_leaf(session_id: &str, leaf_id: Option<&str>) -> Request {
    Request::SetSessionLeaf(SetSessionLeafRequest {
        session_id: session_id.to_owned(),
        leaf_id: leaf_id.map(str::to_owned),
    })
}

fn set_label(session_id: &str, message_id: &str) -> Request {
    Request::SetMessageLabel(SetMessageLabelRequest {
        session_id: session_id.to_owned(),
        message_id: message_id.to_owned(),
        label: "hi".to_owned(),
    })
}

fn delete(id: &str) -> Request {
    Request::DeleteSession(DeleteSessionRequest { id: id.to_owned() })
}

fn get_draft(session_id: Option<&str>) -> Request {
    Request::GetDraft(GetDraftRequest {
        session_id: session_id.map(str::to_owned),
    })
}

fn set_draft(session_id: Option<&str>, text: &str) -> Request {
    Request::SetDraft(SetDraftRequest {
        session_id: session_id.map(str::to_owned),
        text: text.to_owned(),
    })
}

fn draft(text: &str) -> Result<Reply, Failure> {
    Ok(Reply::GetDraft(text.to_owned()))
}

#[tokio::test]
async fn sessions_are_created_renamed_listed_and_deleted() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;

    let created = create(&engine).await;
    let renamed = call!(
        engine,
        RenameSession(RenameSessionRequest {
            id: created.id.clone(),
            title: " Plans ".to_owned(),
        })
    );
    let listed = list_sessions(&engine).await;
    let messages = call!(
        engine,
        ListMessages(ListMessagesRequest {
            session_id: created.id.clone(),
        })
    );
    let rewound = call!(
        engine,
        SetSessionLeaf(SetSessionLeafRequest {
            session_id: created.id.clone(),
            leaf_id: None,
        })
    );
    let deleted = engine.call(delete(&created.id)).await;
    let after = list_sessions(&engine).await;

    assert!(created.updated_at > 0, "{created:?}");
    assert_eq!(
        (renamed.id.as_str(), renamed.title.as_str()),
        (created.id.as_str(), "Plans")
    );
    assert_eq!(listed, [renamed]);
    assert_eq!(
        messages,
        ListMessagesReply {
            messages: Vec::new(),
            leaf_id: None,
            active_message_id: None,
            control: SessionControl::Yours,
            draft: String::new(),
        }
    );
    assert_eq!(rewound.leaf_id, None);
    assert_eq!(deleted, Ok(Reply::DeleteSession));
    assert_eq!(after, []);
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn drafts_are_kept_per_session_until_cleared_or_their_session_is_deleted()
-> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let id = create(&engine).await.id;

    let stored = engine.call(set_draft(Some(&id), "half a thought")).await;
    assert_eq!(stored, Ok(Reply::SetDraft));
    engine.call(set_draft(None, "next session")).await.ok();
    assert_eq!(
        engine.call(get_draft(Some(&id))).await,
        draft("half a thought")
    );
    assert_eq!(engine.call(get_draft(None)).await, draft("next session"));

    engine.call(set_draft(None, "")).await.ok();
    assert_eq!(
        engine.call(get_draft(None)).await,
        draft(""),
        "empty text deletes the draft"
    );
    engine.call(delete(&id)).await.ok();
    assert_eq!(
        engine.call(get_draft(Some(&id))).await,
        draft(""),
        "deleting a session deletes its draft"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_listed_session_carries_its_draft_which_a_restart_keeps() -> Result<(), Box<dyn Error>> {
    let (dir, engine) = open_engine().await?;
    let id = create(&engine).await.id;
    engine.call(set_draft(Some(&id), "half")).await.ok();
    let before = list_sessions(&engine).await;
    assert_eq!(before[0].draft, "half");
    assert_eq!(before[0].control, SessionControl::Yours);
    engine.close().await;

    let reopened = Engine::open(&dir.0).await?;

    let after = list_sessions(&reopened).await;
    assert_eq!(
        after,
        [Session {
            control: SessionControl::Free,
            ..before[0].clone()
        }]
    );
    let read = call!(
        reopened,
        ListMessages(ListMessagesRequest {
            session_id: id.clone()
        })
    );
    assert_eq!(read.draft, "half");
    reopened.call(set_draft(Some(&id), "")).await.ok();
    assert_eq!(list_sessions(&reopened).await[0].draft, "");
    reopened.close().await;
    Ok(())
}

#[tokio::test]
async fn invalid_requests_carry_their_failures_and_change_nothing() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let session = create(&engine).await;
    let id = session.id.as_str();

    for request in [
        rename("x", "t"),
        list_messages("x"),
        set_leaf("x", None),
        set_leaf(id, Some("x")),
        set_leaf(id, Some("")),
        set_label("x", UNKNOWN),
        set_label(id, "x"),
        delete("x"),
        get_draft(Some("x")),
        set_draft(Some("x"), "t"),
    ] {
        assert_internal(&engine.call(request).await, "invalid id `");
    }
    let no_session = || rejected(FailureReason::SessionNotFound);
    let no_message = || rejected(FailureReason::MessageNotFound);
    for (request, expected) in [
        (
            rename(id, " "),
            broken_fields(vec![(Field::SessionTitle, FieldRule::Required)]),
        ),
        (rename(UNKNOWN, "t"), no_session()),
        (list_messages(UNKNOWN), no_session()),
        (set_leaf(UNKNOWN, None), no_session()),
        (set_leaf(id, Some(UNKNOWN)), no_message()),
        (set_label(id, UNKNOWN), no_message()),
        (set_draft(Some(UNKNOWN), "t"), no_session()),
        (delete(UNKNOWN), no_session()),
    ] {
        let answer = engine.call(request.clone()).await;
        assert_eq!(answer, Err(expected), "answer to {request:?}");
    }

    assert_eq!(list_sessions(&engine).await, [session]);
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_storage_failure_is_an_internal_error() -> Result<(), Box<dyn Error>> {
    let (dir, engine) = open_engine().await?;
    fs::write(dir.0.join("sessions"), "not a directory")?;

    let request = CreateSessionRequest { directory: None };
    let created = engine.call(Request::CreateSession(request)).await;

    assert_internal(&created, "session store: ");
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_session_is_bound_to_an_existing_directory() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let bound = DataDir::new();
    fs::create_dir_all(&bound.0)?;
    let canonical = dunce::canonicalize(&bound.0)?;
    let missing = DataDir::new().0.display().to_string();

    let created = call!(
        engine,
        CreateSession(CreateSessionRequest {
            directory: Some(bound.0.display().to_string()),
        })
    );
    let rejected = engine
        .call(Request::CreateSession(CreateSessionRequest {
            directory: Some(missing.clone()),
        }))
        .await;

    assert_eq!(created.directory, Some(canonical.display().to_string()));
    assert_eq!(list_sessions(&engine).await, [created]);
    assert_eq!(
        rejected,
        Err(Failure::new(FailureReason::DirectoryNotFound, missing))
    );
    engine.close().await;
    Ok(())
}
