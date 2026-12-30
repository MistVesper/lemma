//! The lifetime of a watch: how it ends and what it holds on to until then.

mod chat;
mod common;

use std::error::Error;
use std::time::Duration;

use chat::{Chat, events_until, next_frame, started};
use common::{assert_internal, next_list};
use lemma_core::wire::{SessionEventKind, SessionFrame, WatchRequest, WatchSessionRequest};
use lemma_engine::Watch;
use tokio::time;

const SHUT_DOWN: &str = "the engine has shut down";

/// Watches a finished run and returns once it has received the last event.
async fn watch_finished_run(chat: &Chat) -> Watch {
    chat.send(chat.input("answer", "hi")).await;
    let watch = chat.watch(0, 0);
    events_until(&watch, |event| event.kind == SessionEventKind::TurnDone).await;
    watch
}

/// Whether a new watch still replays the latest run, which the engine keeps in memory only
/// while something holds the session.
async fn replays(chat: &Chat) -> bool {
    next_frame(&chat.watch(0, 0))
        .await
        .is_some_and(|frame| matches!(frame, SessionFrame::Events(_)))
}

#[tokio::test]
async fn a_watch_holds_the_run_it_received_until_it_is_dropped() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let watch = watch_finished_run(&chat).await;
    assert!(replays(&chat).await, "the watch keeps the run in memory");

    drop(watch);

    time::timeout(Duration::from_secs(5), async {
        while replays(&chat).await {
            time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await?;
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn dropping_a_watch_that_waits_leaves_the_run_alone() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    chat.send(chat.input("hang", "hi")).await;
    let watch = chat.watch(0, 0);
    let is_partial = |kind: &SessionEventKind| matches!(kind, SessionEventKind::TextDelta(_));
    events_until(&watch, |event| is_partial(&event.kind)).await;
    assert!(futures::poll!(Box::pin(watch.next())).is_pending());

    drop(watch);

    assert!(chat.tree().await.active_message_id.is_some());
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_typed_watch_delivers_the_frames_of_its_request_until_shutdown()
-> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let held = watch_finished_run(&chat).await;
    let request = || WatchSessionRequest {
        session_id: chat.session_id.clone(),
        after_seq: 0,
        epoch: 0,
    };

    let run = chat.engine.watch_session(request());
    let run = run.map_err(|failure| format!("{failure:?}"))?;
    let frame = run.next().await;
    assert!(frame.is_some(), "the finished run is replayed");
    assert_eq!(frame, next_frame(&chat.watch(0, 0)).await);

    let list = chat.engine.watch_sessions();
    let list = list.map_err(|failure| format!("{failure:?}"))?;
    let any_list = started(chat.engine.watch(WatchRequest::WatchSessions));
    assert_eq!(list.next().await, Some(next_list(&any_list).await));

    chat.engine.shutdown();
    assert_eq!(list.next().await, None);
    assert_internal(&chat.engine.watch_session(request()), SHUT_DOWN);
    assert_internal(&chat.engine.watch_sessions(), SHUT_DOWN);
    drop(held);
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn shutdown_ends_open_watches_and_rejects_new_ones() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let list = started(chat.engine.watch(WatchRequest::WatchSessions));
    next_list(&list).await;
    let mut waiting = Box::pin(list.next());
    assert!(futures::poll!(&mut waiting).is_pending());

    chat.engine.shutdown();

    assert_eq!(waiting.await, None);
    for request in [WatchRequest::WatchSessions, chat.watch_request(0, 0)] {
        assert_internal(&chat.engine.watch(request), SHUT_DOWN);
    }
    chat.engine.close().await;
    Ok(())
}
