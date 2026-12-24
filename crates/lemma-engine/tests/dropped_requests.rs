//! Requests dropped before they are answered: a change that has started still finishes.

mod common;

use std::error::Error;
use std::fmt::Debug;
use std::future;
use std::task::Poll;
use std::time::Duration;

use futures::{StreamExt, stream};
use lemma_core::{
    Adapter, BoxEventStream, Message, ModelError, ModelRequest, StopReason, StreamEvent,
};
use lemma_store::session::{MessageStatus, SessionLogWriter};
use tokio::runtime::Handle;
use tokio::{task, time};

use crate::common::{TestEnv, setup, watch_events};

#[derive(Debug)]
struct Answers;

impl Adapter for Answers {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        task::yield_now().await;
        Ok(Box::pin(stream::iter([Ok(StreamEvent::Done {
            stop_reason: StopReason::Stop,
            usage: None,
        })])))
    }
}

#[tokio::test]
async fn a_rename_whose_request_is_dropped_still_reaches_the_log_and_the_list()
-> Result<(), Box<dyn Error>> {
    let env = setup(Answers, false).await?;
    let mut rename = Box::pin(env.agent.rename_session(env.session_id, "kept"));
    assert!(
        futures::poll!(&mut rename).is_pending(),
        "saving has started"
    );
    drop(rename);

    env.agent.list_messages(env.session_id).await?;

    let (logged, ..) = SessionLogWriter::load(env.session_log()).await?;
    assert_eq!(logged.title, "kept");
    let listed = env.sessions.find(env.session_id);
    assert_eq!(listed.map(|session| session.title), Some("kept".to_owned()));
    Ok(())
}

/// Polls `request` each time it wakes and drops it as soon as poll number `polls` leaves it
/// pending; `true` when it finished before that.
async fn finishes_within<R>(request: impl Future<Output = R>, polls: usize) -> bool {
    let mut request = Box::pin(request);
    let mut polled = 0;
    future::poll_fn(|cx| {
        polled += 1;
        match request.as_mut().poll(cx) {
            Poll::Ready(_) => Poll::Ready(true),
            Poll::Pending if polled == polls => Poll::Ready(false),
            Poll::Pending => Poll::Pending,
        }
    })
    .await
}

/// Polls `request` until it has started a task of its own, then drops it. The task has not run
/// yet, because the runtime of the test has one thread.
async fn drop_once_started<R: Debug>(request: impl Future<Output = R>) {
    let runtime = Handle::current().metrics();
    let tasks_before = runtime.num_alive_tasks();
    let mut request = Box::pin(request);
    future::poll_fn(|cx| match request.as_mut().poll(cx) {
        Poll::Ready(answer) => panic!("answered {answer:?} without a task"),
        Poll::Pending if runtime.num_alive_tasks() > tasks_before => Poll::Ready(()),
        Poll::Pending => Poll::Pending,
    })
    .await;
}

/// Whether the dropped input started its turn, which then has to run to its reply.
async fn runs_to_its_reply_once_started(env: &TestEnv<Answers>) -> Result<bool, Box<dyn Error>> {
    task::yield_now().await;
    let after_drop = env.agent.list_messages(env.session_id).await?.messages;
    if after_drop.is_empty() {
        return Ok(false);
    }
    let _: Vec<_> = watch_events(&env.agent, env.session_id, 0)?.collect().await;
    let messages = env.agent.list_messages(env.session_id).await?.messages;
    let settled: Vec<_> = messages.iter().map(|m| (&m.body, m.status)).collect();
    assert!(
        matches!(
            settled[..],
            [
                (Message::User { .. }, MessageStatus::Done),
                (Message::Assistant { .. }, MessageStatus::Done)
            ]
        ),
        "{settled:?}"
    );
    Ok(true)
}

#[tokio::test(flavor = "current_thread")]
async fn an_input_dropped_at_any_point_either_never_starts_or_runs_to_its_reply()
-> Result<(), Box<dyn Error>> {
    let env = setup(Answers, false).await?;
    drop_once_started(env.agent.send_input(env.request())).await;
    assert!(
        runs_to_its_reply_once_started(&env).await?,
        "the input was dropped mid-change"
    );

    for polls in 1.. {
        let env = setup(Answers, false).await?;
        if finishes_within(env.agent.send_input(env.request()), polls).await {
            break;
        }
        runs_to_its_reply_once_started(&env).await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_deletion_whose_request_is_dropped_still_deletes_the_session()
-> Result<(), Box<dyn Error>> {
    let env = setup(Answers, false).await?;
    let finished = finishes_within(env.agent.delete_session(env.session_id), 1).await;
    assert!(!finished, "the request is dropped while deleting");

    let deleted = async {
        while !env.sessions.list_sessions().is_empty() {
            task::yield_now().await;
        }
    };
    time::timeout(Duration::from_secs(10), deleted).await?;

    assert!(!env.session_log().exists());
    Ok(())
}
