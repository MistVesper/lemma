//! Session runs, watching, steering, follow-up queueing, `LoadedTree` eviction,
//! 32 KB head/tail tool output tombstones, 60 s grace expiry, and reader coalescing.

mod common;

use std::env;
use std::error::Error;
use std::fmt::Debug;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use futures::{StreamExt, stream};
use lemma_core::failure;
use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, Connector, ContentBlock, ContextWindowRegistry, Endpoint,
    Message, ModelCapabilities, ModelError, ModelRequest, ParamDomain, ParamSpec, StopReason,
    StreamEvent, TextContent, ToolCall,
};
use lemma_engine::agent::{
    Agent, AgentError, BranchTarget, InputDelivery, InputDisposition, QueueDelivery,
    SendInputRequest, SessionEvent, SessionEventKind, TurnOutcome, TurnParams, WebSearchMode,
};
use lemma_exec::adapter::{HttpTransport, ReqwestTransport};
use lemma_proto::lemma::v1;
use lemma_store::db::{self, DbPool};
use lemma_store::fault::{self, Table};
use lemma_store::provider::{
    CreateProviderInput, ProviderModel, ProviderService, UpdateWebInput, WebProviderKind,
};
use lemma_store::session::{Message as StoredMessage, MessageStatus, SessionError, SessionService};
use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio::{task, time};
use uuid::Uuid;

use crate::common::{append_logged, logged_messages};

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
                    call: ToolCall::from_value(
                        "call-1",
                        self.call["name"].as_str().unwrap_or_default(),
                        self.call["arguments"].clone(),
                        None,
                    ),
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

    async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
        Err(ModelError::new(failure::unavailable(
            v1::unavailable::Reason::ProviderUnreachable,
            "models.dev unreachable".to_owned(),
        )))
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

    async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
        Err(ModelError::new(failure::unavailable(
            v1::unavailable::Reason::ProviderUnreachable,
            "models.dev unreachable".to_owned(),
        )))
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
    async fn new(db: DbPool, call: Value) -> Result<Self, Box<dyn Error>> {
        Self::with_model(db, call, true).await
    }

    async fn with_model(
        db: DbPool,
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
        providers.seed_defaults().await?;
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
                    context_window: 128_000,
                    vendor: String::new(),
                    release_date: String::new(),
                    capabilities: ModelCapabilities {
                        tools: tool_calling,
                        stream_include_usage: true,
                        ..Default::default()
                    },
                    params: vec![ParamSpec {
                        key: "enable_thinking".to_owned(),
                        domain: ParamDomain::Bool {
                            default_value: Some(true),
                        },
                    }],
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
            params: TurnParams::ModelDefaults,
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
    let db = db::in_memory().await?;
    let setup = Setup::with_model(db, read_marker(), false).await?;
    let session_id = setup.sessions.create(None).await?.id;
    let agent = setup.agent(workspaces.0.clone());

    let idle_watch: Vec<_> = agent.watch_session(session_id, 0).await?.collect().await;
    assert!(idle_watch.is_empty());

    let events = run_and_watch(&agent, setup.request(session_id)).await?;

    let requests = setup.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].tools.is_empty());
    assert!(matches!(
        events.first().map(|ev| &ev.kind),
        Some(SessionEventKind::TurnStarted { .. })
    ));
    assert!(
        events
            .iter()
            .any(|event| matches!(event.kind, SessionEventKind::StepStarted { .. }))
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event.kind, SessionEventKind::ToolCallStarted { .. }))
    );
    let messages = logged_messages(&setup.sessions, session_id).await?;
    let roles: Vec<&str> = messages.iter().map(|m| m.role()).collect();
    assert_eq!(roles, ["user", "assistant"]);
    Ok(())
}

#[tokio::test]
async fn a_web_transport_adds_web_tools_following_enabled_backends() -> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("web")?;
    let db = db::in_memory().await?;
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
    assert_eq!(names, ["bash", "read_file", "web_fetch", "write_file"]);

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
        ["bash", "read_file", "web_fetch", "web_search", "write_file"]
    );
    let search = offered
        .iter()
        .find(|t| t.name == "web_search")
        .ok_or("missing")?;
    assert!(search.description.contains("Exa"));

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
    assert_eq!(names, ["bash", "read_file", "write_file"]);

    fault::drop_table(&db, Table::WebProviders).await?;
    assert!(matches!(
        agent.send_input(setup.request(s2)).await,
        Err(AgentError::Provider(_))
    ));
    Ok(())
}

#[tokio::test]
async fn a_bound_session_runs_its_tools_in_its_directory_and_rejects_missing_ones()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("workspaces")?;
    let bound = TempDir::new("bound")?;
    fs::write(bound.0.join("marker.txt"), "here")?;
    let db = db::in_memory().await?;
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
    assert!(prompt.contains(&directory) && prompt.contains(env::consts::OS));
    let messages = logged_messages(&setup.sessions, session.id).await?;
    let tool_pair = messages.iter().find_map(|m| match &m.body {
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
        Some(("here".to_owned(), Some(json!({ "path": "marker.txt" }))))
    );
    assert!(!workspaces.0.join(session.id.to_string()).exists());

    let gone = TempDir::new("gone")?;
    let s2 = setup.sessions.create(Some(&gone.0)).await?;
    drop(gone);
    let started = agent.send_input(setup.request(s2.id)).await;
    assert!(matches!(started, Err(AgentError::DirectoryNotFound(_))));
    Ok(())
}

#[tokio::test]
async fn send_input_and_watch_validate_inputs_missing_entities_broken_stores_and_bad_workspaces()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("workspaces")?;
    let file = workspaces.0.join("file");
    fs::write(&file, "x")?;
    let db = db::in_memory().await?;
    let setup = Setup::new(db.clone(), read_marker()).await?;
    let session_id = setup.sessions.create(None).await?.id;
    let agent = setup.agent(workspaces.0.clone());

    assert!(matches!(
        agent
            .send_input(SendInputRequest {
                content: "   ".to_owned(),
                ..setup.request(session_id)
            })
            .await,
        Err(AgentError::ContentRequired)
    ));
    assert!(matches!(
        agent
            .send_input(SendInputRequest {
                model: "   ".to_owned(),
                ..setup.request(session_id)
            })
            .await,
        Err(AgentError::ModelRequired)
    ));
    assert!(matches!(
        agent
            .send_input(SendInputRequest {
                provider_id: Uuid::new_v4(),
                ..setup.request(session_id)
            })
            .await,
        Err(AgentError::ProviderNotFound)
    ));

    let unowned = Uuid::new_v4();
    assert!(matches!(
        agent.send_input(setup.request(unowned)).await,
        Err(AgentError::SessionNotFound)
    ));
    assert!(matches!(
        agent.watch_session(unowned, 0).await,
        Err(AgentError::SessionNotFound)
    ));
    assert!(!workspaces.0.join(unowned.to_string()).exists());

    assert!(matches!(
        setup
            .agent(file)
            .send_input(setup.request(session_id))
            .await,
        Err(AgentError::Workspace(_))
    ));

    fault::drop_table(&db, Table::SessionIndex).await?;
    assert!(matches!(
        agent.send_input(setup.request(Uuid::new_v4())).await,
        Err(AgentError::Store(_))
    ));
    Ok(())
}

#[tokio::test]
async fn watch_session_replays_by_after_seq_terminates_when_idle_and_cleans_up_on_remove()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("live")?;
    let db = db::in_memory().await?;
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
            models: vec![ProviderModel::new(
                "model-a",
                ApiFormat::OpenAiCompatible,
                128_000,
            )],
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
            params: TurnParams::ModelDefaults,
        })
        .await?;
    assert_eq!(started.disposition, InputDisposition::Started);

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
    assert!(matches!(
        replayed.first().map(|ev| &ev.kind),
        Some(SessionEventKind::TurnStarted { .. })
    ));
    assert!(matches!(
        replayed.last().map(|ev| &ev.kind),
        Some(SessionEventKind::TurnAborted)
    ));
    assert_eq!(tail.len() + usize::try_from(second_seq)?, replayed.len());

    let last_seq = replayed.last().map_or(0, |ev| ev.seq);
    let idle_replay: Vec<_> = agent.watch_session(session_id, 0).await?.collect().await;
    assert_eq!(idle_replay.len(), replayed.len());
    let caught_up: Vec<_> = agent
        .watch_session(session_id, last_seq)
        .await?
        .collect()
        .await;
    assert!(caught_up.is_empty());

    agent.delete_session(session_id).await?;
    assert!(matches!(
        agent.watch_session(session_id, 0).await.err(),
        Some(AgentError::SessionNotFound)
    ));
    Ok(())
}

#[tokio::test]
async fn a_lost_session_index_mid_turn_still_aborts_and_clears_queued_items()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("mid-turn-index")?;
    let db = db::in_memory().await?;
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
            models: vec![ProviderModel::new(
                "model-a",
                ApiFormat::OpenAiCompatible,
                128_000,
            )],
        })
        .await?
        .id;
    let session_id = sessions.create(None).await?.id;
    let agent: Agent<_> = Agent::new(sessions.clone(), providers, workspaces.0.clone(), None);

    agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "lose the index".to_owned(),
            delivery: InputDelivery::FollowUp,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            params: TurnParams::ModelDefaults,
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
                    params: TurnParams::ModelDefaults,
                })
                .await?;
            fault::drop_table(&db, Table::SessionIndex).await?;
            agent.abort_session(session_id);
        }
        events.push(event);
    }

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnAborted)
        ),
        "an index failure does not turn the abort into an error: {events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(
            &ev.kind,
            SessionEventKind::QueueUpdated { items } if items.is_empty()
        )),
        "the queued follow-up is cleared: {events:?}"
    );
    let statuses: Vec<_> = logged_messages(&sessions, session_id)
        .await?
        .iter()
        .map(|message| (message.role(), message.status))
        .collect();
    assert_eq!(
        statuses,
        [
            ("user", MessageStatus::Done),
            ("assistant", MessageStatus::Aborted)
        ],
        "the log keeps the aborted turn"
    );
    Ok(())
}

#[tokio::test]
async fn busy_session_rejects_start_and_explicit_branch_and_clears_active_message_id()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("busy")?;
    let db = db::in_memory().await?;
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
            models: vec![ProviderModel::new(
                "model-a",
                ApiFormat::OpenAiCompatible,
                128_000,
            )],
        })
        .await?
        .id;
    let session_id = sessions.create(None).await?.id;
    let agent: Agent<_> = Agent::new(sessions, providers, workspaces.0.clone(), None);

    assert_eq!(agent.active_message_id(session_id), None);

    let failed = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id: Uuid::new_v4(),
            model: "model-a".to_owned(),
            content: "first".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            params: TurnParams::ModelDefaults,
        })
        .await;
    assert!(matches!(failed, Err(AgentError::ProviderNotFound)));
    assert_eq!(agent.active_message_id(session_id), None);

    let started = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "running".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            params: TurnParams::ModelDefaults,
        })
        .await?;
    assert_eq!(
        agent.active_message_id(session_id),
        Some(started.message_id)
    );
    let listed = agent.list_messages(session_id).await?;
    assert_eq!(
        listed.messages.last().map(|message| message.id),
        Some(started.message_id),
        "the user message is logged before send_input returns"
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
            params: TurnParams::ModelDefaults,
        })
        .await;
    assert!(matches!(busy_start, Err(AgentError::SessionBusy)));

    let busy_branch = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "branched steer".to_owned(),
            delivery: InputDelivery::Steer,
            branch: BranchTarget::Root,
            web_search_mode: WebSearchMode::Unspecified,
            params: TurnParams::ModelDefaults,
        })
        .await;
    assert!(matches!(busy_branch, Err(AgentError::SessionBusy)));

    agent.abort_session(session_id);
    let _: Vec<_> = live.collect().await;
    assert_eq!(agent.active_message_id(session_id), None);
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
                        call: ToolCall::from_value("t1", "bash", json!({ "command": cmd }), None),
                    }),
                    Ok(StreamEvent::ToolCallEnd {
                        call: ToolCall::from_value(
                            "t2",
                            "write_file",
                            json!({ "path": "skipped.txt", "content": "nope" }),
                            None,
                        ),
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

    async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
        Err(ModelError::new(failure::unavailable(
            v1::unavailable::Reason::ProviderUnreachable,
            "models.dev unreachable".to_owned(),
        )))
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
    let db = db::in_memory().await?;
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
            models: vec![ProviderModel::new(
                "m",
                ApiFormat::OpenAiCompatible,
                128_000,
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
            params: TurnParams::ModelDefaults,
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
                    params: TurnParams::ModelDefaults,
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
                    params: TurnParams::ModelDefaults,
                })
                .await?;
            assert_eq!(follow.disposition, InputDisposition::QueuedFollowUp);
            assert_eq!(steer.disposition, InputDisposition::QueuedSteer);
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
                    params: TurnParams::ModelDefaults,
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
            .exists()
    );
    assert!(events.iter().any(|ev| matches!(
        &ev.kind,
        SessionEventKind::QueueUpdated { items }
            if items.len() == 2
                && items[0].delivery == QueueDelivery::Steer
                && items[1].delivery == QueueDelivery::FollowUp
    )));
    assert!(events.iter().any(|ev| matches!(
        &ev.kind,
        SessionEventKind::MessageSettled { message }
            if matches!(&message.body, Message::ToolResult { tool_call_id, is_error: true, .. }
                if tool_call_id == "t2" && message.body.visible_text() == "Skipped due to user steering.")
    )));
    let turn_dones = events
        .iter()
        .filter(|ev| matches!(ev.kind, SessionEventKind::TurnDone))
        .count();
    assert_eq!(turn_dones, 2);

    let seqs: Vec<u64> = events.iter().map(|ev| ev.seq).collect();
    let expected_seqs: Vec<u64> = (1..=u64::try_from(events.len())?).collect();
    assert_eq!(seqs, expected_seqs);

    let contexts = seen_contexts
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    assert_eq!(contexts.len(), 4);
    assert!(
        contexts[1]
            .iter()
            .any(|t| t == "Skipped due to user steering.")
    );
    assert_eq!(contexts[1].last().map(String::as_str), Some("pivot now"));
    assert_eq!(
        contexts[2].last().map(String::as_str),
        Some("one more steer")
    );
    assert_eq!(contexts[3].last().map(String::as_str), Some("run after"));
    Ok(())
}

#[tokio::test]
async fn branch_targets_route_history_and_reject_invalid_targets() -> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("branching")?;
    let db = db::in_memory().await?;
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
    assert!(matches!(
        first_events.first().map(|ev| &ev.kind),
        Some(SessionEventKind::TurnStarted {
            parent_id: None,
            ..
        })
    ));
    let first_messages = logged_messages(&setup.sessions, session_id).await?;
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
    assert!(matches!(
        root_events.first().map(|ev| &ev.kind),
        Some(SessionEventKind::TurnStarted {
            parent_id: None,
            ..
        })
    ));
    assert!(root_events[0].seq > first_events.last().map_or(0, |ev| ev.seq));

    let branch_events = run_and_watch(
        &agent,
        SendInputRequest {
            content: "branch off assistant".to_owned(),
            branch: BranchTarget::Message(first_assistant_id),
            ..setup.request(session_id)
        },
    )
    .await?;
    assert!(matches!(
        branch_events.first().map(|ev| &ev.kind),
        Some(SessionEventKind::TurnStarted {
            parent_id: Some(parent),
            ..
        }) if *parent == first_assistant_id
    ));

    let requests = setup.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(
        requests[1]
            .messages
            .iter()
            .map(Message::visible_text)
            .collect::<Vec<_>>(),
        ["root two"]
    );
    assert_eq!(
        requests[2]
            .messages
            .iter()
            .map(Message::visible_text)
            .collect::<Vec<_>>(),
        ["turn one", "branch off assistant"]
    );

    assert!(matches!(
        agent
            .send_input(SendInputRequest {
                branch: BranchTarget::Message(Uuid::new_v4()),
                ..setup.request(session_id)
            })
            .await,
        Err(AgentError::MessageNotFound)
    ));
    assert!(matches!(
        agent
            .send_input(SendInputRequest {
                branch: BranchTarget::Message(first_user_id),
                ..setup.request(session_id)
            })
            .await,
        Err(AgentError::InvalidBranchPoint)
    ));
    assert!(matches!(
        AgentError::from(SessionError::DirectoryNotFound("missing".to_owned())),
        AgentError::DirectoryNotFound(dir) if dir == "missing"
    ));
    Ok(())
}

#[derive(Debug)]
struct BurstDeltaAdapter;

impl Adapter for BurstDeltaAdapter {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let s = stream::unfold(0_u8, |step| async move {
            if step > 7 {
                return None;
            }
            match step {
                0 => time::sleep(Duration::from_millis(15)).await,
                1..=5 => task::yield_now().await,
                6 => time::sleep(Duration::from_millis(80)).await,
                _ => time::sleep(Duration::from_millis(10)).await,
            }
            let event = if step < 7 {
                Ok(StreamEvent::TextDelta {
                    delta: format!("w{step} "),
                })
            } else {
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::Stop,
                    usage: None,
                })
            };
            Some((event, step + 1))
        });
        Ok(Box::pin(s))
    }
}

#[derive(Debug)]
struct BurstConnector;

impl Connector for BurstConnector {
    type Adapter = BurstDeltaAdapter;

    fn connect(&self, _endpoint: Endpoint) -> BurstDeltaAdapter {
        BurstDeltaAdapter
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(vec![])
    }

    async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
        Err(ModelError::new(failure::unavailable(
            v1::unavailable::Reason::ProviderUnreachable,
            "models.dev unreachable".to_owned(),
        )))
    }
}

#[tokio::test]
async fn loaded_tree_evicts_idle_closes_open_turns_coalesces_deltas_and_expires_grace()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new("limits")?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db.clone(), &data.0);
    let providers = Arc::new(ProviderService::new(db, "test-secret-key", BurstConnector));
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "burst".to_owned(),
            name: "Burst".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![ProviderModel::new(
                "m",
                ApiFormat::OpenAiCompatible,
                128_000,
            )],
        })
        .await?
        .id;

    let unclosed = sessions.create(None).await?;
    let bare_user = StoredMessage {
        id: Uuid::new_v4(),
        session_id: unclosed.id,
        parent_id: None,
        body: Message::User {
            content: vec![ContentBlock::Text(TextContent {
                text: "crashed turn".to_owned(),
            })],
        },
        status: MessageStatus::Done,
        failure: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: Utc::now(),
    };
    append_logged(&sessions, &[&bare_user]).await?;

    let agent: Agent<BurstConnector, ReqwestTransport> = Agent::with_limits(
        sessions.clone(),
        providers,
        data.0.join("workspaces"),
        None,
        512,
        Duration::from_millis(40),
        Duration::from_millis(80),
    );

    let recovered = agent.list_messages(unclosed.id).await?;
    assert_eq!(
        recovered.messages.len(),
        2,
        "loading closes the open turn with an error reply"
    );
    assert_eq!(recovered.messages[1].status, MessageStatus::Error);
    assert_eq!(
        recovered.messages[1].failure,
        Some(failure::unavailable(
            v1::unavailable::Reason::ReplyInterrupted,
            "the engine stopped before the turn finished".to_owned()
        )),
        "a reply the engine interrupted is closed as an interrupted reply"
    );
    assert_eq!(
        agent.resident_tree_count(),
        0,
        "byte-budget eviction evicts idle unwatched tree over 512B budget"
    );

    agent
        .send_input(SendInputRequest {
            session_id: unclosed.id,
            provider_id,
            model: "m".to_owned(),
            content: "after recovery".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            params: TurnParams::ModelDefaults,
        })
        .await?;

    let frames: Vec<_> = agent
        .watch_session_frames(unclosed.id, 0, 0)
        .await?
        .collect()
        .await;
    assert!(!frames.is_empty());
    let epoch = frames[0].epoch;
    assert!(epoch > 0);
    let text_deltas: Vec<&str> = frames
        .iter()
        .flat_map(|f| &f.events)
        .filter_map(|e| match &e.kind {
            SessionEventKind::TextDelta { content, .. } => Some(content.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        text_deltas.len() < 7,
        "adjacent TextDelta events coalesce within the window, got {}",
        text_deltas.len()
    );
    assert_eq!(text_deltas.concat(), "w0 w1 w2 w3 w4 w5 w6 ");

    let wrong_epoch: Vec<_> = agent
        .watch_session_frames(unclosed.id, 1, epoch.wrapping_add(1))
        .await?
        .collect()
        .await;
    assert_eq!(wrong_epoch.len(), 1);
    assert!(wrong_epoch[0].reset);
    assert_eq!(wrong_epoch[0].last_outcome, Some(TurnOutcome::Done));

    time::sleep(Duration::from_millis(90)).await;

    let expired_seq: Vec<_> = agent
        .watch_session_frames(unclosed.id, 1, epoch)
        .await?
        .collect()
        .await;
    assert_eq!(expired_seq.len(), 1);
    assert!(
        expired_seq[0].reset,
        "expired after_seq triggers reset frame"
    );
    assert_eq!(expired_seq[0].last_outcome, Some(TurnOutcome::Done));
    assert_eq!(agent.resident_tree_count(), 0);
    agent.shutdown();
    let after_shutdown: Vec<_> = agent
        .watch_session_frames(unclosed.id, 0, 0)
        .await?
        .collect()
        .await;
    assert!(after_shutdown.is_empty());
    Ok(())
}

#[tokio::test]
async fn large_tool_output_stream_tombstones_middle_chunks_in_slot_retention()
-> Result<(), Box<dyn Error>> {
    let workspaces = TempDir::new("tombstone")?;
    let db = db::in_memory().await?;
    let cmd = if cfg!(windows) {
        "for /L %i in (1,1,24) do @(echo Chunk-%i-& type pad.txt& ping -n 2 127.0.0.1 >nul)"
    } else {
        "i=1; while [ $i -le 24 ]; do printf 'Chunk-%d-\\n' \"$i\"; cat pad.txt; sleep 0.02; i=$((i+1)); done"
    };
    let setup = Setup::new(
        db,
        json!({ "name": "bash", "arguments": { "command": cmd } }),
    )
    .await?;
    let session_id = setup.sessions.create(None).await?.id;
    let session_ws = workspaces.0.join(session_id.to_string());
    fs::create_dir_all(&session_ws)?;
    fs::write(session_ws.join("pad.txt"), "X".repeat(5_000))?;
    let agent = setup.agent(workspaces.0.clone());

    agent.send_input(setup.request(session_id)).await?;
    let _: Vec<_> = agent.watch_session(session_id, 0).await?.collect().await;
    let replay_frames: Vec<_> = agent
        .watch_session_frames(session_id, 0, 0)
        .await?
        .collect()
        .await;
    let replayed_updates: String = replay_frames
        .iter()
        .flat_map(|f| &f.events)
        .filter_map(|ev| match &ev.kind {
            SessionEventKind::ToolCallUpdated { output_delta, .. } => Some(output_delta.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        replayed_updates.len() >= 64_000 && replayed_updates.len() < 90_000,
        "retained head+tail window bounded around 64 KB: {}",
        replayed_updates.len()
    );
    assert!(replayed_updates.contains("Chunk-1-"));
    assert!(
        replayed_updates.contains(" bytes omitted]\n"),
        "omitted middle marked in the replay"
    );
    assert!(
        !replayed_updates.contains("Chunk-12-"),
        "middle chunk tombstoned"
    );
    Ok(())
}
