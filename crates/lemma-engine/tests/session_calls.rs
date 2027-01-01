//! Session calls on an engine: the session lifecycle, drafts, and the failures clients
//! receive.

mod common;

use std::collections::HashMap;
use std::error::Error;
use std::path::Path;
use std::{fs, slice};

use common::{DataDir, assert_internal, broken_fields, call, list_sessions, open_engine, rejected};
use lemma_core::wire::{
    CreateSessionRequest, DeleteSessionRequest, GetDraftRequest, GetSessionSettingsRequest,
    ListDirectoriesRequest, ListMessagesReply, ListMessagesRequest, RenameSessionRequest, Reply,
    Request, Session, SessionControl, SessionSettings, SetDraftRequest, SetMessageLabelRequest,
    SetSessionDirectoriesRequest, SetSessionLeafRequest, SetSessionSettingsRequest,
};
use lemma_core::{
    Failure, FailureReason, Field, FieldRule, ModelChoice, ParamState, WebSearchMode,
};
use lemma_engine::{CatalogRefresh, Engine};

const UNKNOWN: &str = "00000000-0000-4000-8000-000000000000";

async fn create(engine: &Engine) -> Session {
    call!(
        engine,
        CreateSession(CreateSessionRequest {
            directories: Vec::new(),
            settings: None,
        })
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

fn set_directories(session_id: &str, directories: &[String]) -> Request {
    Request::SetSessionDirectories(SetSessionDirectoriesRequest {
        session_id: session_id.to_owned(),
        directories: directories.to_vec(),
    })
}

/// The canonical path of a new directory that lives as long as the returned guard.
fn new_directory() -> Result<(DataDir, String), Box<dyn Error>> {
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    let path = dunce::canonicalize(&dir.0)?.display().to_string();
    Ok((dir, path))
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

    let reopened = Engine::open(&dir.0, CatalogRefresh::Disabled).await?;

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
        set_directories("x", &[]),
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
        (set_directories(UNKNOWN, &[]), no_session()),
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

    let request = CreateSessionRequest {
        directories: Vec::new(),
        settings: None,
    };
    let created = engine.call(Request::CreateSession(request)).await;

    assert_internal(&created, "session store: ");
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_session_is_bound_to_existing_directories_outside_the_data_directory()
-> Result<(), Box<dyn Error>> {
    let (data, engine) = open_engine().await?;
    let (_first, first) = new_directory()?;
    let (_second, second) = new_directory()?;
    let mut sorted = vec![first.clone(), second];
    sorted.sort_unstable();
    let missing = DataDir::new().0.display().to_string();
    let forbidden = data.0.display().to_string();

    let created = call!(
        engine,
        CreateSession(CreateSessionRequest {
            directories: vec![sorted[1].clone(), sorted[0].clone(), format!("{first}/.")],
            settings: None,
        })
    );
    assert_eq!(created.directories, sorted);
    for (directory, reason) in [
        (missing, FailureReason::DirectoryNotFound),
        (forbidden, FailureReason::DataDirForbidden),
    ] {
        let refused = Err(Failure::new(reason, directory.clone()));
        let directories = vec![first.clone(), directory];
        let change = set_directories(&created.id, &directories);
        let create = Request::CreateSession(CreateSessionRequest {
            directories,
            settings: None,
        });
        assert_eq!(engine.call(create).await, refused);
        assert_eq!(engine.call(change).await, refused);
    }

    assert_eq!(list_sessions(&engine).await, [created]);
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn the_directories_of_a_session_are_replaced_and_a_restart_keeps_them()
-> Result<(), Box<dyn Error>> {
    let (data, engine) = open_engine().await?;
    let (_dir, path) = new_directory()?;
    let created = create(&engine).await;
    assert!(created.directories.is_empty(), "{created:?}");

    let changed = call!(
        engine,
        SetSessionDirectories(SetSessionDirectoriesRequest {
            session_id: created.id.clone(),
            directories: vec![path.clone()],
        })
    );
    assert_eq!(changed.directories, slice::from_ref(&path));
    assert_eq!(list_sessions(&engine).await, [changed]);
    engine.close().await;

    let reopened = Engine::open(&data.0, CatalogRefresh::Disabled).await?;
    assert_eq!(list_sessions(&reopened).await[0].directories, [path]);
    let unbound = call!(
        reopened,
        SetSessionDirectories(SetSessionDirectoriesRequest {
            session_id: created.id,
            directories: Vec::new(),
        })
    );
    assert!(unbound.directories.is_empty(), "{unbound:?}");
    reopened.close().await;
    Ok(())
}

#[tokio::test]
async fn directories_of_the_host_are_listed_without_the_data_directory()
-> Result<(), Box<dyn Error>> {
    let (_host, host) = new_directory()?;
    let host = Path::new(&host);
    let data = host.join("data");
    fs::create_dir(host.join("project"))?;
    fs::create_dir_all(data.join("kept"))?;
    let engine = Engine::open(&data, CatalogRefresh::Disabled).await?;
    let list = |path: &Path| ListDirectoriesRequest {
        path: Some(path.display().to_string()),
    };

    let listed = call!(engine, ListDirectories(list(host)));
    assert_eq!(listed.current.as_deref(), host.to_str());
    assert_eq!(
        listed.parent.as_deref(),
        host.parent().and_then(Path::to_str)
    );
    let names: Vec<_> = listed.entries.iter().map(|entry| &entry.name).collect();
    assert_eq!(names, ["project"]);
    assert_eq!(
        listed.entries[0].path,
        host.join("project").display().to_string()
    );
    for forbidden in [data.clone(), data.join("kept")] {
        let answer = engine
            .call(Request::ListDirectories(list(&forbidden)))
            .await;
        let path = forbidden.display().to_string();
        assert_eq!(
            answer,
            Err(Failure::new(FailureReason::DataDirForbidden, path))
        );
    }
    let missing = engine
        .call(Request::ListDirectories(list(&host.join("missing"))))
        .await;
    assert!(
        matches!(&missing, Err(failure) if failure.reason == FailureReason::DirectoryNotFound),
        "{missing:?}"
    );
    let start = call!(
        engine,
        ListDirectories(ListDirectoriesRequest { path: None })
    );
    assert!(!start.entries.is_empty(), "{start:?}");
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn session_settings_are_adopted_persisted_and_cleaned_up_on_delete()
-> Result<(), Box<dyn Error>> {
    let (dir, engine) = open_engine().await?;
    let initial = SessionSettings {
        model: Some(ModelChoice {
            endpoint_id: "openai:openai-responses".to_owned(),
            model: "gpt-5".to_owned(),
        }),
        web_search_mode: Some(WebSearchMode::Builtin),
        params: HashMap::from([(
            "openai:openai-responses/gpt-5".to_owned(),
            HashMap::from([(
                "reasoning_effort".to_owned(),
                ParamState::Choice {
                    on: true,
                    value: "high".to_owned(),
                },
            )]),
        )]),
    };

    let created = call!(
        engine,
        CreateSession(CreateSessionRequest {
            directories: Vec::new(),
            settings: Some(initial.clone()),
        })
    );
    let read = call!(
        engine,
        GetSessionSettings(GetSessionSettingsRequest {
            session_id: Some(created.id.clone()),
        })
    );
    assert_eq!(read, initial);

    let draft_settings = SessionSettings {
        model: Some(ModelChoice {
            endpoint_id: "glm:anthropic-messages".to_owned(),
            model: "glm-5".to_owned(),
        }),
        web_search_mode: Some(WebSearchMode::Off),
        params: HashMap::new(),
    };
    assert_eq!(
        engine
            .call(Request::SetSessionSettings(SetSessionSettingsRequest {
                session_id: None,
                settings: draft_settings.clone(),
            }))
            .await,
        Ok(Reply::SetSessionSettings)
    );
    assert_eq!(
        engine
            .call(Request::SetSessionSettings(SetSessionSettingsRequest {
                session_id: Some(UNKNOWN.to_owned()),
                settings: initial.clone(),
            }))
            .await,
        Err(rejected(FailureReason::SessionNotFound))
    );
    assert_internal(
        &engine
            .call(Request::GetSessionSettings(GetSessionSettingsRequest {
                session_id: Some("bad-id".to_owned()),
            }))
            .await,
        "invalid id `",
    );
    engine.close().await;

    let reopened = Engine::open(&dir.0, CatalogRefresh::Disabled).await?;
    assert_eq!(
        call!(
            reopened,
            GetSessionSettings(GetSessionSettingsRequest {
                session_id: Some(created.id.clone()),
            })
        ),
        initial
    );
    assert_eq!(
        call!(
            reopened,
            GetSessionSettings(GetSessionSettingsRequest { session_id: None })
        ),
        draft_settings
    );
    assert_eq!(
        reopened.call(delete(&created.id)).await,
        Ok(Reply::DeleteSession)
    );
    assert_eq!(
        call!(
            reopened,
            GetSessionSettings(GetSessionSettingsRequest {
                session_id: Some(created.id),
            })
        ),
        SessionSettings::default()
    );
    reopened.close().await;
    Ok(())
}
