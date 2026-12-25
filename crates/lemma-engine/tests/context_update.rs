//! The environment context recorded with user messages and sent to the model.

mod common;

use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use futures::stream;
use lemma_ai::{BoxEventStream, ModelError, ModelRequest, StreamEvent};
use lemma_core::{Message, StopReason};
use lemma_engine::agent::SendInputRequest;
use lemma_session::BranchTarget;

use crate::common::{DataDir, Script, logged_messages, setup};

#[derive(Debug)]
struct RecordingAdapter(Arc<Mutex<Vec<ModelRequest>>>);

impl Script for RecordingAdapter {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(req);
        Ok(Box::pin(stream::iter([
            Ok(StreamEvent::TextDelta {
                delta: "reply".to_owned(),
            }),
            Ok(StreamEvent::Done {
                stop_reason: StopReason::Stop,
                usage: None,
            }),
        ])))
    }
}

fn new_directory(parent: &Path, name: &str) -> Result<String, Box<dyn Error>> {
    let path = parent.join(name);
    fs::create_dir_all(&path)?;
    let path = dunce::canonicalize(path)?;
    Ok(path.to_str().ok_or("not UTF-8")?.to_owned())
}

/// The context sent with every user message of `request`.
fn contexts(request: &ModelRequest) -> Vec<&str> {
    request
        .messages
        .iter()
        .filter_map(|message| match message {
            Message::User { context_update, .. } => {
                Some(context_update.as_deref().unwrap_or_default())
            }
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn directories_changed_between_turns_reach_the_model_with_the_next_message()
-> Result<(), Box<dyn Error>> {
    let requests = Arc::new(Mutex::new(Vec::new()));
    let env = setup(RecordingAdapter(Arc::clone(&requests)), true).await?;
    let outside = DataDir::new();
    let first = new_directory(&outside.0, "first")?;
    let second = new_directory(&outside.0, "second")?;

    env.run(env.request()).await?;
    let first_reply = logged_messages(&env.sessions, env.session_id).await?[1].id;
    let both = [first.clone(), second.clone()];
    env.agent
        .set_session_directories(env.session_id, &both)
        .await?;
    env.run(env.request()).await?;
    env.run(SendInputRequest {
        branch: BranchTarget::Message(first_reply),
        ..env.request()
    })
    .await?;

    let requests = requests.lock().unwrap_or_else(PoisonError::into_inner);
    let bound = format!("<directories>{first}\n{second}</directories>");
    let [started, changed, branched] = &requests[..] else {
        return Err(format!("not three requests: {requests:?}").into());
    };
    assert!(!contexts(started)[0].contains(&bound), "{started:?}");
    for request in [changed, branched] {
        let sent = contexts(request);
        assert_eq!(sent.len(), 2, "{request:?}");
        assert_eq!(sent[0], contexts(started)[0], "history stays as sent");
        assert!(sent[1].contains(&bound), "{request:?}");
        assert_eq!(request.system_prompt, started.system_prompt);
    }
    Ok(())
}
