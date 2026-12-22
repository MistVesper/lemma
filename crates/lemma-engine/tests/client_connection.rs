//! The JSON line protocol of web and desktop clients: calls side by side, watches paced by
//! pulls, cancellation, and what ends a connection.

mod chat;
mod common;

use std::error::Error;
use std::fs;
use std::time::Duration;

use chat::{Chat, next_frame, remaining_events, started};
use common::{SilentVendor, open_engine, rejected};
use lemma_core::FailureReason;
use lemma_core::wire::{
    AbortSessionRequest, ClientFrame, DeleteSessionRequest, Reply, Request, ServerFrame,
    SessionEventKind, SessionFrame, TurnOutcome, WatchFrame, WatchRequest,
};
use lemma_engine::{ClientConnection, Engine};
use tokio::time;

struct Client(ClientConnection);

impl Client {
    fn connect(engine: &Engine) -> Self {
        Self(ClientConnection::open(engine.clone()))
    }

    fn send(&self, frame: &ClientFrame) -> Result<(), Box<dyn Error>> {
        self.0.receive(serde_json::to_string(frame)?);
        Ok(())
    }

    fn call(&self, id: i64, request: Request) -> Result<(), Box<dyn Error>> {
        self.send(&ClientFrame::Call { id, request })
    }

    fn watch(&self, id: i64, request: WatchRequest) -> Result<(), Box<dyn Error>> {
        self.send(&ClientFrame::Watch { id, request })
    }

    fn pull(&self, id: i64) -> Result<(), Box<dyn Error>> {
        self.send(&ClientFrame::Pull { id, pull: true })
    }

    fn cancel(&self, id: i64) -> Result<(), Box<dyn Error>> {
        self.send(&ClientFrame::Cancel { id, cancel: true })
    }

    async fn next(&self) -> Result<Option<ServerFrame>, Box<dyn Error>> {
        let line = time::timeout(Duration::from_secs(10), self.0.next()).await?;
        Ok(line.map(|line| serde_json::from_str(&line)).transpose()?)
    }

    async fn next_session_frame(&self, watch_id: i64) -> Result<SessionFrame, Box<dyn Error>> {
        match self.next().await? {
            Some(ServerFrame::Batch {
                id,
                batch: WatchFrame::WatchSession(frame),
            }) if id == watch_id => Ok(frame),
            other => Err(format!("no batch of watch {watch_id}: {other:?}").into()),
        }
    }

    /// Whether nothing arrives for a while, longer than a watch waits to merge events.
    async fn is_quiet(&self) -> bool {
        let quiet = time::timeout(Duration::from_millis(100), self.0.next()).await;
        quiet.is_err()
    }
}

fn no_sessions(id: i64) -> ServerFrame {
    ServerFrame::Result {
        id,
        result: Box::new(Reply::ListSessions(Vec::new())),
    }
}

fn ended(id: i64) -> ServerFrame {
    ServerFrame::End { id, end: true }
}

#[tokio::test]
async fn calls_answer_under_their_ids_as_soon_as_each_is_done() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let vendor = SilentVendor::start(&engine).await?;
    let client = Client::connect(&engine);

    client.call(1, vendor.fetch_models())?;
    vendor.request_arrived().await?;
    client.call(2, Request::ListSessions)?;
    assert_eq!(client.next().await?, Some(no_sessions(2)));

    client.call(
        2,
        Request::DeleteSession(DeleteSessionRequest {
            id: "00000000-0000-4000-8000-000000000000".to_owned(),
        }),
    )?;
    assert_eq!(
        client.next().await?,
        Some(ServerFrame::Error {
            id: 2,
            error: rejected(FailureReason::SessionNotFound)
        }),
        "an answered id is free again"
    );

    client.cancel(1)?;
    vendor.request_left().await?;
    client.call(1, Request::ListSessions)?;
    assert_eq!(
        client.next().await?,
        Some(no_sessions(1)),
        "a cancelled call sends nothing more"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_watch_sends_one_batch_per_pull_until_it_ends() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let client = Client::connect(&chat.engine);
    chat.run("answer").await;
    client.watch(7, WatchRequest::WatchSessionStatuses)?;
    assert!(
        matches!(
            client.next().await?,
            Some(ServerFrame::Batch { id: 7, batch: WatchFrame::WatchSessionStatuses(statuses) })
                if statuses.len() == 1
        ),
        "the snapshot answers the watch request"
    );
    chat.send(chat.input("hang", "hi")).await;
    client.watch(8, chat.watch_request(0, 0))?;
    let first = client.next_session_frame(8).await?;
    assert!(
        matches!(&first.events[0].kind, SessionEventKind::TurnStarted(_)),
        "{first:?}"
    );
    let run = chat.watch(0, 0);
    let abort = AbortSessionRequest {
        session_id: chat.session_id.clone(),
    };
    chat.engine.call(Request::AbortSession(abort)).await.ok();
    remaining_events(&run).await;
    assert!(client.is_quiet().await, "no batch without a pull");

    client.pull(8)?;
    let rest = client.next_session_frame(8).await?;
    assert_eq!(
        rest.events.last().map(|event| &event.kind),
        Some(&SessionEventKind::TurnAborted),
        "one batch holds everything since the last"
    );
    client.pull(8)?;
    assert_eq!(client.next().await?, Some(ended(8)));
    client.watch(8, chat.watch_request(-1, 0))?;
    assert!(
        matches!(
            client.next().await?,
            Some(ServerFrame::Error { id: 8, error }) if error.reason == FailureReason::Internal
        ),
        "a rejected watch answers under its id"
    );
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn cancelling_a_watch_releases_the_run_it_received() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let client = Client::connect(&chat.engine);
    chat.send(chat.input("answer", "hi")).await;
    client.watch(1, chat.watch_request(0, 0))?;
    let mut received = client.next_session_frame(1).await?;
    while received.last_outcome.is_none() {
        client.pull(1)?;
        received = client.next_session_frame(1).await?;
    }
    let replayed = next_frame(&chat.watch(0, 0)).await;
    assert!(
        replayed.is_some_and(|frame| !frame.reset),
        "the open watch keeps the run in memory"
    );

    client.cancel(1)?;

    let released = async {
        while next_frame(&chat.watch(0, 0))
            .await
            .is_some_and(|frame| !frame.reset)
        {
            time::sleep(Duration::from_millis(1)).await;
        }
    };
    time::timeout(Duration::from_secs(5), released).await?;
    client.pull(1)?;
    assert!(client.is_quiet().await, "a cancelled watch sends nothing");
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_client_that_stops_pulling_is_reset_after_four_mebibytes_of_tool_output()
-> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    fs::create_dir_all(chat.workspace())?;
    fs::write(
        chat.workspace().join("flood.txt"),
        "x".repeat(6 * 1024 * 1024),
    )?;
    let client = Client::connect(&chat.engine);
    chat.send(chat.input("flood", "hi")).await;
    client.watch(1, chat.watch_request(0, 0))?;
    let first = client.next_session_frame(1).await?;
    assert!(!first.reset, "{first:?}");

    let statuses = started(chat.engine.watch(WatchRequest::WatchSessionStatuses));
    chat.release_tool()?;
    let mut outcome = None;
    while outcome.is_none() {
        let Some(WatchFrame::WatchSessionStatuses(changed)) = statuses.next().await else {
            return Err("the statuses ended before the run".into());
        };
        outcome = changed.into_iter().find_map(|status| status.last_outcome);
    }
    assert_eq!(outcome, Some(TurnOutcome::Done));
    assert!(client.is_quiet().await, "no batch without a pull");

    client.pull(1)?;
    let second = client.next_session_frame(1).await?;
    assert!(
        second.reset && second.events.is_empty() && second.epoch == first.epoch,
        "the host read nothing ahead of the pull: {} events, reset {}",
        second.events.len(),
        second.reset
    );
    client.pull(1)?;
    assert_eq!(client.next().await?, Some(ended(1)));
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_line_that_breaks_the_protocol_ends_the_connection_and_its_calls()
-> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let vendor = SilentVendor::start(&engine).await?;
    for line in [
        "not json",
        "{}",
        r#"{"id":2}"#,
        r#"{"id":2,"method":"unknown"}"#,
        r#"{"id":2,"method":"renameSession","params":{"id":"x"}}"#,
        r#"{"id":1,"pull":false}"#,
        r#"{"id":1,"cancel":false}"#,
        r#"{"id":1,"method":"listSessions"}"#,
        r#"{"id":1,"method":"watchSessionStatuses"}"#,
    ] {
        let client = Client::connect(&engine);
        client.call(1, vendor.fetch_models())?;
        vendor.request_arrived().await?;

        client.0.receive(line.to_owned());

        assert_eq!(client.next().await?, None, "after {line}");
        vendor.request_left().await?;
        client.call(3, Request::ListSessions)?;
        assert_eq!(client.next().await?, None, "ended for good after {line}");
    }
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn pulls_and_cancels_of_unknown_ids_are_ignored() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let vendor = SilentVendor::start(&engine).await?;
    let client = Client::connect(&engine);
    client.call(1, vendor.fetch_models())?;

    client.pull(1)?;
    client.pull(9)?;
    client.cancel(9)?;

    client.call(2, Request::ListSessions)?;
    assert_eq!(client.next().await?, Some(no_sessions(2)));
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_connection_ends_when_it_is_closed_or_dropped_or_the_engine_shuts_down()
-> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let vendor = SilentVendor::start(&engine).await?;
    let connect = async || -> Result<Client, Box<dyn Error>> {
        let client = Client::connect(&engine);
        client.watch(1, WatchRequest::WatchSessionStatuses)?;
        client.call(2, vendor.fetch_models())?;
        vendor.request_arrived().await?;
        Ok(client)
    };

    let closed = connect().await?;
    closed.0.close();
    assert_eq!(closed.next().await?, None);
    vendor.request_left().await?;

    drop(connect().await?);
    vendor.request_left().await?;

    let shut_down = connect().await?;
    engine.shutdown();
    assert_eq!(shut_down.next().await?, None);
    vendor.request_left().await?;
    engine.close().await;
    Ok(())
}
