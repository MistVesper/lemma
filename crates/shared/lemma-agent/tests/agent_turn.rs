//! Session runs, watching, steering, follow-up queueing, and cancellation over migrated domains.

use std::env;
use std::error::Error;
use std::fmt::Debug;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use futures::{StreamExt, stream};
use lemma_adapter::{HttpTransport, ReqwestTransport};
use lemma_agent::{
    Agent, AgentError, BranchTarget, InputDelivery, InputDisposition, QueueDelivery,
    RequestOptions, SendInputRequest, SessionEvent, SessionEventKind, WebSearchMode,
};
use lemma_core::{ContentBlock, Message, StopReason, StreamEvent, TextContent, ToolCall};
use lemma_model::{
    Adapter, ApiFormat, BoxEventStream, Connector, Endpoint, ModelError, ModelRequest,
    OpenaiBoolFeature, OpenaiChatFeatures,
};
use lemma_provider::{
    CreateProviderInput, ModelFeatures, ProviderModel, ProviderService, UpdateWebInput,
    WebProviderKind,
};
use lemma_session::{SessionError, SessionService};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tokio::sync::Notify;
use uuid::Uuid;

type Requests = Arc<Mutex<Vec<ModelRequest>>>;

#[derive(Debug)]
struct RecordingAdapter {
    requests: Requests,
    call: Value,
}

impl Adapter for RecordingAdapter {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let mut requests = self.requests.lock().unwrap_or_else(|e| e.into_inner());
        let first = requests.is_empty();
        requests.push(req);
        let events = if first {
            vec![
                Ok(StreamEvent::ToolCallEnd {
                    call: ToolCall {
                        id: "call-1".into(),
                        name: self.call["name"].as_str().unwrap_or_default().into(),
                        arguments: self.call["arguments"].clone(),
                        replay: None,
                    },
                }),
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::ToolUse,
                    usage: None,
                }),
            ]
        } else {
            vec![Ok(StreamEvent::Done {
                stop_reason: StopReason::Stop,
                usage: None,
            })]
        };
        Ok(Box::pin(stream::iter(events)))
    }
}

#[derive(Debug)]
struct RecordingConnector {
    requests: Requests,
    call: Value,
}

impl Connector for RecordingConnector {
    type Adapter = RecordingAdapter;

    fn connect(&self, _endpoint: Endpoint) -> RecordingAdapter {
        RecordingAdapter {
            requests: Arc::clone(&self.requests),
            call: self.call.clone(),
        }
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(vec![])
    }
}

#[derive(Debug)]
struct StalledAdapter;

impl Adapter for StalledAdapter {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let head = stream::iter([
            Ok(StreamEvent::TextStart),
            Ok(StreamEvent::TextDelta {
                delta: "partial".into(),
            }),
        ]);
        Ok(Box::pin(head.chain(stream::pending())))
    }
}

#[derive(Debug)]
struct StalledConnector;

impl Connector for StalledConnector {
    type Adapter = StalledAdapter;

    fn connect(&self, _endpoint: Endpoint) -> StalledAdapter {
        StalledAdapter
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(vec![])
    }
}

struct Setup {
    provider_id: Uuid,
    sessions: SessionService,
    providers: Arc<ProviderService<RecordingConnector>>,
    requests: Requests,
    _data: TempDir,
}

impl Setup {
    async fn new(db: SqlitePool, call: Value) -> Result<Self, Box<dyn Error>> {
        Self::with_model(db, call, true).await
    }

    async fn with_model(
        db: SqlitePool,
        call: Value,
        tool_calling: bool,
    ) -> Result<Self, Box<dyn Error>> {
        let data = TempDir::new("data")?;
        let requests = Requests::default();
        let providers = ProviderService::new(
            db.clone(),
            "test-secret-key",
            RecordingConnector {
                requests: Arc::clone(&requests),
                call,
            },
        );
        let provider_id = providers
            .create(CreateProviderInput {
                api_format: ApiFormat::OpenAiCompatible,
                identifier: "main".to_owned(),
                name: "Main".to_owned(),
                base_url: "https://api.example.com/v1".to_owned(),
                api_key: "sk-test".to_owned(),
                api_path: String::new(),
                models_path: String::new(),
                models: vec![ProviderModel {
                    id: "model-a".to_owned(),
                    name: "model-a".to_owned(),
                    enabled: true,
                    context_window: None,
                    vendor: String::new(),
                    release_date: String::new(),
                    features: ModelFeatures::OpenaiChat(Box::new(OpenaiChatFeatures {
                        tools: tool_calling,
                        stream_include_usage: true,
                        enable_thinking: Some(OpenaiBoolFeature {
                            default_value: Some(true),
                        }),
                        ..Default::default()
                    })),
                }],
            })
            .await?
            .id;
        Ok(Self {
            provider_id,
            sessions: SessionService::new(db, &data.0),
            providers: Arc::new(providers),
            requests,
            _data: data,
        })
    }

    fn agent(&self, workspaces_dir: PathBuf) -> Agent<RecordingConnector> {
        Agent::new(
            self.sessions.clone(),
            Arc::clone(&self.providers),
            workspaces_dir,
            None,
        )
    }

    fn agent_with_web(&self, workspaces_dir: PathBuf) -> Agent<RecordingConnector> {
        Agent::new(
            self.sessions.clone(),
            Arc::clone(&self.providers),
            workspaces_dir,
            Some(ReqwestTransport::new()),
        )
    }

    fn request(&self, session_id: Uuid) -> SendInputRequest {
        SendInputRequest {
            session_id,
            provider_id: self.provider_id,
            model: "model-a".to_owned(),
            content: "look around".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            options: RequestOptions::None,
        }
    }

    fn requests(&self) -> Vec<ModelRequest> {
        self.requests
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

async fn run_and_watch<C: Connector, T: HttpTransport + Debug>(
    agent: &Agent<C, T>,
    req: SendInputRequest,
) -> Result<Vec<SessionEvent>, AgentError> {
    let session_id = req.session_id;
    agent.send_input(req).await?;
    Ok(agent.watch_session(session_id, 0).await?.collect().await)
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Result<Self, Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-agent-{name}-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read_marker() -> Value {
    json!({ "name": "read_file", "arguments": { "path": "marker.txt" } })
}

#[tokio::test]
async fn a_model_without_tool_calling_gets_no_workspace_tools_and_runs_none()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("no-tools")?;
    let db = lemma_db::in_memory().await?;
    let setup = Setup::with_model(db, read_marker(), false).await?;
    let session_id = setup.sessions.create(None).await?.id;
    let agent = setup.agent(workspaces.0.clone());

    let idle_watch: Vec<_> = agent.watch_session(session_id, 0).await?.collect().await;
    assert!(
        idle_watch.is_empty(),
        "untouched session yields immediate EOF"
    );

    let events = run_and_watch(&agent, setup.request(session_id)).await?;

    let requests = setup.requests();
    assert_eq!(requests.len(), 1, "single model step");
    assert!(requests[0].tools.is_empty(), "one request without tools");
    assert!(
        matches!(
            events.first().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnStarted { .. })
        ),
        "starts with TurnStarted: {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event.kind, SessionEventKind::StepStarted { .. })),
        "includes StepStarted: {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event.kind, SessionEventKind::ToolCallStarted { .. })),
        "the requested tool does not run"
    );
    let messages = setup.sessions.all_messages(session_id).await?;
    let roles: Vec<&str> = messages.iter().map(|m| m.role()).collect();
    assert_eq!(roles, ["user", "assistant"], "stored roles");
    Ok(())
}

#[tokio::test]
async fn a_web_transport_adds_web_tools_following_enabled_backends() -> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("web")?;
    let db = lemma_db::in_memory().await?;
    let setup = Setup::new(db.clone(), read_marker()).await?;
    let s1 = setup.sessions.create(None).await?.id;
    let agent = setup.agent_with_web(workspaces.0.clone());
    let _ = run_and_watch(&agent, setup.request(s1)).await?;
    let mut names: Vec<_> = setup.requests()[0]
        .tools
        .iter()
        .map(|t| t.name.clone())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["bash", "read_file", "web_fetch", "write_file"],
        "default native fetch"
    );

    for provider in setup.providers.list_web().await? {
        if provider.kind != WebProviderKind::Native {
            setup
                .providers
                .update_web(
                    provider.id,
                    UpdateWebInput {
                        api_key: Some("web-test-key".to_owned()),
                        enabled: Some(true),
                    },
                )
                .await?;
        }
    }
    setup
        .requests
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
    let s2 = setup.sessions.create(None).await?.id;
    let _ = run_and_watch(&agent, setup.request(s2)).await?;
    let offered = &setup.requests()[0].tools;
    let mut names: Vec<_> = offered.iter().map(|t| t.name.clone()).collect();
    names.sort();
    assert_eq!(
        names,
        ["bash", "read_file", "web_fetch", "web_search", "write_file"],
        "search added when enabled"
    );
    let search = offered
        .iter()
        .find(|t| t.name == "web_search")
        .ok_or("missing")?;
    assert!(
        search.description.contains("Exa"),
        "description names active backend"
    );

    for provider in setup.providers.list_web().await? {
        setup
            .providers
            .update_web(
                provider.id,
                UpdateWebInput {
                    api_key: None,
                    enabled: Some(false),
                },
            )
            .await?;
    }
    setup
        .requests
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
    let s3 = setup.sessions.create(None).await?.id;
    let _ = run_and_watch(&agent, setup.request(s3)).await?;
    let mut names: Vec<_> = setup.requests()[0]
        .tools
        .iter()
        .map(|t| t.name.clone())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["bash", "read_file", "write_file"],
        "web tools omitted when disabled"
    );

    sqlx::query("DROP TABLE web_providers").execute(&db).await?;
    assert!(
        matches!(
            agent.send_input(setup.request(s2)).await,
            Err(AgentError::Provider(_))
        ),
        "broken web_providers fails send_input"
    );
    Ok(())
}

#[tokio::test]
async fn a_bound_session_runs_its_tools_in_its_directory_and_rejects_missing_ones()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("workspaces")?;
    let bound = TempDir::new("bound")?;
    fs::write(bound.0.join("marker.txt"), "here")?;
    let db = lemma_db::in_memory().await?;
    let setup = Setup::new(db, read_marker()).await?;
    let session = setup.sessions.create(Some(&bound.0)).await?;
    let Some(directory) = session.directory else {
        return Err("the session stores its directory".into());
    };
    let agent = setup.agent(workspaces.0.clone());
    let _ = run_and_watch(&agent, setup.request(session.id)).await?;
    let prompt = setup.requests()[0]
        .system_prompt
        .clone()
        .unwrap_or_default();
    assert!(
        prompt.contains(&directory) && prompt.contains(env::consts::OS),
        "system prompt describes directory and OS"
    );
    let messages = setup.sessions.all_messages(session.id).await?;
    let tool_pair = messages.iter().find_map(|m| match &m.body.0 {
        Message::ToolResult {
            content, details, ..
        } => match content.first() {
            Some(ContentBlock::Text(TextContent { text })) => Some((text.clone(), details.clone())),
            _ => None,
        },
        _ => None,
    });
    assert_eq!(
        tool_pair,
        Some(("here".to_owned(), Some(json!({ "path": "marker.txt" })))),
        "tool ran in bound dir with raw content and structured details"
    );
    assert!(
        !workspaces.0.join(session.id.to_string()).exists(),
        "no generated workspace for bound session"
    );

    let gone = TempDir::new("gone")?;
    let s2 = setup.sessions.create(Some(&gone.0)).await?;
    drop(gone);
    let started = agent.send_input(setup.request(s2.id)).await;
    assert!(
        matches!(started, Err(AgentError::DirectoryNotFound(_))),
        "missing bound directory rejected"
    );
    Ok(())
}

#[tokio::test]
async fn send_input_and_watch_validate_inputs_missing_entities_broken_stores_and_bad_workspaces()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("workspaces")?;
    let file = workspaces.0.join("file");
    fs::write(&file, "x")?;
    let db = lemma_db::in_memory().await?;
    let setup = Setup::new(db.clone(), read_marker()).await?;
    let session_id = setup.sessions.create(None).await?.id;
    let agent = setup.agent(workspaces.0.clone());

    assert!(
        matches!(
            agent
                .send_input(SendInputRequest {
                    content: "   ".to_owned(),
                    ..setup.request(session_id)
                })
                .await,
            Err(AgentError::ContentRequired)
        ),
        "blank content rejected"
    );
    assert!(
        matches!(
            agent
                .send_input(SendInputRequest {
                    model: "   ".to_owned(),
                    ..setup.request(session_id)
                })
                .await,
            Err(AgentError::ModelRequired)
        ),
        "blank model rejected"
    );
    assert!(
        matches!(
            agent
                .send_input(SendInputRequest {
                    provider_id: Uuid::new_v4(),
                    ..setup.request(session_id)
                })
                .await,
            Err(AgentError::ProviderNotFound)
        ),
        "missing provider rejected"
    );

    let unowned = Uuid::new_v4();
    assert!(
        matches!(
            agent.send_input(setup.request(unowned)).await,
            Err(AgentError::SessionNotFound)
        ),
        "missing session rejected on send_input"
    );
    assert!(
        matches!(
            agent.watch_session(unowned, 0).await,
            Err(AgentError::SessionNotFound)
        ),
        "missing session rejected on watch_session"
    );
    assert!(
        !workspaces.0.join(unowned.to_string()).exists(),
        "no workspace created for missing session"
    );

    assert!(
        matches!(
            setup
                .agent(file)
                .send_input(setup.request(session_id))
                .await,
            Err(AgentError::Workspace(_))
        ),
        "bad workspace path rejected"
    );

    sqlx::query("DROP TABLE session_index").execute(&db).await?;
    assert!(
        matches!(
            agent.send_input(setup.request(Uuid::new_v4())).await,
            Err(AgentError::Store(_))
        ),
        "dropped tables report store error"
    );
    Ok(())
}

#[tokio::test]
async fn watch_session_replays_by_after_seq_terminates_when_idle_and_cleans_up_on_remove()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("live")?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db.clone(), &workspaces.0);
    let providers = Arc::new(ProviderService::new(
        db,
        "test-secret-key",
        StalledConnector,
    ));
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "stalled".to_owned(),
            name: "Stalled".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: Vec::new(),
        })
        .await?
        .id;
    let session_id = sessions.create(None).await?.id;
    let agent: Agent<_> = Agent::new(sessions, providers, workspaces.0.clone(), None);

    let started = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "wait".to_owned(),
            delivery: InputDelivery::Steer,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            options: RequestOptions::None,
        })
        .await?;
    assert_eq!(
        started.disposition,
        InputDisposition::Started,
        "steer on idle starts immediately"
    );

    let mut live = Box::pin(agent.watch_session(session_id, 0).await?);
    let mut second_seq = 0;
    while let Some(event) = live.next().await {
        if matches!(event.kind, SessionEventKind::TextDelta { .. }) {
            second_seq = event.seq - 1;
            break;
        }
    }

    let mut from_zero = Box::pin(agent.watch_session(session_id, 0).await?);
    let mut from_after = Box::pin(agent.watch_session(session_id, second_seq).await?);

    agent.abort_session(Uuid::new_v4());
    agent.abort_session(session_id);

    let replayed: Vec<_> = from_zero.as_mut().collect().await;
    let tail: Vec<_> = from_after.as_mut().collect().await;
    assert!(
        matches!(
            replayed.first().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnStarted { .. })
        ),
        "after_seq 0 replays TurnStarted: {replayed:?}"
    );
    assert!(
        matches!(
            replayed.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnAborted)
        ),
        "abort terminates stream with TurnAborted: {replayed:?}"
    );
    assert_eq!(
        tail.len() + usize::try_from(second_seq)?,
        replayed.len(),
        "after_seq skips already-seen events"
    );

    let last_seq = replayed.last().map_or(0, |ev| ev.seq);
    let idle_replay: Vec<_> = agent.watch_session(session_id, 0).await?.collect().await;
    assert_eq!(
        idle_replay.len(),
        replayed.len(),
        "idle session replays latest completed run and terminates cleanly"
    );
    let caught_up: Vec<_> = agent
        .watch_session(session_id, last_seq)
        .await?
        .collect()
        .await;
    assert!(
        caught_up.is_empty(),
        "caught-up after_seq on idle session returns immediate EOF"
    );

    agent.remove_session(session_id);
    let removed_watch: Vec<_> = agent.watch_session(session_id, 0).await?.collect().await;
    assert!(
        removed_watch.is_empty(),
        "remove_session clears retained run buffer"
    );
    Ok(())
}

#[tokio::test]
async fn mid_turn_persistence_failure_clears_queued_items_and_emits_turn_error()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("mid-turn-fail")?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db.clone(), &workspaces.0);
    let providers = Arc::new(ProviderService::new(
        db.clone(),
        "test-secret-key",
        StalledConnector,
    ));
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "stalled".to_owned(),
            name: "Stalled".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: Vec::new(),
        })
        .await?
        .id;
    let session_id = sessions.create(None).await?.id;
    let agent: Agent<_> = Agent::new(sessions, providers, workspaces.0.clone(), None);

    agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "trigger store failure".to_owned(),
            delivery: InputDelivery::FollowUp,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            options: RequestOptions::None,
        })
        .await?;
    let mut live = Box::pin(agent.watch_session(session_id, 0).await?);

    let mut events = Vec::new();
    while let Some(event) = live.next().await {
        if matches!(event.kind, SessionEventKind::TextDelta { .. }) {
            agent
                .send_input(SendInputRequest {
                    session_id,
                    provider_id,
                    model: "model-a".to_owned(),
                    content: "queued".to_owned(),
                    delivery: InputDelivery::FollowUp,
                    branch: BranchTarget::ActiveLeaf,
                    web_search_mode: WebSearchMode::Unspecified,
                    options: RequestOptions::None,
                })
                .await?;
            sqlx::query("DROP TABLE session_index").execute(&db).await?;
            agent.abort_session(session_id);
        }
        events.push(event);
    }

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnError { .. })
        ),
        "store failure during settle emits TurnError: {events:?}"
    );
    Ok(())
}

#[tokio::test]
async fn busy_session_rejects_start_and_explicit_branch_and_clears_active_message_id()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("busy")?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db.clone(), &workspaces.0);
    let providers = Arc::new(ProviderService::new(
        db,
        "test-secret-key",
        StalledConnector,
    ));
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "stalled".to_owned(),
            name: "Stalled".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: Vec::new(),
        })
        .await?
        .id;
    let session_id = sessions.create(None).await?.id;
    let agent: Agent<_> = Agent::new(sessions, providers, workspaces.0.clone(), None);

    assert_eq!(
        agent.active_message_id(session_id),
        None,
        "idle before start"
    );

    let failed = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id: Uuid::new_v4(),
            model: "model-a".to_owned(),
            content: "first".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            options: RequestOptions::None,
        })
        .await;
    assert!(
        matches!(failed, Err(AgentError::ProviderNotFound)),
        "startup failure reported"
    );
    assert_eq!(
        agent.active_message_id(session_id),
        None,
        "idle after startup failure"
    );

    let started = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "running".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            options: RequestOptions::None,
        })
        .await?;
    assert_eq!(
        agent.active_message_id(session_id),
        Some(started.message_id),
        "active_message_id tracks running user message"
    );

    let mut live = Box::pin(agent.watch_session(session_id, 0).await?);
    let _ = live.next().await;

    let busy_start = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "second".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            options: RequestOptions::None,
        })
        .await;
    assert!(
        matches!(busy_start, Err(AgentError::SessionBusy)),
        "Start while running rejected with SessionBusy"
    );

    let busy_branch = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "branched steer".to_owned(),
            delivery: InputDelivery::Steer,
            branch: BranchTarget::Root,
            web_search_mode: WebSearchMode::Unspecified,
            options: RequestOptions::None,
        })
        .await;
    assert!(
        matches!(busy_branch, Err(AgentError::SessionBusy)),
        "explicit branch while running rejected with SessionBusy"
    );

    agent.abort_session(session_id);
    let _: Vec<_> = live.collect().await;
    assert_eq!(
        agent.active_message_id(session_id),
        None,
        "turn completion clears active_message_id"
    );
    Ok(())
}

#[derive(Debug)]
struct SteerAndFollowUpAdapter {
    step: AtomicUsize,
    gate: Arc<Notify>,
    seen_contexts: Arc<Mutex<Vec<Vec<String>>>>,
}

impl Adapter for SteerAndFollowUpAdapter {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let step = self.step.fetch_add(1, Ordering::SeqCst);
        let texts: Vec<String> = req.messages.iter().map(Message::visible_text).collect();
        self.seen_contexts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(texts);
        match step {
            0 => {
                let cmd = if cfg!(windows) {
                    "echo chunk1&& for /L %i in (1,1,60) do @if not exist go ping -n 2 127.0.0.1 >nul"
                } else {
                    "echo chunk1; i=0; while [ ! -e go ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done"
                };
                Ok(Box::pin(stream::iter([
                    Ok(StreamEvent::ToolCallEnd {
                        call: ToolCall {
                            id: "t1".into(),
                            name: "bash".into(),
                            arguments: json!({ "command": cmd }),
                            replay: None,
                        },
                    }),
                    Ok(StreamEvent::ToolCallEnd {
                        call: ToolCall {
                            id: "t2".into(),
                            name: "write_file".into(),
                            arguments: json!({ "path": "skipped.txt", "content": "nope" }),
                            replay: None,
                        },
                    }),
                    Ok(StreamEvent::Done {
                        stop_reason: StopReason::ToolUse,
                        usage: None,
                    }),
                ])))
            }
            1 => {
                let gate = Arc::clone(&self.gate);
                let s = stream::once(async {
                    Ok(StreamEvent::TextDelta {
                        delta: "steered reply".into(),
                    })
                })
                .chain(stream::once(async move {
                    gate.notified().await;
                    Ok(StreamEvent::Done {
                        stop_reason: StopReason::Stop,
                        usage: None,
                    })
                }));
                Ok(Box::pin(s))
            }
            2 => Ok(Box::pin(stream::iter([
                Ok(StreamEvent::TextDelta {
                    delta: "mid-text steered reply".into(),
                }),
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::Stop,
                    usage: None,
                }),
            ]))),
            _ => Ok(Box::pin(stream::iter([
                Ok(StreamEvent::TextDelta {
                    delta: "follow-up reply".into(),
                }),
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::Stop,
                    usage: None,
                }),
            ]))),
        }
    }
}

#[derive(Debug)]
struct SteerConnector(Arc<SteerAndFollowUpAdapter>);

impl Connector for SteerConnector {
    type Adapter = SharedSteerAdapter;

    fn connect(&self, _endpoint: Endpoint) -> SharedSteerAdapter {
        SharedSteerAdapter(Arc::clone(&self.0))
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(vec![])
    }
}

#[derive(Debug)]
struct SharedSteerAdapter(Arc<SteerAndFollowUpAdapter>);

impl Adapter for SharedSteerAdapter {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.0.stream(req).await
    }
}

#[tokio::test]
async fn steer_skips_remaining_tools_interrupts_text_stream_and_chains_follow_up()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new("steer")?;
    let workspaces = data.0.join("workspaces");
    let db = lemma_db::in_memory().await?;
    let gate = Arc::new(Notify::new());
    let seen_contexts = Arc::new(Mutex::new(Vec::new()));
    let adapter = Arc::new(SteerAndFollowUpAdapter {
        step: AtomicUsize::new(0),
        gate: Arc::clone(&gate),
        seen_contexts: Arc::clone(&seen_contexts),
    });
    let sessions = SessionService::new(db.clone(), &data.0);
    let providers = Arc::new(ProviderService::new(
        db,
        "test-secret-key",
        SteerConnector(adapter),
    ));
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "steer-p".to_owned(),
            name: "SteerP".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![ProviderModel::simple(
                "m",
                ApiFormat::OpenAiCompatible,
                true,
            )],
        })
        .await?
        .id;
    let session_id = sessions.create(None).await?.id;
    let agent: Agent<_> = Agent::new(sessions.clone(), providers, workspaces.clone(), None);

    agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "m".to_owned(),
            content: "initial task".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            options: RequestOptions::None,
        })
        .await?;

    let mut watch = Box::pin(agent.watch_session(session_id, 0).await?);
    let mut events = Vec::new();
    let mut steered_mid_tool = false;
    let mut steered_mid_text = false;

    while let Some(ev) = watch.next().await {
        if !steered_mid_tool
            && matches!(&ev.kind, SessionEventKind::ToolCallUpdated { output_delta, .. } if output_delta.contains("chunk1"))
        {
            steered_mid_tool = true;
            let follow = agent
                .send_input(SendInputRequest {
                    session_id,
                    provider_id,
                    model: "m".to_owned(),
                    content: "run after".to_owned(),
                    delivery: InputDelivery::FollowUp,
                    branch: BranchTarget::ActiveLeaf,
                    web_search_mode: WebSearchMode::Unspecified,
                    options: RequestOptions::None,
                })
                .await?;
            let steer = agent
                .send_input(SendInputRequest {
                    session_id,
                    provider_id,
                    model: "m".to_owned(),
                    content: "pivot now".to_owned(),
                    delivery: InputDelivery::Steer,
                    branch: BranchTarget::ActiveLeaf,
                    web_search_mode: WebSearchMode::Unspecified,
                    options: RequestOptions::None,
                })
                .await?;
            assert_eq!(
                follow.disposition,
                InputDisposition::QueuedFollowUp,
                "follow-up disposition"
            );
            assert_eq!(
                steer.disposition,
                InputDisposition::QueuedSteer,
                "steer disposition"
            );
            fs::write(workspaces.join(session_id.to_string()).join("go"), "")?;
        }
        if !steered_mid_text
            && matches!(&ev.kind, SessionEventKind::TextDelta { content, .. } if content == "steered reply")
        {
            steered_mid_text = true;
            agent
                .send_input(SendInputRequest {
                    session_id,
                    provider_id,
                    model: "m".to_owned(),
                    content: "one more steer".to_owned(),
                    delivery: InputDelivery::Steer,
                    branch: BranchTarget::ActiveLeaf,
                    web_search_mode: WebSearchMode::Unspecified,
                    options: RequestOptions::None,
                })
                .await?;
            gate.notify_one();
        }
        events.push(ev);
    }

    assert!(
        !workspaces
            .join(session_id.to_string())
            .join("skipped.txt")
            .exists(),
        "skipped tool call t2 did not write file"
    );
    assert!(
        events.iter().any(|ev| matches!(
            &ev.kind,
            SessionEventKind::QueueUpdated { items }
                if items.len() == 2
                    && items[0].delivery == QueueDelivery::Steer
                    && items[1].delivery == QueueDelivery::FollowUp
        )),
        "QueueUpdated orders Steer ahead of FollowUp: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(
            &ev.kind,
            SessionEventKind::ToolCallFinished { call_id, content, is_error: true, details: None }
                if call_id == "t2" && content == "Skipped due to user steering."
        )),
        "skipped sibling tool emits skipped ToolCallFinished: {events:?}"
    );
    let turn_dones = events
        .iter()
        .filter(|ev| matches!(ev.kind, SessionEventKind::TurnDone))
        .count();
    assert_eq!(
        turn_dones, 2,
        "TurnDone emitted after steered turn finishes and after follow-up finishes"
    );

    let seqs: Vec<u64> = events.iter().map(|ev| ev.seq).collect();
    let expected_seqs: Vec<u64> = (1..=u64::try_from(events.len())?).collect();
    assert_eq!(
        seqs, expected_seqs,
        "monotonic 1-based seq across entire run"
    );

    let contexts = seen_contexts
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    assert_eq!(contexts.len(), 4, "4 model steps executed");
    assert!(
        contexts[1]
            .iter()
            .any(|t| t == "Skipped due to user steering."),
        "step 2 sees skipped tool result: {:?}",
        contexts[1]
    );
    assert_eq!(
        contexts[1].last().map(String::as_str),
        Some("pivot now"),
        "step 2 ends with mid-tool steered user message"
    );
    assert_eq!(
        contexts[2].last().map(String::as_str),
        Some("one more steer"),
        "step 3 ends with mid-text steered user message"
    );
    assert_eq!(
        contexts[3].last().map(String::as_str),
        Some("run after"),
        "step 4 runs follow-up turn after TurnDone"
    );
    Ok(())
}

#[tokio::test]
async fn branch_targets_route_history_and_reject_invalid_targets() -> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("branching")?;
    let db = lemma_db::in_memory().await?;
    let setup = Setup::with_model(db, read_marker(), false).await?;
    let session_id = setup.sessions.create(None).await?.id;
    let agent = setup.agent(workspaces.0.clone());

    let first_events = run_and_watch(
        &agent,
        SendInputRequest {
            content: "turn one".to_owned(),
            ..setup.request(session_id)
        },
    )
    .await?;
    assert!(
        matches!(
            first_events.first().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnStarted {
                parent_id: None,
                ..
            })
        ),
        "first turn is at root: {first_events:?}"
    );
    let first_messages = setup.sessions.all_messages(session_id).await?;
    let first_user_id = first_messages[0].id;
    let first_assistant_id = first_messages[1].id;

    let root_events = run_and_watch(
        &agent,
        SendInputRequest {
            content: "root two".to_owned(),
            branch: BranchTarget::Root,
            ..setup.request(session_id)
        },
    )
    .await?;
    assert!(
        matches!(
            root_events.first().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnStarted {
                parent_id: None,
                ..
            })
        ),
        "Root branch has None parent: {root_events:?}"
    );
    assert!(
        root_events[0].seq > first_events.last().map_or(0, |ev| ev.seq),
        "second run continues monotonic seq counter"
    );

    let branch_events = run_and_watch(
        &agent,
        SendInputRequest {
            content: "branch off assistant".to_owned(),
            branch: BranchTarget::Message(first_assistant_id),
            ..setup.request(session_id)
        },
    )
    .await?;
    assert!(
        matches!(
            branch_events.first().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnStarted {
                parent_id: Some(parent),
                ..
            }) if *parent == first_assistant_id
        ),
        "Message branch attaches under first_assistant_id: {branch_events:?}"
    );

    let requests = setup.requests();
    assert_eq!(requests.len(), 3, "three turns ran");
    assert_eq!(
        requests[1]
            .messages
            .iter()
            .map(Message::visible_text)
            .collect::<Vec<_>>(),
        ["root two"],
        "Root branch omits prior history"
    );
    assert_eq!(
        requests[2]
            .messages
            .iter()
            .map(Message::visible_text)
            .collect::<Vec<_>>(),
        ["turn one", "branch off assistant"],
        "Message branch includes only first turn path"
    );

    assert!(
        matches!(
            agent
                .send_input(SendInputRequest {
                    branch: BranchTarget::Message(Uuid::new_v4()),
                    ..setup.request(session_id)
                })
                .await,
            Err(AgentError::MessageNotFound)
        ),
        "missing branch message rejected"
    );
    assert!(
        matches!(
            agent
                .send_input(SendInputRequest {
                    branch: BranchTarget::Message(first_user_id),
                    ..setup.request(session_id)
                })
                .await,
            Err(AgentError::InvalidBranchPoint)
        ),
        "user message branch target rejected"
    );
    assert!(
        matches!(
            AgentError::from(SessionError::DirectoryNotFound("missing".to_owned())),
            AgentError::DirectoryNotFound(dir) if dir == "missing"
        ),
        "SessionError::DirectoryNotFound maps directly"
    );
    Ok(())
}
