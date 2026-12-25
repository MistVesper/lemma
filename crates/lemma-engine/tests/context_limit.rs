//! Turns stopped before a request is sent because the request would exceed the model's context
//! window, including the step that follows settled tool results.

mod common;

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::stream;
use serde_json::json;

use lemma_core::{
    Adapter, BoxEventStream, Failure, FailureReason, Message, ModelError, ModelRequest, StopReason,
    StreamEvent, ToolCall, Usage,
};
use lemma_engine::agent::SessionEventKind;
use lemma_store::session::MessageStatus;

use crate::common::{logged_messages, setup_with_window};

/// Answers the first step with a tool call and the second with text; the second step reports a
/// usage that pushes the next request over `window`.
#[derive(Debug)]
struct ToolThenOverWindow {
    calls: Arc<AtomicUsize>,
    input_tokens: i64,
}

impl Adapter for ToolThenOverWindow {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let events = if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            vec![
                Ok(StreamEvent::ToolCallEnd {
                    call: ToolCall::from_value("call-1", "missing_tool", json!({}), None),
                }),
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::ToolUse,
                    usage: Some(Usage {
                        input: self.input_tokens,
                        output: 0,
                        ..Usage::default()
                    }),
                }),
            ]
        } else {
            vec![
                Ok(StreamEvent::TextDelta {
                    delta: "done".into(),
                }),
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::Stop,
                    usage: None,
                }),
            ]
        };
        Ok(Box::pin(stream::iter(events)))
    }
}

#[derive(Debug)]
struct TextOnly(Arc<AtomicUsize>);

impl Adapter for TextOnly {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Box::pin(stream::iter([
            Ok(StreamEvent::TextDelta {
                delta: "done".into(),
            }),
            Ok(StreamEvent::Done {
                stop_reason: StopReason::Stop,
                usage: None,
            }),
        ])))
    }
}

fn is_context_limit(failure: &Failure) -> bool {
    failure.reason == FailureReason::ContextLimit
}

#[tokio::test]
async fn a_step_over_the_window_after_tool_results_fails_without_sending_it()
-> Result<(), Box<dyn Error>> {
    let calls = Arc::new(AtomicUsize::new(0));
    let env = setup_with_window(
        ToolThenOverWindow {
            calls: Arc::clone(&calls),
            input_tokens: 200_000,
        },
        true,
        Some(128_000),
    )
    .await?;

    let events = env.run(env.request()).await?;

    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "the second step is not sent"
    );
    let ended = match events.last().map(|event| &event.kind) {
        Some(SessionEventKind::TurnError { failure }) => failure.clone(),
        other => return Err(format!("the turn ends in an error: {other:?}").into()),
    };
    assert!(is_context_limit(&ended), "context limit: {ended:?}");
    assert!(
        ended
            .detail
            .contains("exceed the model's 128000-token context window"),
        "the failure names the window: {ended:?}"
    );
    let messages = logged_messages(&env.sessions, env.session_id).await?;
    let bodies: Vec<_> = messages.iter().map(|message| &message.body).collect();
    assert!(
        matches!(
            bodies[..],
            [
                Message::User { .. },
                Message::Assistant { .. },
                Message::ToolResult { .. },
                Message::Assistant { .. }
            ]
        ),
        "the settled tool result stays and the failed reply follows it: {messages:?}"
    );
    let failed = &messages[3];
    assert_eq!(failed.status, MessageStatus::Error, "{failed:?}");
    assert_eq!(failed.failure, Some(ended), "{failed:?}");
    assert!(
        failed.body.content().is_empty(),
        "the failed reply has no content: {failed:?}"
    );
    assert_eq!(failed.parent_id, Some(messages[2].id), "{failed:?}");
    Ok(())
}

#[tokio::test]
async fn a_step_within_the_window_is_sent() -> Result<(), Box<dyn Error>> {
    let calls = Arc::new(AtomicUsize::new(0));
    let env = setup_with_window(
        ToolThenOverWindow {
            calls: Arc::clone(&calls),
            input_tokens: 1_000,
        },
        true,
        Some(128_000),
    )
    .await?;

    let events = env.run(env.request()).await?;

    assert_eq!(calls.load(Ordering::SeqCst), 2, "both steps are sent");
    assert!(
        matches!(
            events.last().map(|event| &event.kind),
            Some(SessionEventKind::TurnDone)
        ),
        "{events:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_model_without_a_known_window_takes_a_request_of_any_size() -> Result<(), Box<dyn Error>>
{
    let calls = Arc::new(AtomicUsize::new(0));
    let env = setup_with_window(
        ToolThenOverWindow {
            calls: Arc::clone(&calls),
            input_tokens: 200_000_000,
        },
        true,
        None,
    )
    .await?;

    let events = env.run(env.request()).await?;

    assert_eq!(calls.load(Ordering::SeqCst), 2, "both steps are sent");
    assert!(
        matches!(
            events.last().map(|event| &event.kind),
            Some(SessionEventKind::TurnDone)
        ),
        "{events:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_first_request_over_the_window_fails_before_any_model_call() -> Result<(), Box<dyn Error>>
{
    let calls = Arc::new(AtomicUsize::new(0));
    let env = setup_with_window(TextOnly(Arc::clone(&calls)), false, Some(1)).await?;

    let events = env.run(env.request()).await?;

    assert_eq!(calls.load(Ordering::SeqCst), 0, "no request is sent");
    assert!(
        matches!(
            events.last().map(|event| &event.kind),
            Some(SessionEventKind::TurnError { failure }) if is_context_limit(failure)
        ),
        "{events:?}"
    );
    let messages = logged_messages(&env.sessions, env.session_id).await?;
    let bodies: Vec<_> = messages.iter().map(|message| &message.body).collect();
    assert!(
        matches!(
            bodies[..],
            [Message::User { .. }, Message::Assistant { .. }]
        ),
        "{messages:?}"
    );
    assert_eq!(messages[1].status, MessageStatus::Error, "{messages:?}");
    assert!(
        messages[1]
            .failure
            .as_ref()
            .is_some_and(|failure| failure.detail.contains("1-token context window")),
        "{messages:?}"
    );
    Ok(())
}
