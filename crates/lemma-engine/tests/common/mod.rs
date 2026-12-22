#![allow(dead_code, unused_imports, unused_macros)]

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::{Body, BodyDataStream, to_bytes};
use axum::http::Request;
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use buffa::Message;
use futures::{Stream, StreamExt, stream};
use lemma_engine::Engine;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::failure::Kind;
use serde_json::Value;
use tokio::net::TcpListener;
use tower::ServiceExt;
use uuid::Uuid;

pub(crate) async fn serve(router: Router) -> Result<String, Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move { axum::serve(listener, router).await });
    Ok(format!("http://{address}"))
}

pub(crate) struct DataDir(pub(crate) PathBuf);

impl DataDir {
    pub(crate) fn new() -> Self {
        Self(env::temp_dir().join(format!("lemma-engine-test-{}", Uuid::new_v4())))
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug)]
pub(crate) struct Reply {
    pub(crate) status: u16,
    pub(crate) body: Value,
}

/// An engine over a temporary data directory, called through its Axum
/// Connect router with Connect JSON requests.
pub(crate) struct TestEngine {
    engine: Option<Engine>,
    router: Router,
    dir: DataDir,
}

impl TestEngine {
    pub(crate) async fn open() -> Result<Self, Box<dyn Error>> {
        let dir = DataDir::new();
        let engine = Engine::open(&dir.0).await?;
        let router = engine.router();
        Ok(Self {
            engine: Some(engine),
            router,
            dir,
        })
    }

    pub(crate) async fn close(&mut self) {
        if let Some(engine) = self.engine.take() {
            engine.close().await;
        }
    }

    pub(crate) fn data_dir(&self) -> &Path {
        &self.dir.0
    }

    pub(crate) async fn stream(&self, path: &str, body: &Value) -> Result<Frames, Box<dyn Error>> {
        let json = serde_json::to_vec(body)?;
        let mut envelope = vec![0];
        envelope.extend_from_slice(&u32::try_from(json.len())?.to_be_bytes());
        envelope.extend_from_slice(&json);
        let request = Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/connect+json")
            .body(Body::from(envelope))?;
        let response = self.router.clone().oneshot(request).await?;
        Ok(Frames {
            status: response.status().as_u16(),
            stream: response.into_body().into_data_stream(),
            buffer: Vec::new(),
        })
    }

    pub(crate) async fn next_frame(
        &self,
        frames: &mut Frames,
    ) -> Result<Option<Frame>, Box<dyn Error>> {
        loop {
            if let Some(header) = frames.buffer.get(..5) {
                let length = usize::try_from(u32::from_be_bytes([
                    header[1], header[2], header[3], header[4],
                ]))?;
                if frames.buffer.len() >= 5 + length {
                    let flags = header[0];
                    let payload: Vec<u8> = frames.buffer.drain(..5 + length).skip(5).collect();
                    let value = serde_json::from_slice(&payload)?;
                    return Ok(Some(if flags & 2 == 0 {
                        Frame::Message(value)
                    } else {
                        Frame::End(value)
                    }));
                }
            }
            match frames.stream.next().await {
                Some(chunk) => frames.buffer.extend_from_slice(&chunk?),
                None => return Ok(None),
            }
        }
    }

    pub(crate) async fn finish(
        &self,
        frames: &mut Frames,
    ) -> Result<(Vec<Value>, Value), Box<dyn Error>> {
        let mut messages = Vec::new();
        while let Some(frame) = self.next_frame(frames).await? {
            match frame {
                Frame::Message(message) => messages.push(message),
                Frame::End(end) => return Ok((messages, end)),
            }
        }
        Err(format!("stream ended without an end frame after {messages:?}").into())
    }

    pub(crate) async fn call(&self, path: &str, body: &Value) -> Result<Reply, Box<dyn Error>> {
        let request = Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(body)?))?;
        let response = self.router.clone().oneshot(request).await?;
        let status = response.status().as_u16();
        let bytes = to_bytes(response.into_body(), usize::MAX).await?;
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)?
        };
        Ok(Reply { status, body })
    }
}

/// The `lemma.v1.Failure` detail every engine error carries.
pub(crate) fn failure_of(body: &Value) -> v1::Failure {
    let Some(detail) = body["details"].as_array().and_then(|details| {
        details
            .iter()
            .find(|detail| detail["type"] == "lemma.v1.Failure")
    }) else {
        panic!("no lemma.v1.Failure detail in {body}");
    };
    let Some(encoded) = detail["value"].as_str() else {
        panic!("no detail value in {body}");
    };
    let Ok(bytes) = STANDARD_NO_PAD
        .decode(encoded)
        .or_else(|_| STANDARD.decode(encoded))
    else {
        panic!("detail value is not base64 in {body}");
    };
    let Ok(failure) = v1::Failure::decode_from_slice(&bytes) else {
        panic!("detail value is not a lemma.v1.Failure in {body}");
    };
    failure
}

pub(crate) fn field_failure(
    field: v1::field_violation::Field,
    rule: v1::field_violation::Rule,
) -> v1::Failure {
    fields_failure(vec![violation(field, rule)])
}

pub(crate) fn violation(
    field: v1::field_violation::Field,
    rule: v1::field_violation::Rule,
) -> v1::FieldViolation {
    v1::FieldViolation {
        field: field.into(),
        rule: rule.into(),
        ..Default::default()
    }
}

pub(crate) fn model_violation(
    field: v1::field_violation::Field,
    rule: v1::field_violation::Rule,
    model_index: u32,
    param_key: &str,
) -> v1::FieldViolation {
    v1::FieldViolation {
        field: field.into(),
        rule: rule.into(),
        model_index: Some(model_index),
        param_key: param_key.to_owned(),
        ..Default::default()
    }
}

pub(crate) fn fields_failure(violations: Vec<v1::FieldViolation>) -> v1::Failure {
    v1::Failure {
        kind: Some(Kind::InvalidArgument(Box::new(v1::InvalidArgument {
            reason: v1::invalid_argument::Reason::Field.into(),
            fields: violations,
            ..Default::default()
        }))),
        ..Default::default()
    }
}

pub(crate) fn not_found_failure(resource: v1::not_found::Resource) -> v1::Failure {
    v1::Failure {
        kind: Some(Kind::NotFound(Box::new(v1::NotFound {
            resource: resource.into(),
            ..Default::default()
        }))),
        ..Default::default()
    }
}

pub(crate) fn directory_failure(directory: &str) -> v1::Failure {
    v1::Failure {
        detail: directory.to_owned(),
        kind: Some(Kind::NotFound(Box::new(v1::NotFound {
            resource: v1::not_found::Resource::Directory.into(),
            ..Default::default()
        }))),
        ..Default::default()
    }
}

pub(crate) fn precondition_failure(reason: v1::failed_precondition::Reason) -> v1::Failure {
    v1::Failure {
        kind: Some(Kind::FailedPrecondition(Box::new(v1::FailedPrecondition {
            reason: reason.into(),
            ..Default::default()
        }))),
        ..Default::default()
    }
}

fn code_of(failure: &v1::Failure) -> &'static str {
    match failure.kind {
        Some(Kind::InvalidArgument(_)) => "invalid_argument",
        Some(Kind::NotFound(_)) => "not_found",
        Some(Kind::FailedPrecondition(_)) => "failed_precondition",
        Some(Kind::Unauthenticated(_)) => "unauthenticated",
        Some(Kind::PermissionDenied(_)) => "permission_denied",
        Some(Kind::ResourceExhausted(_)) => "resource_exhausted",
        Some(Kind::Unavailable(_)) => "unavailable",
        Some(Kind::DataLoss(_)) => "data_loss",
        Some(Kind::Internal(_)) => "internal",
        None => panic!("failure without a kind: {failure:?}"),
    }
}

pub(crate) fn assert_failure(reply: &Reply, expected: &v1::Failure) {
    let actual = failure_of(&reply.body);
    assert_eq!(&actual, expected, "failure of {reply:?}");
    assert_eq!(reply.body["code"], code_of(expected), "code of {reply:?}");
}

pub(crate) fn assert_internal_reply(reply: &Reply, detail_prefix: &str) {
    let failure = failure_of(&reply.body);
    assert_eq!(reply.status, 500, "internal status of {reply:?}");
    assert_eq!(reply.body["code"], "internal", "internal code of {reply:?}");
    assert!(
        matches!(failure.kind, Some(Kind::Internal(_))),
        "kind of {failure:?}"
    );
    assert!(
        failure.detail.starts_with(detail_prefix),
        "detail of {failure:?}"
    );
    assert_eq!(
        reply.body["message"], failure.detail,
        "message of {reply:?}"
    );
}

pub(crate) struct Frames {
    pub(crate) status: u16,
    stream: BodyDataStream,
    buffer: Vec<u8>,
}

#[derive(Debug)]
pub(crate) enum Frame {
    Message(Value),
    End(Value),
}

pub(crate) fn assert_stream_failure(end: &Value, expected: &v1::Failure) {
    let Some(error) = end.get("error") else {
        panic!("no error in end frame {end}");
    };
    let actual = failure_of(error);
    assert_eq!(&actual, expected, "failure of {end}");
    assert_eq!(error["code"], code_of(expected), "code of {end}");
}

/// What a rejected call returns: one exact failure, or an internal failure
/// whose detail starts with the given prefix.
#[derive(Debug)]
pub(crate) enum Expected {
    Failure(v1::Failure),
    Internal(&'static str),
}

pub(crate) fn assert_expected(reply: &Reply, expected: &Expected) {
    match expected {
        Expected::Failure(failure) => assert_failure(reply, failure),
        Expected::Internal(prefix) => assert_internal_reply(reply, prefix),
    }
}

pub(crate) fn assert_stream_expected(end: &Value, expected: &Expected) {
    match expected {
        Expected::Failure(failure) => assert_stream_failure(end, failure),
        Expected::Internal(prefix) => {
            let Some(error) = end.get("error") else {
                panic!("no error in end frame {end}");
            };
            let failure = failure_of(error);
            assert_eq!(error["code"], "internal", "code of {end}");
            assert!(
                matches!(failure.kind, Some(Kind::Internal(_))),
                "kind of {failure:?}"
            );
            assert!(failure.detail.starts_with(prefix), "detail of {failure:?}");
        }
    }
}

// --- Native engine helpers ---

/// An engine over a temporary data directory that outlives it.
pub(crate) async fn open_engine() -> Result<(DataDir, Engine), Box<dyn Error>> {
    let dir = DataDir::new();
    let engine = Engine::open(&dir.0).await?;
    Ok((dir, engine))
}

/// The reply value of a call, whose `Reply` variant has the name of its `Request`.
macro_rules! call {
    ($engine:expr, $name:ident $(($request:expr))?) => {
        match $engine.call(Request::$name $(($request))?).await {
            Ok(Reply::$name(reply)) => reply,
            other => panic!("{} answered {other:?}", stringify!($name)),
        }
    };
}
pub(crate) use call;

pub(crate) fn rejected(reason: FailureReason) -> Failure {
    Failure::new(reason, String::new())
}

pub(crate) fn broken_fields(violations: Vec<(Field, FieldRule)>) -> Failure {
    let violations = violations
        .into_iter()
        .map(|(field, rule)| FieldViolation::new(field, rule))
        .collect();
    rejected(FailureReason::InvalidFields(violations))
}

pub(crate) fn assert_internal<R: Debug>(answer: &Result<R, Failure>, detail_prefix: &str) {
    assert!(
        matches!(
            answer,
            Err(Failure { reason: FailureReason::Internal, detail })
                if detail.starts_with(detail_prefix)
        ),
        "expected an internal failure `{detail_prefix}…`, got {answer:?}"
    );
}

// --- Agent test helpers ---
use std::fmt::Debug;
use std::sync::Arc;

use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, Connector, ContextWindowRegistry, Endpoint, Failure,
    FailureReason, Field, FieldRule, FieldViolation, ModelCapabilities, ModelError, ModelRequest,
    ParamDomain, ParamSpec,
};
use lemma_engine::agent::{
    Agent, AgentError, BranchTarget, InputDelivery, SendInputRequest, SessionEvent, TurnParams,
    WebSearchMode,
};
use lemma_exec::adapter::HttpTransport;
use lemma_store::provider::{CreateProviderInput, ProviderModel, ProviderService};
use lemma_store::session::{
    Message as StoredMessage, SessionEntry, SessionLogWriter, SessionService,
};

/// Messages of `session_id` replayed from its log, in append order.
pub(crate) async fn logged_messages(
    sessions: &SessionService,
    session_id: Uuid,
) -> Result<Vec<StoredMessage>, Box<dyn Error>> {
    let (parsed, _) = SessionLogWriter::load(sessions.log_path(session_id)).await?;
    Ok(parsed.messages)
}

/// Events of `session_id` with `seq > after_seq`, flattened from the engine's watch frames.
pub(crate) fn watch_events<C: Connector, T: HttpTransport + Debug>(
    agent: &Agent<C, T>,
    session_id: Uuid,
    after_seq: u64,
) -> Result<impl Stream<Item = SessionEvent> + Send + 'static + use<C, T>, AgentError> {
    let frames = agent.watch_session_frames(session_id, after_seq, 0)?;
    Ok(frames.flat_map(|frame| stream::iter(frame.events)))
}

/// Appends `messages` to their session logs as an earlier engine run would have.
pub(crate) async fn append_logged(
    sessions: &SessionService,
    messages: &[&StoredMessage],
) -> Result<(), Box<dyn Error>> {
    for &message in messages {
        let (_, mut log) = SessionLogWriter::load(sessions.log_path(message.session_id)).await?;
        log.append(&[SessionEntry::from(message)]).await?;
    }
    Ok(())
}

#[derive(Debug)]
pub(crate) struct SharedAdapter<A>(Arc<A>);

impl<A: Adapter + 'static> Adapter for SharedAdapter<A> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.0.stream(req).await
    }
}

#[derive(Debug)]
pub(crate) struct SharedConnector<A>(Arc<A>);

impl<A: Adapter + 'static> Connector for SharedConnector<A> {
    type Adapter = SharedAdapter<A>;

    fn connect(&self, _endpoint: Endpoint) -> SharedAdapter<A> {
        SharedAdapter(Arc::clone(&self.0))
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(Vec::new())
    }

    async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
        Err(ModelError::new(Failure::new(
            FailureReason::ProviderUnreachable,
            "models.dev unreachable".to_owned(),
        )))
    }
}

pub(crate) struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self, Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-agent-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) struct TestEnv<A: Adapter + 'static> {
    pub(crate) agent: Agent<SharedConnector<A>>,
    pub(crate) sessions: SessionService,
    pub(crate) session_id: Uuid,
    #[allow(dead_code)]
    pub(crate) provider_id: Uuid,
    data_dir: TempDir,
}

impl<A: Adapter + 'static> TestEnv<A> {
    pub(crate) fn request(&self) -> SendInputRequest {
        SendInputRequest {
            session_id: self.session_id,
            provider_id: self.provider_id,
            model: "m".to_owned(),
            content: "hello".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Tool,
            params: TurnParams::ModelDefaults,
        }
    }

    #[allow(dead_code)]
    pub(crate) async fn run(&self, req: SendInputRequest) -> Result<Vec<SessionEvent>, AgentError> {
        let session_id = req.session_id;
        self.agent.send_input(req).await?;
        Ok(watch_events(&self.agent, session_id, 0)?.collect().await)
    }

    pub(crate) fn session_log(&self) -> PathBuf {
        self.sessions.log_path(self.session_id)
    }

    pub(crate) fn data_dir(&self) -> &Path {
        &self.data_dir.0
    }
}

pub(crate) async fn setup<A: Adapter + 'static>(
    adapter: A,
    tool_calling: bool,
) -> Result<TestEnv<A>, Box<dyn Error>> {
    setup_with_window(adapter, tool_calling, 128_000).await
}

pub(crate) async fn setup_with_window<A: Adapter + 'static>(
    adapter: A,
    tool_calling: bool,
    context_window: u32,
) -> Result<TestEnv<A>, Box<dyn Error>> {
    let data_dir = TempDir::new()?;
    let sessions = SessionService::open(&data_dir.0).await?;
    let session_id = sessions.create(None).await?.id;
    let providers = Arc::new(ProviderService::open(
        &data_dir.0,
        SharedConnector(Arc::new(adapter)),
    )?);
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: format!("p-{}", Uuid::new_v4()),
            name: "Test".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![ProviderModel {
                id: "m".to_owned(),
                name: "m".to_owned(),
                enabled: true,
                context_window,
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
    let agent = Agent::new(sessions.clone(), providers, None);
    Ok(TestEnv {
        agent,
        sessions,
        session_id,
        provider_id,
        data_dir,
    })
}
