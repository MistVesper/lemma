//! Session flows against a migrated `session_index` table and `.jsonl` logs.

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, TimeDelta, Utc};
use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, Connector, ContentBlock, Endpoint, Message as CoreMessage,
    ModelError, ModelRequest, StopReason, TextContent,
};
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
        Err(ModelError::new("unused".to_owned()))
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
        error: None,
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
    m2.error = Some("upstream closed".to_owned());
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
    assert_eq!(parsed.messages[2].error.as_deref(), Some("upstream closed"));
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
            models: vec![ProviderModel::simple(
                "model-a",
                ApiFormat::OpenAiCompatible,
                true,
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

    for (operation, failed) in [
        ("list sessions", listed.err()),
        ("find", found.err()),
        ("create", created.err()),
        ("delete", deleted.err()),
        ("sync index", synced.err()),
        ("record log append", recorded.err()),
    ] {
        assert!(
            matches!(failed, Some(SessionError::Store(_))),
            "{operation} without session_index: {failed:?}"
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

    let unknown_target_label = format!(
        "{with_msg}{{\"type\":\"label\",\"target_id\":\"{}\",\"label\":\"dangling\",\"created_at\":\"2026-01-01T00:00:00Z\"}}\n{{\"type\":\"leaf\",\"leaf_id\":\"{}\",\"updated_at\":\"2026-01-01T00:00:01Z\"}}\n",
        Uuid::new_v4(),
        Uuid::new_v4()
    );
    fs::write(&log_path, unknown_target_label)?;
    let parsed = read_parsed_log(&log_path).await?;
    assert_eq!(parsed.messages[0].label, None);

    let bogus_format = with_msg.replace("\"anthropic\"", "\"bogus\"");
    let duplicate_header = format!("{header_line}{header_line}");
    let wrong_version = header_line.replace("\"version\":1", "\"version\":2");
    for (case, content) in [
        ("empty log", ""),
        ("invalid json", "not-json\n"),
        ("wrong header version", wrong_version.as_str()),
        ("duplicate header", duplicate_header.as_str()),
        ("unknown api format", bogus_format.as_str()),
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
async fn sync_index_skips_unchanged_recovers_leaf_entries_and_quarantines_corrupt_logs()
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
    sessions.rename(branched.id, "Branched").await?;
    let u0 = entry(branched.id, None, "q", at(1));
    let a1 = assistant_entry(branched.id, Some(u0.id), "branch 1", None, at(2));
    let a2 = assistant_entry(branched.id, Some(u0.id), "branch 2", None, at(3));
    for m in [u0.clone(), a1.clone(), a2.clone()] {
        sessions.append_message(m).await?;
    }
    sessions
        .set_message_label(branched.id, a1.id, "kept")
        .await?;
    sessions.set_leaf(branched.id, Some(a1.id)).await?;

    let rewound = sessions.create(None).await?;
    let ru = entry(rewound.id, None, "rq", at(4));
    let ra = assistant_entry(rewound.id, Some(ru.id), "ra", None, at(5));
    sessions.append_message(ru).await?;
    sessions.append_message(ra).await?;
    sessions.set_leaf(rewound.id, None).await?;

    sqlx::query("UPDATE session_index SET title = 'CachedInIndex' WHERE id = ?")
        .bind(branched.id)
        .execute(db.pool())
        .await?;
    sessions.sync_index().await?;
    assert_eq!(
        sessions.find(branched.id).await?.ok_or("missing")?.title,
        "CachedInIndex",
        "unchanged (file_size, mtime_ns) skips opening and re-parsing jsonl"
    );

    sqlx::query("DELETE FROM session_index")
        .execute(db.pool())
        .await?;

    let invalid_leaf = sessions.create(None).await?;
    let iu = entry(invalid_leaf.id, None, "iq", at(6));
    let ia = assistant_entry(invalid_leaf.id, Some(iu.id), "ia", None, at(7));
    sessions.append_message(iu.clone()).await?;
    sessions.append_message(ia.clone()).await?;
    let mut handle = open_append_log(&sessions.log_path(invalid_leaf.id)).await?;
    append_entry_to_file(
        &mut handle,
        &SessionEntry::Leaf {
            leaf_id: Some(iu.id),
            updated_at: at(8),
        },
    )
    .await?;
    drop(handle);

    let corrupt = sessions.create(None).await?;
    let corrupt_path = sessions.log_path(corrupt.id);
    let mut corrupt_bytes = fs::read(&corrupt_path)?;
    corrupt_bytes.extend_from_slice(b"not-json\n");
    fs::write(&corrupt_path, corrupt_bytes)?;

    let stale = sessions.create(None).await?;
    fs::remove_file(sessions.log_path(stale.id))?;
    fs::write(data.0.join("sessions").join("ignore.tmp"), "scratch")?;
    fs::write(data.0.join("sessions").join("not-a-uuid.jsonl"), "{}\n")?;
    fs::create_dir_all(
        data.0
            .join("sessions")
            .join(format!("{}.jsonl", Uuid::new_v4())),
    )?;

    sessions.sync_index().await?;

    assert_eq!(sessions.find(stale.id).await?, None);
    assert_eq!(
        sessions.find(corrupt.id).await?,
        None,
        "corrupt log quarantined instead of aborting sync_index"
    );
    assert!(!corrupt_path.exists());
    let has_quarantine = fs::read_dir(data.0.join("sessions"))?
        .filter_map(Result::ok)
        .any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with(&format!("{}.jsonl.corrupt-", corrupt.id))
        });
    assert!(has_quarantine, "corrupt log renamed to .corrupt-<ts>");

    let rebuilt_branched = sessions
        .find(branched.id)
        .await?
        .ok_or("branched missing")?;
    assert_eq!(rebuilt_branched.title, "Branched");
    assert_eq!(
        rebuilt_branched.leaf_id,
        Some(a1.id),
        "SessionEntry::Leaf reconstructed after wiping session_index"
    );
    let rebuilt_rewound = sessions.find(rewound.id).await?.ok_or("rewound missing")?;
    assert_eq!(
        rebuilt_rewound.leaf_id, None,
        "SessionEntry::Leaf(None) preserved after wiping session_index"
    );
    let rebuilt_invalid = sessions
        .find(invalid_leaf.id)
        .await?
        .ok_or("invalid_leaf missing")?;
    assert_eq!(rebuilt_invalid.leaf_id, Some(ia.id));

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
async fn incomplete_tail_over_8kb_is_truncated_and_incomplete_creates_are_deleted()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session = sessions.create(None).await?;
    let first = entry(session.id, None, "first", at(0));
    sessions.append_message(first.clone()).await?;
    let log_path = sessions.log_path(session.id);
    let valid_bytes = fs::read(&log_path)?;
    let valid_len = valid_bytes.len();

    let mut torn = valid_bytes;
    torn.extend_from_slice(&vec![b'x'; 12_000]);
    torn.extend_from_slice(b"\xe4\xbd");
    fs::write(&log_path, torn)?;

    let before = sessions.all_messages(session.id).await?;
    let second = entry(session.id, Some(first.id), "second", at(1));
    sessions.append_message(second.clone()).await?;
    let after = sessions.all_messages(session.id).await?;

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

    sessions.sync_index().await?;
    assert!(!partial_header.exists());
    assert!(!empty.exists());

    let orphan_tool = Message {
        id: Uuid::new_v4(),
        session_id: session.id,
        parent_id: None,
        body: CoreMessage::ToolResult {
            tool_call_id: "c-orphan".to_owned(),
            tool_name: "read_file".to_owned(),
            content: Vec::new(),
            is_error: false,
            details: None,
            started_at: None,
            finished_at: None,
        },
        status: MessageStatus::Done,
        error: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: at(2),
    };
    assert!(unclosed_turn_actions(&[orphan_tool], Some(Uuid::nil())).is_empty());
    let pending_assistant = Message {
        id: Uuid::new_v4(),
        session_id: session.id,
        parent_id: None,
        body: CoreMessage::Assistant {
            content: vec![lemma_core::ContentBlock::ToolCall(
                lemma_core::ToolCall::new("c-pending", "read_file", serde_json::Map::new()),
            )],
            stop_reason: lemma_core::StopReason::ToolUse,
            usage: None,
        },
        status: MessageStatus::Done,
        error: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: at(3),
    };
    assert!(matches!(
        is_valid_turn_boundary(pending_assistant.id, &[pending_assistant]),
        Err(SessionError::InvalidBranchPoint)
    ));
    let orphan_id = Uuid::new_v4();
    let orphan_only = Message {
        id: orphan_id,
        session_id: session.id,
        parent_id: None,
        body: CoreMessage::ToolResult {
            tool_call_id: "c-orphan-2".to_owned(),
            tool_name: "read_file".to_owned(),
            content: Vec::new(),
            is_error: false,
            details: None,
            started_at: None,
            finished_at: None,
        },
        status: MessageStatus::Done,
        error: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: at(4),
    };
    assert!(unclosed_turn_actions(&[orphan_only], Some(orphan_id)).is_empty());
    Ok(())
}
