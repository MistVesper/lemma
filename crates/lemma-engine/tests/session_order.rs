//! Renames and message labels leave a session at its time and place in the list.

mod chat;
mod common;

use std::error::Error;
use std::slice;

use chat::{Chat, started};
use common::{call, list_sessions, next_list};
use lemma_core::wire::{
    CreateSessionRequest, ListMessagesRequest, RenameSessionRequest, Reply, Request, Session,
    SessionControl, SetMessageLabelRequest, WatchRequest,
};
use lemma_engine::{CatalogRefresh, Engine};

#[tokio::test]
async fn an_older_session_that_is_renamed_and_labeled_keeps_its_time_and_place()
-> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    chat.run("answer").await;
    let reply_id = chat.tree().await.messages[1].id.clone();
    let newer = call!(
        chat.engine,
        CreateSession(CreateSessionRequest {
            directories: Vec::new(),
            settings: None,
        })
    );
    let before = list_sessions(&chat.engine).await;
    let ids: Vec<_> = before.iter().map(|session| &session.id).collect();
    assert_eq!(ids, [&newer.id, &chat.session_id]);
    let watch = started(chat.engine.watch(WatchRequest::WatchSessions));
    next_list(&watch).await;

    let renamed = call!(
        chat.engine,
        RenameSession(RenameSessionRequest {
            id: chat.session_id.clone(),
            title: "Plans".to_owned(),
        })
    );
    assert_eq!(next_list(&watch).await.sessions, slice::from_ref(&renamed));
    call!(
        chat.engine,
        SetMessageLabel(SetMessageLabelRequest {
            session_id: chat.session_id.clone(),
            message_id: reply_id,
            label: "kept".to_owned(),
        })
    );
    assert_eq!(
        next_list(&watch).await.sessions,
        slice::from_ref(&renamed),
        "the unchanged row tells watchers of the label"
    );

    assert_eq!(
        renamed,
        Session {
            title: "Plans".to_owned(),
            ..before[1].clone()
        }
    );
    assert_eq!(
        list_sessions(&chat.engine).await,
        [newer.clone(), renamed.clone()]
    );
    chat.engine.close().await;

    let reopened = Engine::open(&chat.dir.0, CatalogRefresh::Disabled).await?;
    let restarted = |session: Session| Session {
        last_run: None,
        control: SessionControl::Free,
        ..session
    };
    assert_eq!(
        list_sessions(&reopened).await,
        [restarted(newer), restarted(renamed)]
    );
    let tree = call!(
        reopened,
        ListMessages(ListMessagesRequest {
            session_id: chat.session_id.clone(),
        })
    );
    assert_eq!(tree.messages[1].label.as_deref(), Some("kept"));
    reopened.close().await;
    Ok(())
}
