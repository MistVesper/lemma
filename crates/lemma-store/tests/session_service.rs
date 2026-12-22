//! Session flows against `.jsonl` logs, workspaces, and `drafts.json` in a temporary data directory.

use std::env;
use std::error::Error;
#[cfg(any(windows, target_os = "linux"))]
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, TimeDelta, Utc};
use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, Connector, ContentBlock, ContextWindowRegistry, Endpoint,
    Failure, FailureReason, Field, FieldRule, FieldViolation, Message as CoreMessage, ModelError,
    ModelRequest, StopReason, TextContent,
};
use lemma_store::provider::{CreateProviderInput, ProviderModel, ProviderService};
use lemma_store::session::{
    Message, MessageStatus, ParsedSessionLog, Session, SessionEntry, SessionError,
    SessionLogWriter, SessionService,
};
use tokio::task::JoinSet;
use uuid::Uuid;

struct DummyAdapter;
impl Adapter for DummyAdapter {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Err(ModelError::new(Failure::new(
            FailureReason::Internal,
            "unused".to_owned(),
        )))
    }
}
struct DummyConnector;
impl Connector for DummyConnector {
    type Adapter = DummyAdapter;
    fn connect(&self, _endpoint: Endpoint) -> DummyAdapter {
        DummyAdapter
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

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self, Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-session-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn at(millis: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(1_700_000_000_000 + millis).unwrap_or_default()
}

fn entry(
    session_id: Uuid,
    parent_id: Option<Uuid>,
    text: &str,
    created_at: DateTime<Utc>,
) -> Message {
    Message {
        id: Uuid::new_v4(),
        session_id,
        parent_id,
        body: CoreMessage::User {
            content: vec![ContentBlock::Text(TextContent {
                text: text.to_owned(),
            })],
        },
        status: MessageStatus::Done,
        failure: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at,
    }
}

fn assistant_entry(
    session_id: Uuid,
    parent_id: Option<Uuid>,
    text: &str,
    api_format: Option<ApiFormat>,
    created_at: DateTime<Utc>,
) -> Message {
    let mut message = entry(session_id, parent_id, text, created_at);
    message.body = CoreMessage::Assistant {
        content: vec![ContentBlock::Text(TextContent {
            text: text.to_owned(),
        })],
        stop_reason: StopReason::Stop,
        usage: None,
    };
    message.api_format = api_format;
    message
}

fn tool_result_entry(
    session_id: Uuid,
    parent_id: Option<Uuid>,
    tool_call_id: &str,
    tool_name: &str,
    created_at: DateTime<Utc>,
) -> Message {
    let mut message = entry(session_id, parent_id, "", created_at);
    message.body = CoreMessage::ToolResult {
        tool_call_id: tool_call_id.to_owned(),
        tool_name: tool_name.to_owned(),
        content: Vec::new(),
        is_error: false,
        details: None,
        started_at: None,
        finished_at: None,
    };
    message
}

async fn append(
    sessions: &SessionService,
    session_id: Uuid,
    records: &[SessionEntry],
) -> Result<(), Box<dyn Error>> {
    let (_, mut log) = SessionLogWriter::load(sessions.log_path(session_id)).await?;
    log.append(records).await?;
    Ok(())
}

async fn append_messages(
    sessions: &SessionService,
    messages: &[&Message],
) -> Result<(), Box<dyn Error>> {
    for &message in messages {
        append(sessions, message.session_id, &[SessionEntry::from(message)]).await?;
    }
    Ok(())
}

async fn append_chain(
    sessions: &SessionService,
    session_id: Uuid,
    count: i64,
) -> Result<Vec<Uuid>, Box<dyn Error>> {
    let mut ids = Vec::new();
    let mut parent_id = None;
    for n in 0..count {
        let message = entry(session_id, parent_id, &format!("m{n}"), at(n));
        parent_id = Some(message.id);
        ids.push(message.id);
        append_messages(sessions, &[&message]).await?;
    }
    Ok(ids)
}

async fn logged_messages(
    sessions: &SessionService,
    session_id: Uuid,
) -> Result<Vec<Message>, SessionError> {
    Ok(read_log(&sessions.log_path(session_id)).await?.messages)
}

async fn read_log(path: &Path) -> Result<ParsedSessionLog, SessionError> {
    let (parsed, _) = SessionLogWriter::load(path.to_owned()).await?;
    Ok(parsed)
}

fn record_line(message: &Message) -> Result<Vec<u8>, serde_json::Error> {
    let mut line = serde_json::to_vec(&SessionEntry::from(message))?;
    line.push(b'\n');
    Ok(line)
}

fn set_read_only(path: &Path) -> Result<fs::Permissions, Box<dyn Error>> {
    let original = fs::metadata(path)?.permissions();
    let mut read_only = original.clone();
    read_only.set_readonly(true);
    fs::set_permissions(path, read_only)?;
    Ok(original)
}

#[tokio::test]
async fn a_session_stores_the_canonical_path_of_its_directory() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let dir = TempDir::new()?;
    let canonical = dunce::canonicalize(&dir.0)?;
    let spelled = dir.0.join(".");
    let sessions = SessionService::open(&data.0).await?;

    let bound = sessions.create(Some(&spelled)).await?;
    let unbound = sessions.create(None).await?;
    let found = sessions.find(bound.id);

    assert_eq!(
        bound.directory.as_deref().map(Path::new),
        Some(canonical.as_path()),
        "canonical directory"
    );
    assert_eq!(unbound.directory, None, "no directory");
    assert_eq!(
        sessions.log_path(bound.id),
        data.0.join("sessions").join(format!("{}.jsonl", bound.id))
    );
    assert_eq!(found, Some(bound), "find returns created session");
    Ok(())
}

#[tokio::test]
async fn a_directory_must_be_an_absolute_path_to_an_existing_directory()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let file = data.0.join("not-a-dir");
    fs::write(&file, "x")?;
    let missing = data.0.join("missing");
    let sessions = SessionService::open(&data.0).await?;

    for path in [Path::new("relative"), missing.as_path(), file.as_path()] {
        let created = sessions.create(Some(path)).await;
        assert!(
            matches!(created, Err(SessionError::DirectoryNotFound(_))),
            "{path:?}: {created:?}"
        );
    }
    assert!(sessions.list_sessions().is_empty(), "no session");
    Ok(())
}

#[cfg(any(windows, target_os = "linux"))]
#[tokio::test]
async fn a_directory_whose_path_is_not_unicode_is_not_found() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let dir = data.0.join(non_unicode_name());
    fs::create_dir(&dir)?;
    let sessions = SessionService::open(&data.0).await?;

    let created = sessions.create(Some(&dir)).await;

    assert!(
        matches!(created, Err(SessionError::DirectoryNotFound(_))),
        "{created:?}"
    );
    Ok(())
}

#[cfg(windows)]
fn non_unicode_name() -> OsString {
    use std::os::windows::ffi::OsStringExt;

    OsString::from_wide(&[0xd800])
}

#[cfg(target_os = "linux")]
fn non_unicode_name() -> OsString {
    use std::os::unix::ffi::OsStringExt;

    OsString::from_vec(vec![0xff])
}

#[tokio::test]
async fn deleting_removes_the_draft_then_the_log_keeps_the_workspace_and_can_be_retried()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let kept = sessions.create(None).await?;
    append_chain(&sessions, kept.id, 2).await?;
    let doomed = sessions.create(None).await?;
    let workspace = sessions.workspace_path(doomed.id);
    let log_path = sessions.log_path(doomed.id);
    let staged_drafts = data.0.join("drafts.json.tmp");
    sessions.set_draft(Some(doomed.id), "unsent").await?;
    fs::create_dir_all(&workspace)?;
    fs::write(workspace.join("kept.txt"), "kept")?;

    fs::create_dir(&staged_drafts)?;
    let blocked_draft = sessions.delete(doomed.id).await;
    assert!(
        matches!(blocked_draft, Err(SessionError::Store(_))),
        "{blocked_draft:?}"
    );
    assert!(sessions.find(doomed.id).is_some(), "listed");
    assert_eq!(sessions.draft(Some(doomed.id)).await, "unsent");
    assert!(log_path.exists(), "the log outlives the draft");

    fs::remove_dir(&staged_drafts)?;
    fs::remove_file(&log_path)?;
    fs::create_dir(&log_path)?;
    let blocked_log = sessions.delete(doomed.id).await;
    assert!(
        matches!(blocked_log, Err(SessionError::Store(_))),
        "{blocked_log:?}"
    );
    assert!(sessions.find(doomed.id).is_some(), "listed");
    assert_eq!(sessions.draft(Some(doomed.id)).await, "", "draft removed");

    fs::remove_dir(&log_path)?;
    sessions.delete(doomed.id).await?;
    let again = sessions.delete(doomed.id).await;

    assert!(matches!(again, Err(SessionError::NotFound)), "{again:?}");
    let listed: Vec<Uuid> = sessions.list_sessions().iter().map(|s| s.id).collect();
    assert_eq!(listed, [kept.id], "only the deleted session is gone");
    assert_eq!(fs::read_to_string(workspace.join("kept.txt"))?, "kept");
    assert_eq!(logged_messages(&sessions, kept.id).await?.len(), 2);
    let reopened = SessionService::open(&data.0).await?;
    assert_eq!(reopened.list_sessions().len(), 1, "after a restart");
    assert_eq!(reopened.draft(Some(doomed.id)).await, "");
    Ok(())
}

#[tokio::test]
async fn drafts_are_kept_per_session_until_cleared_or_their_session_is_deleted()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let deleted = sessions.create(None).await?;
    let cleared = sessions.create(None).await?;
    let kept = sessions.create(None).await?;

    sessions.set_draft(Some(deleted.id), "first").await?;
    sessions
        .set_draft(Some(deleted.id), "first, edited")
        .await?;
    sessions.set_draft(Some(cleared.id), "cleared").await?;
    sessions.set_draft(Some(kept.id), "kept").await?;
    sessions.set_draft(None, "next session").await?;
    let edited = sessions.draft(Some(deleted.id)).await;
    let next_session = sessions.draft(None).await;

    sessions.set_draft(Some(cleared.id), "").await?;
    sessions.set_draft(None, "").await?;
    sessions.delete(deleted.id).await?;
    let late_write = sessions.set_draft(Some(deleted.id), "late").await;
    let late_clear = sessions.set_draft(Some(deleted.id), "").await;

    assert_eq!(edited, "first, edited", "a draft write replaces the text");
    assert_eq!(next_session, "next session");
    assert_eq!(sessions.draft(Some(kept.id)).await, "kept");
    assert_eq!(
        sessions.draft(Some(cleared.id)).await,
        "",
        "empty text deletes"
    );
    assert_eq!(sessions.draft(None).await, "", "empty text deletes");
    assert_eq!(
        sessions.draft(Some(deleted.id)).await,
        "",
        "deleting a session deletes its draft"
    );
    assert!(
        matches!(late_write, Err(SessionError::NotFound)),
        "a draft needs its session: {late_write:?}"
    );
    assert!(
        late_clear.is_ok(),
        "clearing an absent draft: {late_clear:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_parsed_log_replays_messages_labels_title_and_the_active_leaf()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let session = sessions.create(None).await?;
    let log_path = sessions.log_path(session.id);

    let empty = read_log(&log_path).await?;
    assert_eq!(
        empty.session(),
        session,
        "a new log replays the created session"
    );
    assert!(empty.messages.is_empty(), "a new log has no messages");

    let m0 = entry(session.id, None, "m0", at(0));
    let m1 = assistant_entry(session.id, Some(m0.id), "a1", None, at(10));
    let mut m2 = assistant_entry(session.id, Some(m0.id), "a2", None, at(20));
    m2.status = MessageStatus::Error;
    m2.failure = Some(Failure::new(
        FailureReason::ReplyInterrupted,
        "upstream closed".to_owned(),
    ));
    let m3 = tool_result_entry(session.id, Some(m1.id), "c1", "bash", at(25));
    append_messages(&sessions, &[&m0, &m1, &m2, &m3]).await?;
    for record in [
        SessionEntry::Label {
            target_id: m0.id,
            label: Some("root".to_owned()),
            created_at: at(30),
        },
        SessionEntry::Leaf {
            leaf_id: Some(m2.id),
            updated_at: at(40),
        },
        SessionEntry::SessionInfo {
            title: "Plans".to_owned(),
            updated_at: at(50),
        },
    ] {
        append(&sessions, session.id, &[record]).await?;
    }

    let parsed = read_log(&log_path).await?;
    let ids: Vec<Uuid> = parsed.messages.iter().map(|m| m.id).collect();
    assert_eq!(ids, [m0.id, m1.id, m2.id, m3.id], "append order");
    assert_eq!(parsed.leaf_id, Some(m2.id), "active leaf");
    assert_eq!(parsed.title, "Plans");
    assert_eq!(parsed.updated_at, at(50), "latest entry timestamp");
    assert_eq!(
        parsed.messages[0].label.as_deref(),
        Some("root"),
        "projected label"
    );
    assert_eq!(parsed.messages[0].role(), "user");
    assert_eq!(parsed.messages[2].role(), "assistant");
    assert_eq!(parsed.messages[3].role(), "tool");
    assert_eq!(parsed.messages[2].status, MessageStatus::Error);
    assert_eq!(
        parsed.messages[2].failure,
        Some(Failure::new(
            FailureReason::ReplyInterrupted,
            "upstream closed".to_owned()
        )),
        "a failed reply keeps its failure"
    );
    Ok(())
}

#[tokio::test]
async fn a_stored_failure_round_trips_its_reason_and_detail() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let session = sessions.create(None).await?;

    let failures = [
        Failure::new(
            FailureReason::ContextLimit,
            "estimated 200000 tokens over a 128000 window".to_owned(),
        ),
        Failure::new(FailureReason::ModelNotFound, String::new()),
        Failure::new(
            FailureReason::EndpointMismatch,
            "upstream answered HTML".to_owned(),
        ),
        Failure::new(FailureReason::ApiKeyInvalid, "upstream 401".to_owned()),
        Failure::new(FailureReason::ProviderDenied, String::new()),
        Failure::new(FailureReason::RateLimited, "upstream 429".to_owned()),
        Failure::new(FailureReason::ProviderFailure, "upstream 503".to_owned()),
        Failure::new(
            FailureReason::ApiKeyUnreadable,
            "crypto: decrypt failed".to_owned(),
        ),
        Failure::new(FailureReason::Internal, "unexpected None".to_owned()),
        Failure::new(
            FailureReason::InvalidFields(vec![FieldViolation::new(
                Field::ModelParam {
                    model_index: 2,
                    param_key: "temperature".to_owned(),
                },
                FieldRule::OutOfRange,
            )]),
            String::new(),
        ),
    ];

    for (index, failure) in failures.iter().enumerate() {
        let mut message = assistant_entry(session.id, None, "reply", None, at(index as i64));
        message.status = MessageStatus::Error;
        message.failure = Some(failure.clone());
        append_messages(&sessions, &[&message]).await?;
    }

    let parsed = read_log(&sessions.log_path(session.id)).await?;
    let replayed: Vec<Option<Failure>> =
        parsed.messages.iter().map(|m| m.failure.clone()).collect();
    let expected: Vec<Option<Failure>> = failures.into_iter().map(Some).collect();
    assert_eq!(replayed, expected, "every failure survives the log");
    Ok(())
}

#[tokio::test]
async fn clones_share_one_session_list_with_recent_sessions_first() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let clone = sessions.clone();
    let older = sessions.create(None).await?;
    let newer = clone.create(None).await?;

    let recorded = Session {
        title: "Renamed".to_owned(),
        leaf_id: Some(Uuid::new_v4()),
        updated_at: newer.updated_at + TimeDelta::seconds(1),
        ..older.clone()
    };
    clone.record_append(&recorded);

    assert_eq!(sessions.find(older.id), Some(recorded));
    let order: Vec<Uuid> = sessions.list_sessions().iter().map(|s| s.id).collect();
    assert_eq!(order, [older.id, newer.id], "most recently updated first");
    sessions.delete(newer.id).await?;
    assert_eq!(clone.find(newer.id), None);
    Ok(())
}

#[tokio::test]
async fn a_batch_is_one_record_per_line_and_a_torn_last_line_keeps_the_others()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let session = sessions.create(None).await?;
    let log_path = sessions.log_path(session.id);
    let first = entry(session.id, None, "first", at(0));
    let second = assistant_entry(session.id, Some(first.id), "second", None, at(1));
    let third = entry(session.id, Some(second.id), "third", at(2));
    let batch = [&first, &second, &third].map(SessionEntry::from);

    append(&sessions, session.id, &batch).await?;

    let written = fs::read_to_string(&log_path)?;
    assert_eq!(written.lines().count(), 4, "the header and three records");
    assert!(written.ends_with('\n'), "every record ends its line");

    let torn = written.len() - 10;
    fs::write(&log_path, &written[..torn])?;
    let reopened = SessionService::open(&data.0).await?;

    assert_eq!(
        reopened.find(session.id).and_then(|s| s.leaf_id),
        Some(second.id),
        "the last complete record is the active leaf"
    );
    let complete: String = written.split_inclusive('\n').take(3).collect();
    assert_eq!(
        fs::read_to_string(&log_path)?,
        complete,
        "only the torn line is truncated"
    );
    let kept = logged_messages(&reopened, session.id).await?;
    assert_eq!(kept, [first, second]);
    Ok(())
}

#[tokio::test]
async fn records_past_the_last_good_record_are_cut_by_the_next_append() -> Result<(), Box<dyn Error>>
{
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let session = sessions.create(None).await?;
    let log_path = sessions.log_path(session.id);
    let (_, mut log) = SessionLogWriter::load(log_path.clone()).await?;
    let first = entry(session.id, None, "first", at(0));
    log.append(&[SessionEntry::from(&first)]).await?;
    let saved = fs::read(&log_path)?;
    let failed = entry(session.id, Some(first.id), "failed", at(1));
    let also_failed = entry(session.id, Some(failed.id), "also failed", at(2));
    let leftover = [
        saved.clone(),
        record_line(&failed)?,
        record_line(&also_failed)?,
    ];
    fs::write(&log_path, leftover.concat())?;

    let next = entry(session.id, Some(first.id), "next", at(3));
    log.append(&[SessionEntry::from(&next)]).await?;

    assert_eq!(fs::read(&log_path)?, [saved, record_line(&next)?].concat());
    Ok(())
}

#[tokio::test]
async fn a_torn_tail_is_cut_by_the_first_append_and_kept_by_load() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let session = sessions.create(None).await?;
    let log_path = sessions.log_path(session.id);
    let header = fs::read(&log_path)?;
    let torn = [header.as_slice(), b"{\"type\":\"leaf\""].concat();
    fs::write(&log_path, &torn)?;

    let (_, mut log) = SessionLogWriter::load(log_path.clone()).await?;
    assert_eq!(fs::read(&log_path)?, torn, "loading modifies nothing");
    let message = entry(session.id, None, "first", at(0));
    log.append(&[SessionEntry::from(&message)]).await?;

    assert_eq!(
        fs::read(&log_path)?,
        [header, record_line(&message)?].concat()
    );
    Ok(())
}

#[tokio::test]
async fn a_log_shorter_than_its_last_good_record_is_an_error_and_kept() -> Result<(), Box<dyn Error>>
{
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let session = sessions.create(None).await?;
    let log_path = sessions.log_path(session.id);
    let header = fs::read(&log_path)?;
    let (_, mut log) = SessionLogWriter::load(log_path.clone()).await?;
    let first = entry(session.id, None, "first", at(0));
    log.append(&[SessionEntry::from(&first)]).await?;
    fs::write(&log_path, &header)?;

    let second = entry(session.id, Some(first.id), "second", at(1));
    let appended = log.append(&[SessionEntry::from(&second)]).await;

    assert!(
        matches!(&appended, Err(SessionError::Store(message)) if message.contains("shorter")),
        "{appended:?}"
    );
    assert_eq!(fs::read(&log_path)?, header);
    Ok(())
}

#[tokio::test]
async fn a_writer_appends_again_after_a_failed_append() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let session = sessions.create(None).await?;
    let log_path = sessions.log_path(session.id);
    let header = fs::read(&log_path)?;
    let (_, mut log) = SessionLogWriter::load(log_path.clone()).await?;
    let message = entry(session.id, None, "first", at(0));
    let records = [SessionEntry::from(&message)];

    let writable = set_read_only(&log_path)?;
    let failed = log.append(&records).await;
    let kept = fs::read(&log_path)?;
    fs::set_permissions(&log_path, writable)?;
    log.append(&records).await?;

    assert!(matches!(failed, Err(SessionError::Store(_))), "{failed:?}");
    assert_eq!(kept, header, "a failed append changes nothing");
    assert_eq!(
        fs::read(&log_path)?,
        [header, record_line(&message)?].concat()
    );
    Ok(())
}

#[tokio::test]
async fn deleting_a_provider_keeps_the_messages_and_sessions_that_used_it()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let providers = ProviderService::open(&data.0, "test-secret-key", DummyConnector)?;
    let sessions = SessionService::open(&data.0).await?;
    let provider = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "main".to_owned(),
            name: "Main".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-original".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![ProviderModel::new(
                "model-a",
                ApiFormat::OpenAiCompatible,
                128_000,
            )],
        })
        .await?;
    let session = sessions.create(None).await?;
    let mut answer = assistant_entry(
        session.id,
        None,
        "hello",
        Some(ApiFormat::OpenAiCompatible),
        at(0),
    );
    answer.provider_id = Some(provider.id);
    answer.model = Some("model-a".to_owned());
    let answer_id = answer.id;
    append_messages(&sessions, &[&answer]).await?;

    providers.delete(provider.id).await?;

    let messages = logged_messages(&sessions, session.id).await?;
    let [kept] = messages.as_slice() else {
        return Err(format!("expected one message: {messages:?}").into());
    };
    assert_eq!(kept.id, answer_id);
    assert_eq!(kept.provider_id, Some(provider.id));
    assert_eq!(kept.model.as_deref(), Some("model-a"));
    assert_eq!(kept.api_format, Some(ApiFormat::OpenAiCompatible));
    assert!(sessions.find(session.id).is_some(), "session kept");
    Ok(())
}

#[tokio::test]
async fn a_failed_log_or_draft_write_is_reported_and_changes_nothing() -> Result<(), Box<dyn Error>>
{
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    fs::write(data.0.join("sessions"), "not a directory")?;
    let created = sessions.create(None).await;
    assert!(
        matches!(created, Err(SessionError::Store(_))),
        "{created:?}"
    );
    assert!(sessions.list_sessions().is_empty(), "no session is listed");
    fs::remove_file(data.0.join("sessions"))?;

    let session = sessions.create(None).await?;
    let missing_log = SessionLogWriter::load(sessions.log_path(Uuid::new_v4())).await;
    assert!(
        matches!(missing_log, Err(SessionError::Store(_))),
        "appending needs an existing log: {missing_log:?}"
    );

    sessions.set_draft(Some(session.id), "stored").await?;
    sessions.set_draft(None, "stored too").await?;
    let staged = data.0.join("drafts.json.tmp");
    fs::create_dir(&staged)?;
    for (target, text) in [
        (Some(session.id), "changed"),
        (Some(session.id), ""),
        (None, "changed"),
        (None, ""),
    ] {
        let failed = sessions.set_draft(target, text).await;
        assert!(
            matches!(&failed, Err(SessionError::Store(message)) if message.contains("drafts.json")),
            "{target:?} {text:?}: {failed:?}"
        );
    }
    sessions.set_draft(None, "stored too").await?;
    assert_eq!(sessions.draft(Some(session.id)).await, "stored");
    assert_eq!(sessions.draft(None).await, "stored too");

    fs::remove_dir(&staged)?;
    sessions.set_draft(None, "changed").await?;
    let reopened = SessionService::open(&data.0).await?;
    assert_eq!(reopened.draft(Some(session.id)).await, "stored");
    assert_eq!(reopened.draft(None).await, "changed");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_drafts_never_overwrite_each_other() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let mut writes = JoinSet::new();
    let mut expected = Vec::new();
    for n in 0..16 {
        let session = sessions.create(None).await?;
        let text = format!("draft {n}");
        expected.push((session.id, text.clone()));
        let sessions = sessions.clone();
        writes.spawn(async move { sessions.set_draft(Some(session.id), &text).await });
    }
    for written in writes.join_all().await {
        written?;
    }

    let reopened = SessionService::open(&data.0).await?;
    for (id, text) in expected {
        assert_eq!(sessions.draft(Some(id)).await, text);
        assert_eq!(reopened.draft(Some(id)).await, text);
    }
    Ok(())
}

#[tokio::test]
async fn an_unparsable_drafts_file_fails_to_open_by_name_and_is_kept() -> Result<(), Box<dyn Error>>
{
    let data = TempDir::new()?;
    let path = data.0.join("drafts.json");
    fs::write(&path, "not json")?;

    let opened = SessionService::open(&data.0).await;

    assert!(
        matches!(&opened, Err(SessionError::Store(message)) if message.contains(&path.display().to_string())),
        "{opened:?}"
    );
    assert_eq!(fs::read_to_string(&path)?, "not json");
    Ok(())
}

#[tokio::test]
async fn malformed_or_corrupt_jsonl_logs_fail_as_store_errors() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let session = sessions.create(None).await?;
    let log_path = sessions.log_path(session.id);
    let header_line = fs::read_to_string(&log_path)?;

    let msg = assistant_entry(session.id, None, "hello", Some(ApiFormat::Anthropic), at(0));
    append_messages(&sessions, &[&msg]).await?;
    let with_msg = fs::read_to_string(&log_path)?;

    let label_line = format!(
        "{{\"type\":\"label\",\"target_id\":\"{}\",\"label\":\"dangling\",\"created_at\":\"2026-01-01T00:00:00Z\"}}\n",
        Uuid::new_v4()
    );
    let leaf_line = format!(
        "{{\"type\":\"leaf\",\"leaf_id\":\"{}\",\"updated_at\":\"2026-01-01T00:00:01Z\"}}\n",
        Uuid::new_v4()
    );
    let unknown_label_target = format!("{with_msg}{label_line}");
    let unknown_leaf_target = format!("{with_msg}{leaf_line}");

    let bogus_format = with_msg.replace("\"anthropic\"", "\"bogus\"");
    let duplicate_header = format!("{header_line}{header_line}");
    let wrong_version = header_line.replace("\"version\":1", "\"version\":2");
    for (case, content) in [
        ("empty log", ""),
        ("invalid json", "not-json\n"),
        ("wrong header version", wrong_version.as_str()),
        ("duplicate header", duplicate_header.as_str()),
        ("unknown api format", bogus_format.as_str()),
        (
            "label for an unknown message",
            unknown_label_target.as_str(),
        ),
        ("leaf at an unknown message", unknown_leaf_target.as_str()),
    ] {
        fs::write(&log_path, content)?;
        let err = read_log(&log_path).await.err();
        assert!(
            matches!(err, Some(SessionError::Store(_))),
            "{case}: expected Store error, got {err:?}"
        );
    }

    for (case, content) in [("empty log", ""), ("torn header", "{\"type\":\"header\"")] {
        fs::write(&log_path, content)?;
        let opened = SessionLogWriter::load(log_path.clone()).await;
        assert!(
            matches!(opened, Err(SessionError::Store(_))),
            "{case}: appending needs a complete header line: {opened:?}"
        );
    }

    fs::remove_file(&log_path)?;
    fs::create_dir_all(&log_path)?;
    let dir_err = read_log(&log_path).await.err();
    assert!(matches!(dir_err, Some(SessionError::Store(_))));
    Ok(())
}

#[tokio::test]
async fn opening_lists_the_sessions_their_logs_describe() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let branched = sessions.create(None).await?;
    let u0 = entry(branched.id, None, "q", at(1));
    let a1 = assistant_entry(branched.id, Some(u0.id), "branch 1", None, at(2));
    let a2 = assistant_entry(branched.id, Some(u0.id), "branch 2", None, at(3));
    append_messages(&sessions, &[&u0, &a1, &a2]).await?;
    for record in [
        SessionEntry::SessionInfo {
            title: "Branched".to_owned(),
            updated_at: at(4),
        },
        SessionEntry::Label {
            target_id: a1.id,
            label: Some("kept".to_owned()),
            created_at: at(5),
        },
        SessionEntry::Leaf {
            leaf_id: Some(a1.id),
            updated_at: at(6),
        },
    ] {
        append(&sessions, branched.id, &[record]).await?;
    }

    let rewound = sessions.create(None).await?;
    let ru = entry(rewound.id, None, "rq", at(7));
    let ra = assistant_entry(rewound.id, Some(ru.id), "ra", None, at(8));
    append_messages(&sessions, &[&ru, &ra]).await?;
    let rewind = SessionEntry::Leaf {
        leaf_id: None,
        updated_at: at(9),
    };
    append(&sessions, rewound.id, &[rewind]).await?;

    let user_leaf = sessions.create(None).await?;
    let lu = entry(user_leaf.id, None, "lq", at(10));
    let la = assistant_entry(user_leaf.id, Some(lu.id), "la", None, at(11));
    append_messages(&sessions, &[&lu, &la]).await?;
    let back_to_user = SessionEntry::Leaf {
        leaf_id: Some(lu.id),
        updated_at: at(12),
    };
    append(&sessions, user_leaf.id, &[back_to_user]).await?;

    let reopened = SessionService::open(&data.0).await?;

    let rebuilt_branched = reopened.find(branched.id).ok_or("branched missing")?;
    assert_eq!(rebuilt_branched.title, "Branched");
    assert_eq!(
        rebuilt_branched.leaf_id,
        Some(a1.id),
        "SessionEntry::Leaf replayed"
    );
    assert_eq!(rebuilt_branched.updated_at, at(6));
    let rebuilt_rewound = reopened.find(rewound.id).ok_or("rewound missing")?;
    assert_eq!(
        rebuilt_rewound.leaf_id, None,
        "SessionEntry::Leaf(None) replayed"
    );
    let rebuilt_user_leaf = reopened.find(user_leaf.id).ok_or("user leaf missing")?;
    assert_eq!(
        rebuilt_user_leaf.leaf_id,
        Some(lu.id),
        "the recorded leaf is kept as written"
    );

    let file_data = TempDir::new()?;
    fs::write(file_data.0.join("sessions"), "not a directory")?;
    let broken = SessionService::open(&file_data.0).await;
    assert!(matches!(broken, Err(SessionError::Store(_))), "{broken:?}");
    Ok(())
}

#[tokio::test]
async fn opening_quarantines_corrupt_and_other_version_logs_and_lists_the_rest()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let sessions_dir = data.0.join("sessions");

    let corrupt = sessions.create(None).await?;
    let corrupt_path = sessions.log_path(corrupt.id);
    let mut corrupt_bytes = fs::read(&corrupt_path)?;
    corrupt_bytes.extend_from_slice(b"not-json\n");
    fs::write(&corrupt_path, corrupt_bytes)?;

    let source = sessions.create(None).await?;
    let renamed_id = Uuid::new_v4();
    fs::copy(sessions.log_path(source.id), sessions.log_path(renamed_id))?;

    let other = sessions.create(None).await?;
    let other_path = sessions.log_path(other.id);
    let other_log = fs::read_to_string(&other_path)?.replace("\"version\":1", "\"version\":2");
    fs::write(&other_path, &other_log)?;
    fs::write(sessions_dir.join("ignore.tmp"), "scratch")?;
    fs::write(sessions_dir.join("not-a-uuid.jsonl"), "{}\n")?;
    fs::create_dir_all(sessions_dir.join(format!("{}.jsonl", Uuid::new_v4())))?;

    let read_only = sessions.create(None).await?;
    let answered = entry(read_only.id, None, "read me", at(1));
    append_messages(&sessions, &[&answered]).await?;
    let read_only_path = sessions.log_path(read_only.id);
    let read_only_permissions = set_read_only(&read_only_path)?;

    let torn = sessions.create(None).await?;
    let torn_path = sessions.log_path(torn.id);
    append_chain(&sessions, torn.id, 1).await?;
    let mut torn_bytes = fs::read(&torn_path)?;
    torn_bytes.extend_from_slice(b"{\"type\":\"leaf\"");
    fs::write(&torn_path, &torn_bytes)?;
    let torn_permissions = set_read_only(&torn_path)?;

    let reopened = SessionService::open(&data.0).await?;
    fs::set_permissions(&read_only_path, read_only_permissions)?;
    fs::set_permissions(&torn_path, torn_permissions)?;

    let quarantined: Vec<String> = fs::read_dir(&sessions_dir)?
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".jsonl.corrupt-"))
        .collect();
    for (case, id) in [
        ("malformed line", corrupt.id),
        ("foreign header", renamed_id),
        ("other header version", other.id),
    ] {
        assert_eq!(reopened.find(id), None, "{case}: not listed");
        assert!(!sessions.log_path(id).exists(), "{case}: log moved aside");
        assert!(
            quarantined
                .iter()
                .any(|name| name.starts_with(&format!("{id}.jsonl.corrupt-"))),
            "{case}: quarantined as <id>.jsonl.corrupt-<ts>: {quarantined:?}"
        );
    }
    let moved_aside = quarantined
        .iter()
        .find(|name| name.starts_with(&other.id.to_string()))
        .ok_or("no quarantined log")?;
    assert_eq!(
        fs::read_to_string(sessions_dir.join(moved_aside))?,
        other_log,
        "a quarantined log keeps its content"
    );
    assert!(reopened.find(source.id).is_some(), "an intact log");
    assert_eq!(
        reopened.find(read_only.id).and_then(|s| s.leaf_id),
        Some(answered.id),
        "an intact read-only log is listed without write access"
    );
    assert!(
        reopened.find(torn.id).is_some(),
        "a log that cannot be truncated is listed"
    );
    assert_eq!(
        fs::read(&torn_path)?,
        torn_bytes,
        "the unrepaired log is left as is"
    );
    Ok(())
}

#[tokio::test]
async fn a_corrupt_log_that_cannot_be_moved_aside_is_skipped() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let intact = sessions.create(None).await?;
    let corrupt = sessions.create(None).await?;
    let corrupt_path = sessions.log_path(corrupt.id);
    fs::write(&corrupt_path, "not-json\n")?;
    let now = Utc::now().timestamp();
    for second in now..now + 60 {
        let occupied = format!("{}.jsonl.corrupt-{second}", corrupt.id);
        fs::create_dir(data.0.join("sessions").join(occupied))?;
    }

    let reopened = SessionService::open(&data.0).await?;

    let listed: Vec<Uuid> = reopened.list_sessions().iter().map(|s| s.id).collect();
    assert_eq!(listed, [intact.id]);
    assert_eq!(fs::read_to_string(&corrupt_path)?, "not-json\n");
    Ok(())
}

#[tokio::test]
async fn incomplete_tail_over_8kb_is_truncated_and_incomplete_creates_are_deleted()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let sessions = SessionService::open(&data.0).await?;
    let session = sessions.create(None).await?;
    let first = entry(session.id, None, "first", at(0));
    append_messages(&sessions, &[&first]).await?;
    let log_path = sessions.log_path(session.id);
    let valid_bytes = fs::read(&log_path)?;
    let valid_len = valid_bytes.len();

    let mut torn = valid_bytes;
    torn.extend_from_slice(&vec![b'x'; 12_000]);
    torn.extend_from_slice(b"\xe4\xbd");
    fs::write(&log_path, torn)?;

    let before = logged_messages(&sessions, session.id).await?;
    let second = entry(session.id, Some(first.id), "second", at(1));
    append_messages(&sessions, &[&second]).await?;
    let after = logged_messages(&sessions, session.id).await?;

    assert_eq!(
        before.iter().map(|m| m.id).collect::<Vec<_>>(),
        vec![first.id]
    );
    assert_eq!(
        after.iter().map(|m| m.id).collect::<Vec<_>>(),
        vec![first.id, second.id]
    );
    assert!(fs::metadata(&log_path)?.len() < (valid_len + 1000) as u64);

    let sessions_dir = data.0.join("sessions");
    let partial_header = sessions_dir.join(format!("{}.jsonl", Uuid::new_v4()));
    fs::write(&partial_header, vec![b'{'; 10_000])?;
    let empty = sessions_dir.join(format!("{}.jsonl", Uuid::new_v4()));
    fs::write(&empty, b"")?;
    let torn_session = sessions.create(None).await?;
    let torn_path = sessions.log_path(torn_session.id);
    let mut torn_bytes = fs::read(&torn_path)?;
    let header_len = torn_bytes.len();
    torn_bytes.extend_from_slice(b"{\"type\":\"leaf\"");
    fs::write(&torn_path, torn_bytes)?;

    let reopened = SessionService::open(&data.0).await?;
    assert!(!partial_header.exists());
    assert!(!empty.exists());
    assert_eq!(
        fs::metadata(&torn_path)?.len(),
        header_len as u64,
        "opening truncates a torn tail"
    );
    assert!(reopened.find(torn_session.id).is_some());
    Ok(())
}
