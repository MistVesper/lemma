use std::collections::VecDeque;
use std::env;
use std::error::Error;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::DateTime;
use futures::{StreamExt, stream};
use lemma_engine::agent::{AgentLoop, LoopError, TurnEvent, TurnInput};
use lemma_engine::db;
use lemma_engine::model::{
    Adapter, ApiFormat, BoxEventStream, ContentBlock, Message, ModelError, ModelRequest, StopReason, StreamEvent,
    TextContent, ToolCall,
};
use lemma_engine::session::{LastModel, Message as StoredMessage, MessageStatus, SessionService};
use lemma_engine::tool::{CancelToken, LocalExecEnv};
use serde_json::Value;
use sqlx::SqlitePool;
use uuid::Uuid;

/// The events of one model step; an `Err` fails the stream at that point.
pub(crate) type Script = Vec<Result<StreamEvent, String>>;

pub(crate) type Requests = Arc<Mutex<Vec<ModelRequest>>>;

/// Replays one script per step, and an empty stream once the scripts run out; a script cut off before `Done` or
/// an error then stalls like a hung connection. Records every request.
pub(crate) struct Scripted {
    scripts: Mutex<VecDeque<Script>>,
    requests: Requests,
}

impl Scripted {
    pub(crate) fn new(scripts: Vec<Script>, requests: Requests) -> Self {
        Self { scripts: Mutex::new(scripts.into()), requests }
    }
}

impl Adapter for Scripted {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.requests.lock().unwrap().push(req);
        let script = self.scripts.lock().unwrap().pop_front().unwrap_or_default();
        let stalls = script.last().is_some_and(|event| !matches!(event, Ok(StreamEvent::Done { .. }) | Err(_)));
        let events = stream::iter(script).map(|event| event.map_err(ModelError::new));
        Ok(if stalls { Box::pin(events.chain(stream::pending())) } else { Box::pin(events) })
    }
}

/// A session in a fresh database and a loop over it, without tools, whose model replays scripts.
pub(crate) struct Fixture {
    pub(crate) db: SqlitePool,
    pub(crate) sessions: SessionService,
    pub(crate) session_id: Uuid,
    pub(crate) agent_loop: AgentLoop<Scripted>,
    requests: Requests,
}

impl Fixture {
    pub(crate) async fn new(scripts: Vec<Script>) -> Result<Self, Box<dyn Error>> {
        let db = db::in_memory().await?;
        let sessions = SessionService::new(db.clone());
        let session_id = sessions.create(None).await?.id;
        let requests = Requests::default();
        let env = LocalExecEnv::open(&env::temp_dir(), CancelToken::new()).await?;
        let agent_loop =
            AgentLoop::new(sessions.clone(), Scripted::new(scripts, Arc::clone(&requests)), Vec::new(), env);
        Ok(Self { db, sessions, session_id, agent_loop, requests })
    }

    /// A user message "hello" continuing the session at its root, with tool calling.
    pub(crate) fn input(&self) -> TurnInput {
        TurnInput {
            session_id: self.session_id,
            user_message_id: Uuid::new_v4(),
            parent_id: None,
            user_message: Message::User { content: vec![text_block("hello")] },
            model: LastModel { provider_id: Uuid::new_v4(), model: "m".into() },
            api_format: ApiFormat::OpenAiCompatible,
            tool_calling: true,
            system_prompt: None,
        }
    }

    /// Runs `input` to its end and returns the result with every event.
    pub(crate) async fn run(&self, input: TurnInput) -> (Result<(), LoopError>, Vec<TurnEvent>) {
        let events = Mutex::new(Vec::new());
        let result =
            self.agent_loop.run_turn(input, &|event| events.lock().unwrap().push(event), &CancelToken::new()).await;
        (result, events.into_inner().unwrap())
    }

    pub(crate) async fn messages(&self) -> Result<Vec<StoredMessage>, Box<dyn Error>> {
        Ok(self.sessions.all_messages(self.session_id).await?)
    }

    pub(crate) async fn leaf_id(&self) -> Result<Option<Uuid>, Box<dyn Error>> {
        Ok(self.sessions.find(self.session_id).await?.and_then(|session| session.leaf_id))
    }

    pub(crate) fn requests(&self) -> Vec<ModelRequest> {
        self.requests.lock().unwrap().clone()
    }

    /// Stores a settled message under `parent_id` and returns its id; creation times rise with every call.
    pub(crate) async fn store(&self, parent_id: Option<Uuid>, body: Message) -> Result<Uuid, Box<dyn Error>> {
        static NEXT_MILLIS: AtomicI64 = AtomicI64::new(1_700_000_000_000);
        let at = DateTime::from_timestamp_millis(NEXT_MILLIS.fetch_add(1, Ordering::Relaxed)).unwrap();
        let id = Uuid::new_v4();
        self.sessions
            .append_message(StoredMessage {
                id,
                session_id: self.session_id,
                parent_id,
                body,
                status: MessageStatus::Done,
                error: None,
                provider_id: None,
                model: None,
                api_format: None,
                label: None,
                created_at: at,
                updated_at: at,
            })
            .await?;
        Ok(id)
    }
}

pub(crate) fn text_block(text: &str) -> ContentBlock {
    ContentBlock::Text(TextContent { text: text.to_owned() })
}

pub(crate) fn call(id: &str, name: &str, arguments: Value) -> ToolCall {
    ToolCall { id: id.to_owned(), name: name.to_owned(), arguments, started_at: None, finished_at: None }
}

pub(crate) fn text(delta: &str) -> Result<StreamEvent, String> {
    Ok(StreamEvent::TextDelta { delta: delta.to_owned() })
}

pub(crate) fn thinking(delta: &str) -> Result<StreamEvent, String> {
    Ok(StreamEvent::ThinkingDelta { delta: delta.to_owned() })
}

pub(crate) fn tool_end(id: &str, name: &str, arguments: Value) -> Result<StreamEvent, String> {
    Ok(StreamEvent::ToolCallEnd { call: call(id, name, arguments) })
}

pub(crate) fn done(stop_reason: StopReason) -> Result<StreamEvent, String> {
    Ok(StreamEvent::Done { stop_reason, usage: None })
}
