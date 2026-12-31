//! The JSON line protocol of web and desktop clients: calls side by side, watches paced by
//! pulls, cancellation, and what ends a connection.

mod chat;
mod common;

use std::error::Error;
use std::fs;
use std::time::Duration;

use chat::{Chat, next_frame, remaining_events, started};
use common::{SilentVendor, next_list, open_engine, rejected};
use lemma_core::FailureReason;
use lemma_core::wire::{
    AbortSessionRequest, ClientFrame, CreateSessionRequest, DeleteSessionRequest, GetDraftRequest,
    GetSessionSettingsRequest, ListMessagesRequest, ReleaseControlRequest, RenameSessionRequest,
    Reply, Request, SendInputRequest, ServerFrame, Session, SessionControl, SessionEventKind,
    SessionEvents, SessionFrame, SessionListFrame, SessionReset, SessionSettings, SetDraftRequest,
    SetMessageLabelRequest, SetSessionDirectoriesRequest, SetSessionLeafRequest,
    SetSessionSettingsRequest, TakeControlRequest, TurnOutcome, WatchFrame, WatchRequest,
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

    async fn next_events(&self, watch_id: i64) -> Result<SessionEvents, Box<dyn Error>> {
        match self.next_session_frame(watch_id).await? {
            SessionFrame::Events(batch) => Ok(batch),
            reset @ SessionFrame::Reset(_) => Err(format!("no events: {reset:?}").into()),
        }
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

/// A call whose answer is [`no_draft`].
fn read_draft() -> Request {
    Request::GetDraft(GetDraftRequest { session_id: None })
}

fn no_draft(id: i64) -> ServerFrame {
    ServerFrame::Result {
        id,
        result: Box::new(Reply::GetDraft(String::new())),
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
    client.call(2, read_draft())?;
    assert_eq!(client.next().await?, Some(no_draft(2)));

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
    client.call(1, read_draft())?;
    assert_eq!(
        client.next().await?,
        Some(no_draft(1)),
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
    client.watch(7, WatchRequest::WatchSessions)?;
    assert!(
        matches!(
            client.next().await?,
            Some(ServerFrame::Batch { id: 7, batch: WatchFrame::WatchSessions(list) })
                if list.reset && list.sessions.len() == 1
        ),
        "the snapshot answers the watch request"
    );
    chat.send(chat.input("hang", "hi")).await;
    client.watch(8, chat.watch_request(0, 0))?;
    let first = client.next_events(8).await?;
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
    let rest = client.next_events(8).await?;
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
    let mut received = client.next_events(1).await?;
    while !received
        .events
        .iter()
        .any(|event| event.kind == SessionEventKind::TurnDone)
    {
        client.pull(1)?;
        received = client.next_events(1).await?;
    }
    let replayed = next_frame(&chat.watch(0, 0)).await;
    assert!(
        replayed.is_some_and(|frame| matches!(frame, SessionFrame::Events(_))),
        "the open watch keeps the run in memory"
    );

    client.cancel(1)?;

    let released = async {
        while next_frame(&chat.watch(0, 0))
            .await
            .is_some_and(|frame| matches!(frame, SessionFrame::Events(_)))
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
    fs::create_dir_all(chat.scratch())?;
    fs::write(
        chat.scratch().join("flood.txt"),
        "x".repeat(6 * 1024 * 1024),
    )?;
    let client = Client::connect(&chat.engine);
    chat.send(chat.input("flood", "hi")).await;
    client.watch(1, chat.watch_request(0, 0))?;
    let first = client.next_events(1).await?;

    let list = started(chat.engine.watch(WatchRequest::WatchSessions));
    chat.release_tool()?;
    let mut outcome = None;
    while outcome.is_none() {
        let changed = next_list(&list).await.sessions;
        let mut ended = changed.into_iter().filter_map(|session| session.last_run);
        outcome = ended.next().map(|run| run.outcome);
    }
    assert_eq!(outcome, Some(TurnOutcome::Done));
    assert!(client.is_quiet().await, "no batch without a pull");

    client.pull(1)?;
    let second = client.next_session_frame(1).await?;
    let expected = SessionFrame::Reset(SessionReset { epoch: first.epoch });
    assert!(second == expected, "the host read events ahead of the pull");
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
        r#"{"id":1,"method":"listProviders"}"#,
        r#"{"id":1,"method":"watchSessions"}"#,
    ] {
        let client = Client::connect(&engine);
        client.call(1, vendor.fetch_models())?;
        vendor.request_arrived().await?;

        client.0.receive(line.to_owned());

        assert_eq!(client.next().await?, None, "after {line}");
        vendor.request_left().await?;
        client.call(3, read_draft())?;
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

    client.call(2, read_draft())?;
    assert_eq!(client.next().await?, Some(no_draft(2)));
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
        client.watch(1, WatchRequest::WatchSessions)?;
        assert!(matches!(
            client.next().await?,
            Some(ServerFrame::Batch { id: 1, .. })
        ));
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

/// The clients of one engine with a session that `first` created.
struct Pair {
    first: Client,
    second: Client,
    session_id: String,
}

/// Id every call of [`Pair`] uses.
const CALL: i64 = 1;
/// Id of the watch of the session list each client of [`Pair`] has open.
const LIST: i64 = 2;

impl Client {
    /// The answer to `request`, passing over batches of the session list.
    async fn answer(&self, request: Request) -> Result<Result<Reply, FailureReason>, String> {
        self.call(CALL, request)
            .map_err(|error| error.to_string())?;
        loop {
            match self.next().await.map_err(|error| error.to_string())? {
                Some(ServerFrame::Result { result, .. }) => return Ok(Ok(*result)),
                Some(ServerFrame::Error { error, .. }) => return Ok(Err(error.reason)),
                Some(ServerFrame::Batch { .. }) => {}
                other => return Err(format!("no answer: {other:?}")),
            }
        }
    }

    /// The next change of the session list, asked for with a new watch or a pull.
    async fn list(&self) -> Result<SessionListFrame, Box<dyn Error>> {
        match self.next().await? {
            Some(ServerFrame::Batch {
                id: LIST,
                batch: WatchFrame::WatchSessions(list),
            }) => Ok(list),
            other => Err(format!("no session list: {other:?}").into()),
        }
    }

    /// Who controls the only session, read from a new watch.
    async fn control(&self) -> Result<SessionControl, Box<dyn Error>> {
        self.watch(LIST, WatchRequest::WatchSessions)?;
        let list = self.list().await?;
        self.cancel(LIST)?;
        match &list.sessions[..] {
            [session] => Ok(session.control),
            other => Err(format!("not one session: {other:?}").into()),
        }
    }
}

impl Pair {
    async fn open(engine: &Engine) -> Result<Self, Box<dyn Error>> {
        let first = Client::connect(engine);
        let request = CreateSessionRequest {
            directories: Vec::new(),
            settings: None,
        };
        let Ok(Reply::CreateSession(created)) =
            first.answer(Request::CreateSession(request)).await?
        else {
            return Err("no session was created".into());
        };
        assert_eq!(
            created.control,
            SessionControl::Yours,
            "the creator controls it"
        );
        Ok(Self {
            first,
            second: Client::connect(engine),
            session_id: created.id,
        })
    }

    fn read(&self) -> Request {
        Request::ListMessages(ListMessagesRequest {
            session_id: self.session_id.clone(),
        })
    }

    fn take(&self) -> Request {
        Request::TakeControl(TakeControlRequest {
            session_id: self.session_id.clone(),
        })
    }

    fn release(&self) -> Request {
        Request::ReleaseControl(ReleaseControlRequest {
            session_id: self.session_id.clone(),
        })
    }

    fn draft(&self, text: &str) -> Request {
        Request::SetDraft(SetDraftRequest {
            session_id: Some(self.session_id.clone()),
            text: text.to_owned(),
        })
    }

    /// Every change only the controlling connection may make.
    fn changes(&self, input: SendInputRequest) -> Vec<Request> {
        let session_id = || self.session_id.clone();
        vec![
            Request::SendInput(input),
            Request::SetSessionLeaf(SetSessionLeafRequest {
                session_id: session_id(),
                leaf_id: None,
            }),
            Request::SetSessionDirectories(SetSessionDirectoriesRequest {
                session_id: session_id(),
                directories: Vec::new(),
            }),
            Request::SetMessageLabel(SetMessageLabelRequest {
                session_id: session_id(),
                message_id: session_id(),
                label: String::new(),
            }),
            Request::RenameSession(RenameSessionRequest {
                id: session_id(),
                title: "t".to_owned(),
            }),
            self.draft("overwritten"),
            Request::SetSessionSettings(SetSessionSettingsRequest {
                session_id: Some(session_id()),
                settings: SessionSettings::default(),
            }),
            Request::DeleteSession(DeleteSessionRequest { id: session_id() }),
        ]
    }
}

#[tokio::test]
async fn only_the_connection_that_controls_a_session_changes_it() -> Result<(), Box<dyn Error>> {
    let chat = Chat::open().await?;
    let first = Client::connect(&chat.engine);
    let pair = Pair {
        first,
        second: Client::connect(&chat.engine),
        session_id: chat.session_id.clone(),
    };
    assert_eq!(pair.first.control().await?, SessionControl::Elsewhere);
    let taken = pair.first.answer(pair.take()).await?;
    assert!(
        matches!(
            &taken,
            Ok(Reply::TakeControl(Session {
                control: SessionControl::Yours,
                ..
            }))
        ),
        "{taken:?}"
    );
    pair.first.answer(pair.draft("half")).await?.ok();

    let read = pair.second.answer(pair.read()).await?;
    assert!(
        matches!(
            &read,
            Ok(Reply::ListMessages(tree))
                if tree.control == SessionControl::Elsewhere && tree.draft == "half"
        ),
        "reading leaves the session where it is: {read:?}"
    );
    for change in pair.changes(chat.input("answer", "hi")) {
        assert_eq!(
            pair.second.answer(change.clone()).await?,
            Err(FailureReason::SessionControlledElsewhere),
            "{change:?}"
        );
    }
    for free in [
        Request::AbortSession(AbortSessionRequest {
            session_id: pair.session_id.clone(),
        }),
        Request::GetDraft(GetDraftRequest {
            session_id: Some(pair.session_id.clone()),
        }),
        Request::SetDraft(SetDraftRequest {
            session_id: None,
            text: "new session".to_owned(),
        }),
        Request::GetSessionSettings(GetSessionSettingsRequest {
            session_id: Some(pair.session_id.clone()),
        }),
        Request::SetSessionSettings(SetSessionSettingsRequest {
            session_id: None,
            settings: SessionSettings::default(),
        }),
        Request::ListProviders,
        pair.release(),
    ] {
        let answer = pair.second.answer(free.clone()).await?;
        assert!(answer.is_ok(), "{free:?} answered {answer:?}");
    }
    assert_eq!(
        pair.first.control().await?,
        SessionControl::Yours,
        "another connection cannot release it"
    );
    chat.engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_session_taken_over_reports_it_to_the_connection_that_lost_it()
-> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let pair = Pair::open(&engine).await?;
    pair.first.watch(LIST, WatchRequest::WatchSessions)?;
    assert!(pair.first.list().await?.reset);
    pair.first.pull(LIST)?;

    pair.second.answer(pair.take()).await?.ok();

    let lost = pair.first.list().await?;
    assert_eq!(lost.sessions[0].control, SessionControl::Elsewhere);
    pair.first.pull(LIST)?;
    pair.second
        .answer(pair.draft("typed elsewhere"))
        .await?
        .ok();
    let typed = pair.first.list().await?;
    assert_eq!(typed.sessions[0].draft, "typed elsewhere");
    pair.first.pull(LIST)?;
    drop(pair.second);
    let freed = pair.first.list().await?;
    assert_eq!(freed.sessions[0].control, SessionControl::Free);
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_free_session_belongs_to_the_next_connection_that_reads_or_changes_it()
-> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let pair = Pair::open(&engine).await?;

    pair.first.answer(pair.release()).await?.ok();
    assert_eq!(pair.second.control().await?, SessionControl::Free);
    let read = pair.second.answer(pair.read()).await?;
    assert!(
        matches!(&read, Ok(Reply::ListMessages(tree)) if tree.control == SessionControl::Yours),
        "{read:?}"
    );
    pair.second.answer(pair.release()).await?.ok();
    let changed = pair.first.answer(pair.draft("mine")).await?;

    assert_eq!(changed, Ok(Reply::SetDraft));
    assert_eq!(pair.first.control().await?, SessionControl::Yours);
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn requests_of_one_connection_settle_control_in_the_order_sent() -> Result<(), Box<dyn Error>>
{
    let (_dir, engine) = open_engine().await?;
    let pair = Pair::open(&engine).await?;

    for round in 0..50 {
        let text = format!("draft {round}");
        pair.first.call(3, pair.read())?;
        pair.first.call(4, pair.draft(&text))?;
        pair.first.call(5, pair.release())?;
        for _ in 0..3 {
            let answer = pair.first.next().await?;
            assert!(
                matches!(answer, Some(ServerFrame::Result { .. })),
                "{answer:?}"
            );
        }

        assert_eq!(
            pair.first.control().await?,
            SessionControl::Free,
            "the release came last in round {round}"
        );
    }
    engine.close().await;
    Ok(())
}
