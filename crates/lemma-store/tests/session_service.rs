//! Session flows against a migrated `session_index` table and `.jsonl` logs.

use std::env;
use std::error::Error;
#[cfg(any(windows, target_os = "linux"))]
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, TimeDelta, Utc};
use lemma_core::failure;
use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, Connector, ContentBlock, ContextWindowRegistry, Endpoint,
    Message as CoreMessage, ModelError, ModelRequest, StopReason, TextContent,
};
use lemma_proto::lemma::v1;
use lemma_store::db;
use lemma_store::provider::{CreateProviderInput, ProviderModel, ProviderService};
use lemma_store::session::{
    Message, MessageStatus, Session, SessionEntry, SessionError, SessionService,
    append_entry_to_file, open_append_log, read_parsed_log,
};
use uuid::Uuid;

struct DummyAdapter;
impl Adapter for DummyAdapter {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Err(ModelError::new(failure::internal("unused".to_owned())))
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
        Err(ModelError::new(failure::unavailable(
            v1::unavailable::Reason::ProviderUnreachable,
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
    record: &SessionEntry,
) -> Result<(), Box<dyn Error>> {
    let mut log = open_append_log(&sessions.log_path(session_id)).await?;
    append_entry_to_file(&mut log, record).await?;
    Ok(())
}

async fn append_messages(
    sessions: &SessionService,
    messages: &[&Message],
) -> Result<(), Box<dyn Error>> {
    for &message in messages {
        append(sessions, message.session_id, &SessionEntry::from(message)).await?;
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
    Ok(read_parsed_log(&sessions.log_path(session_id))
        .await?
        .messages)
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
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);

    let bound = sessions.create(Some(&spelled)).await?;
    let unbound = sessions.create(None).await?;
    let found = sessions.find(bound.id).await?;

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
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);

    for path in [Path::new("relative"), missing.as_path(), file.as_path()] {
        let created = sessions.create(Some(path)).await;
        assert!(
            matches!(created, Err(SessionError::DirectoryNotFound(_))),
            "{path:?}: {created:?}"
        );
    }
    assert!(sessions.list_sessions().await?.is_empty(), "no session");
    Ok(())
}

#[cfg(any(windows, target_os = "linux"))]
#[tokio::test]
async fn a_directory_whose_path_is_not_unicode_is_not_found() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let dir = data.0.join(non_unicode_name());
    fs::create_dir(&dir)?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);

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
async fn deleting_a_session_deletes_its_log_first_and_handles_missing_or_directory_logs()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let doomed = sessions.create(None).await?;
    let unlinked = sessions.create(None).await?;
    let blocked = sessions.create(None).await?;
    let kept = sessions.create(None).await?;
    append_chain(&sessions, doomed.id, 3).await?;
    append_chain(&sessions, kept.id, 2).await?;

    sessions.delete(doomed.id).await?;
    let again = sessions.delete(doomed.id).await;

    fs::remove_file(sessions.log_path(unlinked.id))?;
    sessions.delete(unlinked.id).await?;

    let blocked_path = sessions.log_path(blocked.id);
    fs::remove_file(&blocked_path)?;
    fs::create_dir_all(&blocked_path)?;
    let blocked_delete = sessions.delete(blocked.id).await;

    assert!(
        !sessions.log_path(doomed.id).exists(),
        "deleted session's log"
    );
    assert_eq!(
        logged_messages(&sessions, kept.id).await?.len(),
        2,
        "other session's messages"
    );
    assert_eq!(
        sessions.list_sessions().await?.len(),
        2,
        "blocked and kept sessions remain in index when log removal fails"
    );
    assert!(
        matches!(again, Err(SessionError::NotFound)),
        "second delete: {again:?}"
    );
    assert!(
        matches!(blocked_delete, Err(SessionError::Store(_))),
        "directory at log path fails delete before index row removal: {blocked_delete:?}"
    );
    Ok(())
}

#[tokio::test]
async fn drafts_are_kept_per_session_until_cleared_or_their_session_is_deleted()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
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
    let edited = sessions.draft(Some(deleted.id)).await?;
    let next_session = sessions.draft(None).await?;

    sessions.set_draft(Some(cleared.id), "").await?;
    sessions.set_draft(None, "").await?;
    sessions.delete(deleted.id).await?;
    let late_write = sessions.set_draft(Some(deleted.id), "late").await;
    let late_clear = sessions.set_draft(Some(deleted.id), "").await;

    assert_eq!(edited, "first, edited", "a draft write replaces the text");
    assert_eq!(next_session, "next session");
    assert_eq!(sessions.draft(Some(kept.id)).await?, "kept");
    assert_eq!(
        sessions.draft(Some(cleared.id)).await?,
        "",
        "empty text deletes"
    );
    assert_eq!(sessions.draft(None).await?, "", "empty text deletes");
    assert_eq!(
        sessions.draft(Some(deleted.id)).await?,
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
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session = sessions.create(None).await?;
    let log_path = sessions.log_path(session.id);

    let empty = read_parsed_log(&log_path).await?;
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
    m2.failure = Some(failure::unavailable(
        v1::unavailable::Reason::ReplyInterrupted,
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
        append(&sessions, session.id, &record).await?;
    }

    let parsed = read_parsed_log(&log_path).await?;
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
        Some(failure::unavailable(
            v1::unavailable::Reason::ReplyInterrupted,
            "upstream closed".to_owned()
        )),
        "a failed reply keeps its failure"
    );
    Ok(())
}

#[tokio::test]
async fn a_stored_failure_round_trips_every_kind_reason_and_detail() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session = sessions.create(None).await?;

    let failures = [
        failure::invalid_argument(
            v1::invalid_argument::Reason::ContextLimit,
            "estimated 200000 tokens over a 128000 window".to_owned(),
        ),
        failure::not_found(v1::not_found::Resource::Model, String::new()),
        failure::failed_precondition(
            v1::failed_precondition::Reason::EndpointMismatch,
            "upstream answered HTML".to_owned(),
        ),
        failure::unauthenticated(
            v1::unauthenticated::Reason::ApiKeyInvalid,
            "upstream 401".to_owned(),
        ),
        failure::permission_denied(v1::permission_denied::Reason::ProviderDenied, String::new()),
        failure::resource_exhausted(
            v1::resource_exhausted::Reason::RateLimited,
            "upstream 429".to_owned(),
        ),
        failure::unavailable(
            v1::unavailable::Reason::ProviderFailure,
            "upstream 503".to_owned(),
        ),
        failure::data_loss(
            v1::data_loss::Reason::ApiKeyUnreadable,
            "crypto: decrypt failed".to_owned(),
        ),
        failure::internal("unexpected None".to_owned()),
        failure::invalid_fields(vec![v1::FieldViolation {
            field: v1::field_violation::Field::ModelParam.into(),
            rule: v1::field_violation::Rule::OutOfRange.into(),
            model_index: Some(2),
            param_key: "temperature".to_owned(),
            ..Default::default()
        }]),
    ];

    for (index, failure) in failures.iter().enumerate() {
        let mut message = assistant_entry(session.id, None, "reply", None, at(index as i64));
        message.status = MessageStatus::Error;
        message.failure = Some(failure.clone());
        append_messages(&sessions, &[&message]).await?;
    }

    let parsed = read_parsed_log(&sessions.log_path(session.id)).await?;
    let replayed: Vec<Option<v1::Failure>> =
        parsed.messages.iter().map(|m| m.failure.clone()).collect();
    let expected: Vec<Option<v1::Failure>> = failures.into_iter().map(Some).collect();
    assert_eq!(replayed, expected, "every failure kind survives the log");
    Ok(())
}

#[tokio::test]
async fn recording_an_append_updates_the_index_and_recent_sessions_come_first()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let older = sessions.create(None).await?;
    let newer = sessions.create(None).await?;

    let recorded = Session {
        title: "Renamed".to_owned(),
        leaf_id: Some(Uuid::new_v4()),
        updated_at: newer.updated_at + TimeDelta::seconds(1),
        ..older.clone()
    };
    sessions.record_log_append(&recorded, 10, 20).await?;

    assert_eq!(sessions.find(older.id).await?, Some(recorded));
    let order: Vec<Uuid> = sessions
        .list_sessions()
        .await?
        .iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(order, [older.id, newer.id], "most recently updated first");
    Ok(())
}

#[tokio::test]
async fn deleting_a_provider_keeps_the_messages_and_sessions_that_used_it()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let providers = ProviderService::new(db.clone(), "test-secret-key", DummyConnector);
    let sessions = SessionService::new(db, &data.0);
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
    assert!(sessions.find(session.id).await?.is_some(), "session kept");
    Ok(())
}

#[tokio::test]
async fn session_methods_report_database_and_log_failures() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db.clone(), &data.0);
    let session = sessions.create(None).await?;

    let missing_log = open_append_log(&sessions.log_path(Uuid::new_v4())).await;
    assert!(
        matches!(missing_log, Err(SessionError::Store(_))),
        "appending needs an existing log: {missing_log:?}"
    );

    sqlx::query("DROP TABLE session_index")
        .execute(db.pool())
        .await?;
    let listed = sessions.list_sessions().await;
    let found = sessions.find(session.id).await;
    let created = sessions.create(None).await;
    let deleted = sessions.delete(session.id).await;
    let synced = sessions.sync_index().await;
    let recorded = sessions.record_log_append(&session, 10, 20).await;
    let drafted = sessions.set_draft(Some(session.id), "text").await;
    sqlx::query("DROP TABLE session_drafts")
        .execute(db.pool())
        .await?;
    sqlx::query("DROP TABLE new_session_draft")
        .execute(db.pool())
        .await?;
    let session_draft = sessions.draft(Some(session.id)).await;
    let new_session_draft = sessions.draft(None).await;
    let cleared = sessions.set_draft(Some(session.id), "").await;
    let new_drafted = sessions.set_draft(None, "text").await;

    for (operation, failed) in [
        ("list sessions", listed.err()),
        ("find", found.err()),
        ("create", created.err()),
        ("delete", deleted.err()),
        ("sync index", synced.err()),
        ("record log append", recorded.err()),
        ("set draft", drafted.err()),
        ("session draft", session_draft.err()),
        ("new session draft", new_session_draft.err()),
        ("clear draft", cleared.err()),
        ("set new session draft", new_drafted.err()),
    ] {
        assert!(
            matches!(failed, Some(SessionError::Store(_))),
            "{operation} without its tables: {failed:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn malformed_or_corrupt_jsonl_logs_fail_as_store_errors() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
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
        let err = read_parsed_log(&log_path).await.err();
        assert!(
            matches!(err, Some(SessionError::Store(_))),
            "{case}: expected Store error, got {err:?}"
        );
    }

    for (case, content) in [("empty log", ""), ("torn header", "{\"type\":\"header\"")] {
        fs::write(&log_path, content)?;
        let opened = open_append_log(&log_path).await;
        assert!(
            matches!(opened, Err(SessionError::Store(_))),
            "{case}: appending needs a complete header line: {opened:?}"
        );
    }

    fs::remove_file(&log_path)?;
    fs::create_dir_all(&log_path)?;
    let dir_err = read_parsed_log(&log_path).await.err();
    assert!(matches!(dir_err, Some(SessionError::Store(_))));
    Ok(())
}

#[tokio::test]
async fn sync_index_skips_unchanged_logs_and_rebuilds_changed_ones_from_their_entries()
-> Result<(), Box<dyn Error>> {
    let empty_data = TempDir::new()?;
    let db = db::in_memory().await?;
    let fresh = SessionService::new(db.clone(), &empty_data.0);
    sqlx::query(
        "INSERT INTO session_index (
             id, title, leaf_id, directory, created_at, updated_at, file_size, mtime_ns
         )
         VALUES (?, 'stale', NULL, NULL, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 0, 0)",
    )
    .bind(Uuid::new_v4())
    .execute(db.pool())
    .await?;
    fresh.sync_index().await?;
    fresh.sync_index().await?;
    assert!(fresh.list_sessions().await?.is_empty());

    let data = TempDir::new()?;
    let sessions = SessionService::new(db.clone(), &data.0);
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
        append(&sessions, branched.id, &record).await?;
    }

    let rewound = sessions.create(None).await?;
    let ru = entry(rewound.id, None, "rq", at(7));
    let ra = assistant_entry(rewound.id, Some(ru.id), "ra", None, at(8));
    append_messages(&sessions, &[&ru, &ra]).await?;
    let rewind = SessionEntry::Leaf {
        leaf_id: None,
        updated_at: at(9),
    };
    append(&sessions, rewound.id, &rewind).await?;

    let user_leaf = sessions.create(None).await?;
    let lu = entry(user_leaf.id, None, "lq", at(10));
    let la = assistant_entry(user_leaf.id, Some(lu.id), "la", None, at(11));
    append_messages(&sessions, &[&lu, &la]).await?;
    let back_to_user = SessionEntry::Leaf {
        leaf_id: Some(lu.id),
        updated_at: at(12),
    };
    append(&sessions, user_leaf.id, &back_to_user).await?;

    sessions.sync_index().await?;

    let rebuilt_branched = sessions
        .find(branched.id)
        .await?
        .ok_or("branched missing")?;
    assert_eq!(rebuilt_branched.title, "Branched");
    assert_eq!(
        rebuilt_branched.leaf_id,
        Some(a1.id),
        "SessionEntry::Leaf replayed"
    );
    assert_eq!(rebuilt_branched.updated_at, at(6));
    let rebuilt_rewound = sessions.find(rewound.id).await?.ok_or("rewound missing")?;
    assert_eq!(
        rebuilt_rewound.leaf_id, None,
        "SessionEntry::Leaf(None) replayed"
    );
    let rebuilt_user_leaf = sessions
        .find(user_leaf.id)
        .await?
        .ok_or("user leaf missing")?;
    assert_eq!(
        rebuilt_user_leaf.leaf_id,
        Some(lu.id),
        "the recorded leaf is kept as written"
    );

    sqlx::query("UPDATE session_index SET title = 'CachedInIndex' WHERE id = ?")
        .bind(branched.id)
        .execute(db.pool())
        .await?;
    sessions.sync_index().await?;
    assert_eq!(
        sessions.find(branched.id).await?.ok_or("missing")?.title,
        "CachedInIndex",
        "unchanged (file_size, mtime_ns) skips reading the log"
    );

    let file_data = TempDir::new()?;
    fs::write(file_data.0.join("sessions"), "not a directory")?;
    let broken = SessionService::new(db, &file_data.0);
    assert!(matches!(
        broken.sync_index().await,
        Err(SessionError::Store(_))
    ));
    Ok(())
}

#[tokio::test]
async fn sync_index_quarantines_corrupt_logs_and_skips_logs_it_cannot_repair()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let sessions_dir = data.0.join("sessions");

    let corrupt = sessions.create(None).await?;
    let corrupt_path = sessions.log_path(corrupt.id);
    let mut corrupt_bytes = fs::read(&corrupt_path)?;
    corrupt_bytes.extend_from_slice(b"not-json\n");
    fs::write(&corrupt_path, corrupt_bytes)?;

    let source = sessions.create(None).await?;
    let renamed_id = Uuid::new_v4();
    fs::copy(sessions.log_path(source.id), sessions.log_path(renamed_id))?;

    let stale = sessions.create(None).await?;
    fs::remove_file(sessions.log_path(stale.id))?;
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

    sessions.sync_index().await?;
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
    ] {
        assert_eq!(sessions.find(id).await?, None, "{case}: no index row");
        assert!(!sessions.log_path(id).exists(), "{case}: log moved aside");
        assert!(
            quarantined
                .iter()
                .any(|name| name.starts_with(&format!("{id}.jsonl.corrupt-"))),
            "{case}: quarantined as <id>.jsonl.corrupt-<ts>: {quarantined:?}"
        );
    }
    assert_eq!(sessions.find(stale.id).await?, None, "stale row removed");
    assert_eq!(
        sessions.find(read_only.id).await?.and_then(|s| s.leaf_id),
        Some(answered.id),
        "an intact read-only log is indexed without write access"
    );
    assert!(
        sessions.find(torn.id).await?.is_some(),
        "a log that cannot be truncated keeps its index row"
    );
    assert_eq!(
        fs::read(&torn_path)?,
        torn_bytes,
        "the unrepaired log is left as is"
    );
    Ok(())
}

#[tokio::test]
async fn incomplete_tail_over_8kb_is_truncated_and_incomplete_creates_are_deleted()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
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

    sessions.sync_index().await?;
    assert!(!partial_header.exists());
    assert!(!empty.exists());
    assert_eq!(
        fs::metadata(&torn_path)?.len(),
        header_len as u64,
        "sync_index truncates a torn tail"
    );
    assert!(sessions.find(torn_session.id).await?.is_some());
    Ok(())
}
