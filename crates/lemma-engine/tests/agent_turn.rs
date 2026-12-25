//! Session runs, watching, steering, follow-up queueing, and the head and tail kept of
//! large tool output.

mod common;

use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use futures::{StreamExt, stream};
use lemma_core::wire::{EnvVar, UpdateEnvironmentRequest};
use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, Connector, ContentBlock, Endpoint, Failure, FailureReason,
    Message, ModelCapabilities, ModelError, ModelRegistry, ModelRequest, ParamDomain, ParamSpec,
    StopReason, StreamEvent, TextContent, ToolCall, TurnParams, WebSearchMode,
};
use lemma_engine::agent::{
    Agent, AgentError, BranchTarget, InputDelivery, InputDisposition, QueueDelivery,
    SendInputRequest, SessionEvent, SessionEventKind, TurnOutcome,
};
use lemma_exec::adapter::ReqwestTransport;
use lemma_store::environment::EnvironmentService;
use lemma_store::provider::{
    CreateProviderInput, ProviderModel, ProviderService, UpdateWebInput, WebProviderKind,
};
use lemma_store::session::{MessageStatus, SessionError, SessionService};
use serde_json::{Value, json};
use tokio::sync::Notify;
use uuid::Uuid;

use crate::common::{
    NO_DIRECTORIES, default_shell, logged_messages, text_block, until_idle, watch_events,
};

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

    async fn fetch_model_registry(&self) -> Result<ModelRegistry, ModelError> {
        Err(ModelError::new(Failure::new(
            FailureReason::ProviderUnreachable,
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

    async fn fetch_model_registry(&self) -> Result<ModelRegistry, ModelError> {
        Err(ModelError::new(Failure::new(
            FailureReason::ProviderUnreachable,
            "models.dev unreachable".to_owned(),
        )))
    }
}

/// An enabled model that calls tools.
fn provider_model(id: &str) -> ProviderModel {
    ProviderModel {
        id: id.to_owned(),
        name: id.to_owned(),
        enabled: true,
        context_window: Some(128_000),
        vendor: String::new(),
        release_date: String::new(),
        capabilities: ModelCapabilities {
            tools: true,
            ..Default::default()
        },
        params: Vec::new(),
    }
}

struct Setup {
    provider_id: Uuid,
    sessions: SessionService,
    providers: Arc<ProviderService<RecordingConnector>>,
    environment: Arc<EnvironmentService>,
    requests: Requests,
    _data: TempDir,
}

impl Setup {
    async fn new(call: Value) -> Result<Self, Box<dyn Error>> {
        Self::with_model(call, true).await
    }

    async fn with_model(call: Value, tool_calling: bool) -> Result<Self, Box<dyn Error>> {
        let data = TempDir::new("data")?;
        let requests = Requests::default();
        let providers = ProviderService::open(
            &data.0,
            RecordingConnector {
                requests: Arc::clone(&requests),
                call,
            },
        )?;
        providers.seed_defaults().await?;
        let provider_id = providers
            .create(CreateProviderInput {
                api_format: ApiFormat::OpenAiChatCompletions,
                identifier: "main".to_owned(),
                name: "Main".to_owned(),
                base_url: "https://api.example.com/v1".to_owned(),
                api_key: "sk-test".to_owned(),
                api_path: String::new(),
                models_path: String::new(),
                models: vec![ProviderModel {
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
                    ..provider_model("model-a")
                }],
            })
            .await?
            .id;
        Ok(Self {
            provider_id,
            sessions: SessionService::open(&data.0).await?,
            providers: Arc::new(providers),
            environment: Arc::new(EnvironmentService::open(&data.0, default_shell())?),
            requests,
            _data: data,
        })
    }

    fn agent(&self) -> Result<Agent<RecordingConnector>, ModelError> {
        Ok(Agent::new(
            self.sessions.clone(),
            Arc::clone(&self.providers),
            Arc::clone(&self.environment),
            ReqwestTransport::new()?,
        ))
    }

    fn request(&self, session_id: Uuid) -> SendInputRequest {
        SendInputRequest {
            session_id,
            provider_id: self.provider_id,
            model: "model-a".to_owned(),
            content: "look around".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Tool,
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

async fn run_and_watch<C: Connector>(
    agent: &Agent<C>,
    req: SendInputRequest,
) -> Result<Vec<SessionEvent>, AgentError> {
    let session_id = req.session_id;
    agent.send_input(req).await?;
    Ok(watch_events(agent, session_id, 0)?.collect().await)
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
async fn commands_get_the_configured_environment_and_the_context_leaves_it_out()
-> Result<(), Box<dyn Error>> {
    let print = if cfg!(windows) {
        "echo %LEMMA_TEST_KEY%/%PATH%"
    } else {
        "echo \"$LEMMA_TEST_KEY/$PATH\""
    };
    let setup = Setup::new(json!({ "name": "shell", "arguments": { "command": print } })).await?;
    let session_id = setup.sessions.create(&NO_DIRECTORIES).await?.id;
    let agent = setup.agent()?;
    let variable = EnvVar {
        key: "LEMMA_TEST_KEY".to_owned(),
        value: "secret-value".to_owned(),
    };
    setup
        .environment
        .update(&UpdateEnvironmentRequest {
            shell: None,
            extra_path: vec!["/lemma-extra-bin".to_owned()],
            variables: vec![variable],
        })
        .await?;

    run_and_watch(&agent, setup.request(session_id)).await?;

    let messages = logged_messages(&setup.sessions, session_id).await?;
    let output = messages.iter().find_map(|message| match &message.body {
        Message::ToolResult { details, .. } => details.as_ref()?["stdout"].as_str(),
        _ => None,
    });
    assert!(
        output.is_some_and(|text| text.starts_with("secret-value//lemma-extra-bin")),
        "{output:?}"
    );
    let context = messages[0].context_update.as_ref().ok_or("no context")?;
    let sent = format!("{context:?} {:?}", setup.requests()[0]);
    assert!(sent.contains("<environment_context>"), "{sent}");
    for hidden in ["LEMMA_TEST_KEY", "secret-value", "lemma-extra-bin"] {
        assert!(!sent.contains(hidden), "{hidden} in {sent}");
    }
    Ok(())
}

#[tokio::test]
async fn a_model_without_tool_calling_gets_no_workspace_tools_and_runs_none()
-> Result<(), Box<dyn Error>> {
    let setup = Setup::with_model(read_marker(), false).await?;
    let session_id = setup.sessions.create(&NO_DIRECTORIES).await?.id;
    let agent = setup.agent()?;

    let idle_watch: Vec<_> = agent
        .watch_session_frames(session_id, 0, 0)?
        .collect()
        .await;
    assert!(
        matches!(idle_watch.as_slice(), [frame] if frame.reset && frame.last_outcome.is_none()),
        "a session that never ran has nothing to replay: {idle_watch:?}"
    );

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
    let bodies: Vec<_> = messages.iter().map(|m| &m.body).collect();
    assert!(
        matches!(
            bodies[..],
            [Message::User { .. }, Message::Assistant { .. }]
        ),
        "{bodies:?}"
    );
    Ok(())
}

#[tokio::test]
async fn web_tools_follow_the_enabled_backends() -> Result<(), Box<dyn Error>> {
    let setup = Setup::new(read_marker()).await?;
    let s1 = setup.sessions.create(&NO_DIRECTORIES).await?.id;
    let agent = setup.agent()?;
    let _ = run_and_watch(&agent, setup.request(s1)).await?;
    let mut names: Vec<_> = setup.requests()[0]
        .tools
        .iter()
        .map(|t| t.name.clone())
        .collect();
    names.sort();
    assert_eq!(names, ["read_file", "shell", "web_fetch", "write_file"]);

    for provider in setup.providers.list_web().await {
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
    let s2 = setup.sessions.create(&NO_DIRECTORIES).await?.id;
    let _ = run_and_watch(&agent, setup.request(s2)).await?;
    let offered = &setup.requests()[0].tools;
    let mut names: Vec<_> = offered.iter().map(|t| t.name.clone()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "read_file",
            "shell",
            "web_fetch",
            "web_search",
            "write_file"
        ]
    );
    let search = offered
        .iter()
        .find(|t| t.name == "web_search")
        .ok_or("missing")?;
    assert!(search.description.contains("Exa"));

    for provider in setup.providers.list_web().await {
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
    let s3 = setup.sessions.create(&NO_DIRECTORIES).await?.id;
    let _ = run_and_watch(&agent, setup.request(s3)).await?;
    let mut names: Vec<_> = setup.requests()[0]
        .tools
        .iter()
        .map(|t| t.name.clone())
        .collect();
    names.sort();
    assert_eq!(names, ["read_file", "shell", "write_file"]);

    Ok(())
}

#[tokio::test]
async fn a_bound_session_runs_its_tools_in_its_directory_and_rejects_missing_ones()
-> Result<(), Box<dyn Error>> {
    let bound = TempDir::new("bound")?;
    fs::write(bound.0.join("marker.txt"), "here")?;
    let setup = Setup::new(read_marker()).await?;
    let session = setup.sessions.create(&[&bound.0]).await?;
    let [directory] = &session.directories[..] else {
        return Err("the session stores its directory".into());
    };
    let agent = setup.agent()?;
    let _ = run_and_watch(&agent, setup.request(session.id)).await?;
    let messages = logged_messages(&setup.sessions, session.id).await?;
    let recorded = messages[0].context_update.as_ref().ok_or("no context")?;
    assert_eq!(&recorded.values["directories"], directory);
    let request = &setup.requests()[0];
    assert!(
        matches!(
            &request.messages[0],
            Message::User { context_update: Some(sent), .. } if *sent == recorded.text
        ),
        "{request:?}"
    );
    let prompt = request.system_prompt.as_deref().unwrap_or_default();
    assert!(!prompt.contains(directory), "{prompt}");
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
    assert!(!setup.sessions.scratch_path(session.id).exists());

    let gone = TempDir::new("gone")?;
    let s2 = setup.sessions.create(&[&gone.0]).await?;
    drop(gone);
    let started = agent.send_input(setup.request(s2.id)).await;
    assert!(matches!(started, Err(AgentError::DirectoryNotFound(_))));
    Ok(())
}

#[tokio::test]
async fn send_input_and_watch_validate_inputs_missing_entities_and_bad_scratch_directories()
-> Result<(), Box<dyn Error>> {
    let setup = Setup::new(read_marker()).await?;
    let session_id = setup.sessions.create(&NO_DIRECTORIES).await?.id;
    let agent = setup.agent()?;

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
        watch_events(&agent, unowned, 0),
        Err(AgentError::SessionNotFound)
    ));
    assert!(!setup.sessions.scratch_path(unowned).exists());

    let scratch = setup.sessions.scratch_path(session_id);
    fs::create_dir_all(scratch.parent().ok_or("no parent")?)?;
    fs::write(&scratch, "x")?;
    assert!(matches!(
        agent.send_input(setup.request(session_id)).await,
        Err(AgentError::GeneratedDirectory(_))
    ));
    Ok(())
}

#[tokio::test]
async fn watch_session_replays_by_after_seq_until_its_watchers_leave_and_rejects_a_deleted_session()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new("live")?;
    let sessions = SessionService::open(&data.0).await?;
    let providers = Arc::new(ProviderService::open(&data.0, StalledConnector)?);
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiChatCompletions,
            identifier: "stalled".to_owned(),
            name: "Stalled".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![provider_model("model-a")],
        })
        .await?
        .id;
    let session_id = sessions.create(&NO_DIRECTORIES).await?.id;
    let environment = Arc::new(EnvironmentService::open(&data.0, default_shell())?);
    let agent = Agent::new(sessions, providers, environment, ReqwestTransport::new()?);

    let started = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "wait".to_owned(),
            delivery: InputDelivery::Steer,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Tool,
            params: TurnParams::ModelDefaults,
        })
        .await?;
    assert_eq!(started.disposition, InputDisposition::Started);

    let mut live = Box::pin(watch_events(&agent, session_id, 0)?);
    let mut second_seq = 0;
    while let Some(event) = live.next().await {
        if matches!(event.kind, SessionEventKind::TextDelta { .. }) {
            second_seq = event.seq - 1;
            break;
        }
    }

    let mut from_zero = Box::pin(watch_events(&agent, session_id, 0)?);
    let mut from_after = Box::pin(watch_events(&agent, session_id, second_seq)?);

    agent.abort_session(Uuid::new_v4()).await;
    agent.abort_session(session_id).await;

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

    drop(live);
    let replayed_again: Vec<_> = agent
        .watch_session_frames(session_id, 0, 0)?
        .collect()
        .await;
    assert!(
        matches!(
            replayed_again.as_slice(),
            [frame] if frame.reset
                && frame.events.is_empty()
                && frame.last_outcome == Some(TurnOutcome::Aborted)
        ),
        "a run its watchers have left is not replayed again: {replayed_again:?}"
    );

    agent.delete_session(session_id).await?;
    assert!(matches!(
        watch_events(&agent, session_id, 0).err(),
        Some(AgentError::SessionNotFound)
    ));
    Ok(())
}

#[tokio::test]
async fn an_abort_mid_turn_clears_queued_items_and_logs_the_aborted_turn()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new("mid-turn-abort")?;
    let sessions = SessionService::open(&data.0).await?;
    let providers = Arc::new(ProviderService::open(&data.0, StalledConnector)?);
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiChatCompletions,
            identifier: "stalled".to_owned(),
            name: "Stalled".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![provider_model("model-a")],
        })
        .await?
        .id;
    let session_id = sessions.create(&NO_DIRECTORIES).await?.id;
    let environment = Arc::new(EnvironmentService::open(&data.0, default_shell())?);
    let agent = Agent::new(
        sessions.clone(),
        providers,
        environment,
        ReqwestTransport::new()?,
    );

    agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "start".to_owned(),
            delivery: InputDelivery::FollowUp,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Tool,
            params: TurnParams::ModelDefaults,
        })
        .await?;
    let mut live = Box::pin(watch_events(&agent, session_id, 0)?);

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
                    web_search_mode: WebSearchMode::Tool,
                    params: TurnParams::ModelDefaults,
                })
                .await?;
            agent.abort_session(session_id).await;
        }
        events.push(event);
    }

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnAborted)
        ),
        "{events:?}"
    );
    assert!(
        events.iter().any(|ev| matches!(
            &ev.kind,
            SessionEventKind::QueueUpdated { items } if items.is_empty()
        )),
        "the queued follow-up is cleared: {events:?}"
    );
    let messages = logged_messages(&sessions, session_id).await?;
    let settled: Vec<_> = messages.iter().map(|m| (&m.body, m.status)).collect();
    assert!(
        matches!(
            settled[..],
            [
                (Message::User { .. }, MessageStatus::Done),
                (Message::Assistant { .. }, MessageStatus::Aborted)
            ]
        ),
        "the log keeps the aborted turn: {settled:?}"
    );
    Ok(())
}

#[tokio::test]
async fn busy_session_rejects_start_and_explicit_branch_and_clears_active_message_id()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new("busy")?;
    let sessions = SessionService::open(&data.0).await?;
    let providers = Arc::new(ProviderService::open(&data.0, StalledConnector)?);
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiChatCompletions,
            identifier: "stalled".to_owned(),
            name: "Stalled".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![provider_model("model-a")],
        })
        .await?
        .id;
    let session_id = sessions.create(&NO_DIRECTORIES).await?.id;
    let environment = Arc::new(EnvironmentService::open(&data.0, default_shell())?);
    let agent = Agent::new(sessions, providers, environment, ReqwestTransport::new()?);

    assert_eq!(agent.active_message_id(session_id), None);

    let failed = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id: Uuid::new_v4(),
            model: "model-a".to_owned(),
            content: "first".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Tool,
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
            web_search_mode: WebSearchMode::Tool,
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

    let mut live = Box::pin(watch_events(&agent, session_id, 0)?);
    let _ = live.next().await;

    let busy_start = agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "model-a".to_owned(),
            content: "second".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Tool,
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
            web_search_mode: WebSearchMode::Tool,
            params: TurnParams::ModelDefaults,
        })
        .await;
    assert!(matches!(busy_branch, Err(AgentError::SessionBusy)));

    agent.abort_session(session_id).await;
    let _: Vec<_> = live.collect().await;
    assert_eq!(agent.active_message_id(session_id), None);
    Ok(())
}

#[derive(Debug)]
struct SteerAndFollowUpAdapter {
    step: AtomicUsize,
    gate: Arc<Notify>,
    seen_contexts: Arc<Mutex<Vec<Vec<Message>>>>,
}

impl Adapter for SteerAndFollowUpAdapter {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let step = self.step.fetch_add(1, Ordering::SeqCst);
        self.seen_contexts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(req.messages);
        match step {
            0 => {
                let cmd = if cfg!(windows) {
                    "echo chunk1&& for /L %i in (1,1,60) do @if not exist go ping -n 2 127.0.0.1 >nul"
                } else {
                    "echo chunk1; i=0; while [ ! -e go ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done"
                };
                Ok(Box::pin(stream::iter([
                    Ok(StreamEvent::ToolCallEnd {
                        call: ToolCall::from_value("t1", "shell", json!({ "command": cmd }), None),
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

    async fn fetch_model_registry(&self) -> Result<ModelRegistry, ModelError> {
        Err(ModelError::new(Failure::new(
            FailureReason::ProviderUnreachable,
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
    let gate = Arc::new(Notify::new());
    let seen_contexts = Arc::new(Mutex::new(Vec::new()));
    let adapter = Arc::new(SteerAndFollowUpAdapter {
        step: AtomicUsize::new(0),
        gate: Arc::clone(&gate),
        seen_contexts: Arc::clone(&seen_contexts),
    });
    let sessions = SessionService::open(&data.0).await?;
    let providers = Arc::new(ProviderService::open(&data.0, SteerConnector(adapter))?);
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiChatCompletions,
            identifier: "steer-p".to_owned(),
            name: "SteerP".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![provider_model("m")],
        })
        .await?
        .id;
    let session_id = sessions.create(&NO_DIRECTORIES).await?.id;
    let scratch = sessions.scratch_path(session_id);
    let environment = Arc::new(EnvironmentService::open(&data.0, default_shell())?);
    let agent = Agent::new(
        sessions.clone(),
        providers,
        environment,
        ReqwestTransport::new()?,
    );

    agent
        .send_input(SendInputRequest {
            session_id,
            provider_id,
            model: "m".to_owned(),
            content: "initial task".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Tool,
            params: TurnParams::ModelDefaults,
        })
        .await?;

    let mut watch = Box::pin(watch_events(&agent, session_id, 0)?);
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
                    web_search_mode: WebSearchMode::Tool,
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
                    web_search_mode: WebSearchMode::Tool,
                    params: TurnParams::ModelDefaults,
                })
                .await?;
            assert_eq!(follow.disposition, InputDisposition::QueuedFollowUp);
            assert_eq!(steer.disposition, InputDisposition::QueuedSteer);
            fs::write(scratch.join("go"), "")?;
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
                    web_search_mode: WebSearchMode::Tool,
                    params: TurnParams::ModelDefaults,
                })
                .await?;
            gate.notify_one();
        }
        events.push(ev);
    }

    assert!(!scratch.join("skipped.txt").exists());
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
                if tool_call_id == "t2" && message.body.content() == [text_block("Skipped due to user steering.")])
    )));
    let turn_dones = events
        .iter()
        .filter(|ev| matches!(ev.kind, SessionEventKind::TurnDone))
        .count();
    assert_eq!(turn_dones, 2);

    let seqs: Vec<u64> = events.iter().map(|ev| ev.seq).collect();
    assert!(
        seqs.first().is_some_and(|seq| *seq >= 1) && seqs.is_sorted_by(|a, b| a < b),
        "seqs strictly increase from at least 1: {seqs:?}"
    );

    let contexts = seen_contexts
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    assert_eq!(contexts.len(), 4);
    assert!(
        contexts[1]
            .iter()
            .any(|m| m.content() == [text_block("Skipped due to user steering.")])
    );
    assert_eq!(
        contexts[1].last().map(Message::content),
        Some([text_block("pivot now")].as_slice())
    );
    assert_eq!(
        contexts[2].last().map(Message::content),
        Some([text_block("one more steer")].as_slice())
    );
    assert_eq!(
        contexts[3].last().map(Message::content),
        Some([text_block("run after")].as_slice())
    );
    Ok(())
}

#[tokio::test]
async fn branch_targets_route_history_and_reject_invalid_targets() -> Result<(), Box<dyn Error>> {
    let setup = Setup::with_model(read_marker(), false).await?;
    let session_id = setup.sessions.create(&NO_DIRECTORIES).await?.id;
    let agent = setup.agent()?;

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
            .map(Message::content)
            .collect::<Vec<_>>(),
        [[text_block("root two")]]
    );
    assert_eq!(
        requests[2]
            .messages
            .iter()
            .map(Message::content)
            .collect::<Vec<_>>(),
        [
            [text_block("turn one")],
            [text_block("branch off assistant")]
        ]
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

#[tokio::test]
async fn large_tool_output_stream_tombstones_middle_chunks_in_event_buffer()
-> Result<(), Box<dyn Error>> {
    let cmd = if cfg!(windows) {
        "for /L %i in (1,1,24) do @(echo Chunk-%i-& type pad.txt& ping -n 2 127.0.0.1 >nul)"
    } else {
        "i=1; while [ $i -le 24 ]; do printf 'Chunk-%d-\\n' \"$i\"; cat pad.txt; sleep 0.02; i=$((i+1)); done"
    };
    let setup = Setup::new(json!({ "name": "shell", "arguments": { "command": cmd } })).await?;
    let session_id = setup.sessions.create(&NO_DIRECTORIES).await?.id;
    let session_ws = setup.sessions.scratch_path(session_id);
    fs::create_dir_all(&session_ws)?;
    fs::write(session_ws.join("pad.txt"), "X".repeat(5_000))?;
    let agent = setup.agent()?;

    let mut changes = Box::pin(agent.watch_sessions());
    agent.send_input(setup.request(session_id)).await?;
    until_idle(&mut changes).await;
    let replay_frames: Vec<_> = agent
        .watch_session_frames(session_id, 0, 0)?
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
