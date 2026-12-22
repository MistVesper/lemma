//! The lifetime of a watch: how it ends and what it holds on to until then.

mod chat;
mod common;

use std::error::Error;
use std::time::Duration;

use chat::{Chat, events_until, next_frame, started};
use common::assert_internal;
use lemma_core::wire::{SessionEventKind, WatchRequest};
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
        .is_some_and(|frame| !frame.reset)
}

#[tokio::test]
async fn a_watch_holds_the_run_it_received_until_it_is_cancelled_or_dropped()
-> Result<(), Box<dyn Error>> {
    let endings: [fn(&mut Option<Watch>); 2] = [
        |watch| watch.iter().for_each(Watch::cancel),
        |watch| *watch = None,
    ];
    for end in endings {
        let chat = Chat::open().await?;
        let mut watch = Some(watch_finished_run(&chat).await);
        assert!(replays(&chat).await, "the watch keeps the run in memory");

        end(&mut watch);

        time::timeout(Duration::from_secs(5), async {
            while replays(&chat).await {
                time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await?;
        chat.engine.close().await;
    }
    Ok(())
}

#[tokio::test]
async fn cancelling_ends_a_watch_that_waits_and_leaves_the_run_alone() -> Result<(), Box<dyn Error>>
{
    let chat = Chat::open().await?;
    chat.send(chat.input("hang", "hi")).await;
    let watch = chat.watch(0, 0);
    let is_partial = |kind: &SessionEventKind| matches!(kind, SessionEventKind::TextDelta(_));
    events_until(&watch, |event| is_partial(&event.kind)).await;
    let mut waiting = Box::pin(watch.next());
    assert!(futures::poll!(&mut waiting).is_pending());

    watch.cancel();

    assert_eq!(waiting.await, None);
    assert_eq!(watch.next().await, None);
    assert!(chat.tree().await.active_message_id.is_some());
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn shutdown_ends_open_watches_and_rejects_new_ones() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let statuses = started(chat.engine.watch(WatchRequest::WatchSessionStatuses));
    let mut waiting = Box::pin(statuses.next());
    assert!(futures::poll!(&mut waiting).is_pending());

    chat.engine.shutdown();

    assert_eq!(waiting.await, None);
    for request in [WatchRequest::WatchSessionStatuses, chat.watch_request(0, 0)] {
        assert_internal(&chat.engine.watch(request), SHUT_DOWN);
    }
    chat.engine.close().await;
    Ok(())
}
