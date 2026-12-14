//! Session flows against a migrated `session_index` table and `.jsonl` logs.

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, Connector, ContentBlock, Endpoint, Message as CoreMessage,
    ModelError, ModelRequest, StopReason, TextContent, ToolCall,
};
use lemma_store::db;
use lemma_store::provider::{CreateProviderInput, ProviderModel, ProviderService};
use lemma_store::session::{
    BranchTarget, Message, MessageStatus, SessionEntry, SessionError, SessionService, SessionTree,
    UnclosedTurnAction, append_entry_to_file, build_context_path, is_valid_turn_boundary,
    open_append_log, read_parsed_log, unclosed_turn_actions,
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
        sessions.append_message(message).await?;
    }
    Ok(ids)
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

fn tool_call_assistant_entry(
    session_id: Uuid,
    parent_id: Option<Uuid>,
    calls: &[(&str, &str)],
    status: MessageStatus,
    created_at: DateTime<Utc>,
) -> Message {
    let mut message = entry(session_id, parent_id, "", created_at);
    message.body = CoreMessage::Assistant {
        content: calls
            .iter()
            .map(|(id, name)| ContentBlock::ToolCall(ToolCall::new(*id, *name, Default::default())))
            .collect(),
        stop_reason: StopReason::ToolUse,
        usage: None,
    };
    message.status = status;
    message.api_format = Some(ApiFormat::Anthropic);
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
        sessions.all_messages(doomed.id).await?.is_empty(),
        "deleted session's messages"
    );
    assert_eq!(
        sessions.all_messages(kept.id).await?.len(),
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
async fn list_messages_returns_session_tree_in_append_order_with_active_leaf_and_labels()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session = sessions.create(None).await?;
    let other = sessions.create(None).await?;

    let empty = sessions.list_messages(session.id).await?;
    assert_eq!(
        empty,
        SessionTree {
            leaf_id: None,
            messages: Vec::new(),
        },
        "empty session tree"
    );

    let m0 = entry(session.id, None, "m0", at(0));
    let m1 = assistant_entry(session.id, Some(m0.id), "a1", None, at(10));
    let mut m2 = assistant_entry(session.id, Some(m0.id), "a2", None, at(20));
    m2.status = MessageStatus::Error;
    m2.error = Some("upstream closed".to_owned());
    let m3 = tool_result_entry(session.id, Some(m1.id), "c1", "bash", at(25));
    let foreign = entry(other.id, None, "foreign", at(5));
    for msg in [m0.clone(), m1.clone(), m2.clone(), m3.clone(), foreign] {
        sessions.append_message(msg).await?;
    }
    sessions
        .set_message_label(session.id, m0.id, "root")
        .await?;
    sessions.set_leaf(session.id, Some(m2.id)).await?;

    let tree = sessions.list_messages(session.id).await?;
    let ids: Vec<Uuid> = tree.messages.iter().map(|m| m.id).collect();
    assert_eq!(tree.leaf_id, Some(m2.id), "active leaf");
    assert_eq!(ids, [m0.id, m1.id, m2.id, m3.id], "append order");
    assert_eq!(
        tree.messages[0].label.as_deref(),
        Some("root"),
        "persisted label"
    );
    assert_eq!(tree.messages[0].role(), "user");
    assert_eq!(tree.messages[2].role(), "assistant");
    assert_eq!(tree.messages[3].role(), "tool");
    assert_eq!(tree.messages[2].status, MessageStatus::Error);
    assert_eq!(tree.messages[2].error.as_deref(), Some("upstream closed"));
    assert_eq!(tree.messages[2], tree.messages[2].clone());

    let missing = sessions.list_messages(Uuid::new_v4()).await;
    assert!(
        matches!(missing, Err(SessionError::NotFound)),
        "missing session: {missing:?}"
    );
    Ok(())
}

#[tokio::test]
async fn leaf_and_rename_advance_updated_at_and_recent_sessions_come_first()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let older = sessions.create(None).await?;
    let newer = sessions.create(None).await?;
    let leaf_id = Uuid::new_v4();

    sessions.update_leaf(older.id, leaf_id).await?;
    let with_leaf = sessions.find(older.id).await?.ok_or("session vanished")?;
    let renamed = sessions.rename(older.id, "  Renamed  ").await?;
    let listed = sessions.list_sessions().await?;
    let missing_rename = sessions.rename(Uuid::new_v4(), "Missing").await;

    assert_eq!(with_leaf.leaf_id, Some(leaf_id), "leaf");
    assert_eq!(renamed.title, "Renamed", "trimmed title");
    let order: Vec<Uuid> = listed.iter().map(|c| c.id).collect();
    assert_eq!(order, [older.id, newer.id], "most recently updated first");
    let blank = sessions.rename(older.id, "   ").await;
    assert!(matches!(blank, Err(SessionError::TitleRequired)));
    assert!(matches!(missing_rename, Err(SessionError::NotFound)));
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
    sessions.append_message(answer).await?;

    providers.delete(provider.id).await?;

    let tree = sessions.list_messages(session.id).await?;
    let [kept] = tree.messages.as_slice() else {
        return Err(format!("expected one message: {tree:?}").into());
    };
    assert_eq!(kept.id, answer_id);
    assert_eq!(kept.provider_id, Some(provider.id));
    assert_eq!(kept.model.as_deref(), Some("model-a"));
    assert_eq!(kept.api_format, Some(ApiFormat::OpenAiCompatible));
    Ok(())
}

#[tokio::test]
async fn the_context_path_runs_from_the_root_to_the_leaf() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session_id = sessions.create(None).await?.id;
    let ids = append_chain(&sessions, session_id, 3).await?;
    let stored = sessions.all_messages(session_id).await?;
    let Some(&leaf) = ids.last() else {
        return Err("no messages appended".into());
    };

    let path = build_context_path(&stored, leaf)?;
    let without_root = build_context_path(&stored[1..], leaf);

    let texts: Vec<String> = path.iter().map(CoreMessage::visible_text).collect();
    assert_eq!(texts, ["m0", "m1", "m2"]);
    assert!(
        matches!(&without_root, Err(SessionError::Missing(m)) if m == &format!("node {} missing in tree", ids[0]))
    );
    Ok(())
}

#[tokio::test]
async fn session_methods_report_database_and_log_failures() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db.clone(), &data.0);
    let id = sessions.create(None).await?.id;
    let msg = entry(id, None, "hello", at(0));
    sessions.append_message(msg.clone()).await?;

    let missing_session_append = sessions
        .append_message(entry(Uuid::new_v4(), None, "orphan", at(1)))
        .await;
    assert!(matches!(
        missing_session_append,
        Err(SessionError::Store(_))
    ));

    sqlx::query("DROP TABLE session_index")
        .execute(db.pool())
        .await?;
    let listed = sessions.list_sessions().await;
    let found = sessions.find(id).await;
    let renamed = sessions.rename(id, "Plans").await;
    let created = sessions.create(None).await;
    let deleted = sessions.delete(id).await;
    let leaf_updated = sessions.update_leaf(id, msg.id).await;
    let leaf_set = sessions.set_leaf(id, None).await;
    let label_set = sessions.set_message_label(id, msg.id, "branch").await;
    let listed_tree = sessions.list_messages(id).await;
    let resolved = sessions
        .resolve_branch_parent(id, BranchTarget::ActiveLeaf)
        .await;
    let synced = sessions.sync_index().await;
    let recorded = sessions.record_log_append(id, None, at(2), 10, 20).await;

    for (operation, failed) in [
        ("list sessions", listed.err()),
        ("find", found.err()),
        ("rename", renamed.err()),
        ("create", created.err()),
        ("delete", deleted.err()),
        ("update leaf", leaf_updated.err()),
        ("set leaf", leaf_set.err()),
        ("set label", label_set.err()),
        ("list messages", listed_tree.err()),
        ("resolve branch parent", resolved.err()),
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
async fn resolve_branch_parent_covers_active_leaf_root_and_message_targets()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let empty = sessions.create(None).await?;
    let session = sessions.create(None).await?;

    let (empty_session, empty_parent, empty_fmt) = sessions
        .resolve_branch_parent(empty.id, BranchTarget::ActiveLeaf)
        .await?;
    assert_eq!(empty_session.id, empty.id);
    assert_eq!(empty_parent, None);
    assert_eq!(empty_fmt, None);

    let root_user = entry(session.id, None, "question", at(0));
    let assistant_base = assistant_entry(
        session.id,
        Some(root_user.id),
        "base",
        Some(ApiFormat::OpenAiCompatible),
        at(1),
    );
    let branch_a_user = entry(session.id, Some(assistant_base.id), "branch a", at(2));
    let branch_a_assistant = assistant_entry(
        session.id,
        Some(branch_a_user.id),
        "a answer",
        Some(ApiFormat::Anthropic),
        at(3),
    );
    let branch_b_user = entry(session.id, Some(assistant_base.id), "branch b", at(4));
    let branch_b_assistant = tool_call_assistant_entry(
        session.id,
        Some(branch_b_user.id),
        &[("call-1", "read_file")],
        MessageStatus::Done,
        at(5),
    );
    branch_b_assistant_with_gemini(
        &sessions,
        &root_user,
        &assistant_base,
        &branch_a_user,
        &branch_a_assistant,
        &branch_b_user,
        branch_b_assistant.clone(),
    )
    .await?;
    let branch_b_tool = tool_result_entry(
        session.id,
        Some(branch_b_assistant.id),
        "call-1",
        "read_file",
        at(6),
    );
    let legacy_user = entry(session.id, Some(branch_a_assistant.id), "follow-up", at(7));
    let legacy_assistant = assistant_entry(session.id, Some(legacy_user.id), "legacy", None, at(8));
    for msg in [
        branch_b_tool.clone(),
        legacy_user.clone(),
        legacy_assistant.clone(),
    ] {
        sessions.append_message(msg).await?;
    }

    sessions.update_leaf(session.id, branch_a_user.id).await?;
    assert!(
        matches!(
            sessions
                .resolve_branch_parent(session.id, BranchTarget::ActiveLeaf)
                .await,
            Err(SessionError::InvalidBranchPoint)
        ),
        "active leaf pointing at a user message is rejected as an open turn"
    );

    let (_, root_parent, root_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::Root)
        .await?;
    assert_eq!(root_parent, None);
    assert_eq!(root_fmt, None);

    let (_, msg_a_parent, msg_a_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::Message(branch_a_assistant.id))
        .await?;
    assert_eq!(msg_a_parent, Some(branch_a_assistant.id));
    assert_eq!(msg_a_fmt, Some(ApiFormat::Anthropic));

    let (_, msg_b_parent, msg_b_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::Message(branch_b_tool.id))
        .await?;
    assert_eq!(msg_b_parent, Some(branch_b_tool.id));
    assert_eq!(msg_b_fmt, Some(ApiFormat::Gemini));

    let (_, base_parent, base_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::Message(assistant_base.id))
        .await?;
    assert_eq!(base_parent, Some(assistant_base.id));
    assert_eq!(base_fmt, Some(ApiFormat::OpenAiCompatible));

    sessions
        .update_leaf(session.id, legacy_assistant.id)
        .await?;
    let (_, _, legacy_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::ActiveLeaf)
        .await?;
    assert_eq!(legacy_fmt, None);

    assert!(matches!(
        sessions
            .resolve_branch_parent(session.id, BranchTarget::Message(root_user.id))
            .await,
        Err(SessionError::InvalidBranchPoint)
    ));
    assert!(matches!(
        sessions
            .resolve_branch_parent(session.id, BranchTarget::Message(Uuid::new_v4()))
            .await,
        Err(SessionError::MessageNotFound)
    ));

    let broken_user = entry(session.id, Some(Uuid::new_v4()), "orphan", at(10));
    let broken_tool = tool_result_entry(
        session.id,
        Some(broken_user.id),
        "call-2",
        "read_file",
        at(11),
    );
    sessions.append_message(broken_user).await?;
    sessions.append_message(broken_tool.clone()).await?;
    assert!(matches!(
        sessions
            .resolve_branch_parent(session.id, BranchTarget::Message(broken_tool.id))
            .await,
        Err(SessionError::Missing(_))
    ));

    sessions.update_leaf(empty.id, Uuid::new_v4()).await?;
    assert!(matches!(
        sessions
            .resolve_branch_parent(empty.id, BranchTarget::ActiveLeaf)
            .await,
        Err(SessionError::Missing(_))
    ));
    assert!(matches!(
        sessions
            .resolve_branch_parent(Uuid::new_v4(), BranchTarget::Root)
            .await,
        Err(SessionError::NotFound)
    ));
    Ok(())
}

async fn branch_b_assistant_with_gemini(
    sessions: &SessionService,
    root_user: &Message,
    assistant_base: &Message,
    branch_a_user: &Message,
    branch_a_assistant: &Message,
    branch_b_user: &Message,
    mut branch_b_assistant: Message,
) -> Result<(), SessionError> {
    branch_b_assistant.api_format = Some(ApiFormat::Gemini);
    for msg in [
        root_user.clone(),
        assistant_base.clone(),
        branch_a_user.clone(),
        branch_a_assistant.clone(),
        branch_b_user.clone(),
        branch_b_assistant,
    ] {
        sessions.append_message(msg).await?;
    }
    Ok(())
}

#[tokio::test]
async fn set_leaf_and_unclosed_turn_actions_validate_boundaries() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session = sessions.create(None).await?;
    let other = sessions.create(None).await?;

    let user = entry(session.id, None, "run tools", at(0));
    let assistant_tool_call = tool_call_assistant_entry(
        session.id,
        Some(user.id),
        &[("call-1", "read_file"), ("call-2", "write_file")],
        MessageStatus::Done,
        at(1),
    );
    let tool_res_1 = tool_result_entry(
        session.id,
        Some(assistant_tool_call.id),
        "call-1",
        "read_file",
        at(2),
    );
    let tool_res_2 = tool_result_entry(
        session.id,
        Some(tool_res_1.id),
        "call-2",
        "write_file",
        at(3),
    );
    let aborted_tool_assistant = tool_call_assistant_entry(
        session.id,
        Some(tool_res_2.id),
        &[("call-aborted", "bash")],
        MessageStatus::Aborted,
        at(4),
    );
    let open_user = entry(session.id, Some(aborted_tool_assistant.id), "next", at(5));
    let other_assistant = assistant_entry(other.id, None, "other", None, at(6));

    for msg in [
        user.clone(),
        assistant_tool_call.clone(),
        tool_res_1.clone(),
        tool_res_2.clone(),
        aborted_tool_assistant.clone(),
        open_user.clone(),
        other_assistant.clone(),
    ] {
        sessions.append_message(msg).await?;
    }

    let entries = sessions.all_messages(session.id).await?;
    assert!(is_valid_turn_boundary(aborted_tool_assistant.id, &entries).is_ok());
    assert!(unclosed_turn_actions(&entries, None).is_empty());
    assert!(unclosed_turn_actions(&entries, Some(Uuid::new_v4())).is_empty());
    assert!(unclosed_turn_actions(&entries, Some(user.id)).is_empty());
    assert_eq!(
        unclosed_turn_actions(&entries, Some(open_user.id)),
        vec![UnclosedTurnAction::AbortedAssistant {
            parent_id: open_user.id
        }]
    );
    assert_eq!(
        unclosed_turn_actions(&entries, Some(tool_res_1.id)),
        vec![UnclosedTurnAction::CancelledToolResult {
            tool_call_id: "call-2".to_owned(),
            tool_name: "write_file".to_owned(),
        }]
    );
    assert!(unclosed_turn_actions(&entries, Some(aborted_tool_assistant.id)).is_empty());

    let updated = sessions
        .set_leaf(session.id, Some(aborted_tool_assistant.id))
        .await?;
    assert_eq!(updated.leaf_id, Some(aborted_tool_assistant.id));

    let updated = sessions.set_leaf(session.id, Some(tool_res_2.id)).await?;
    assert_eq!(updated.leaf_id, Some(tool_res_2.id));

    let rewound = sessions.set_leaf(session.id, None).await?;
    assert_eq!(rewound.leaf_id, None);

    assert!(matches!(
        sessions.set_leaf(Uuid::new_v4(), None).await,
        Err(SessionError::NotFound)
    ));
    for invalid_id in [Uuid::new_v4(), other_assistant.id] {
        assert!(matches!(
            sessions.set_leaf(session.id, Some(invalid_id)).await,
            Err(SessionError::MessageNotFound)
        ));
    }
    for bad_boundary in [user.id, assistant_tool_call.id, tool_res_1.id, open_user.id] {
        assert!(matches!(
            sessions.set_leaf(session.id, Some(bad_boundary)).await,
            Err(SessionError::InvalidBranchPoint)
        ));
    }
    Ok(())
}

#[tokio::test]
async fn set_message_label_sets_trims_clears_and_rejects_foreign_messages()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session = sessions.create(None).await?;
    let other = sessions.create(None).await?;
    let msg = entry(session.id, None, "hello", at(0));
    let other_msg = entry(other.id, None, "other", at(1));
    sessions.append_message(msg.clone()).await?;
    sessions.append_message(other_msg.clone()).await?;

    let labeled = sessions
        .set_message_label(session.id, msg.id, "  main branch  ")
        .await?;
    assert_eq!(labeled.label.as_deref(), Some("main branch"));

    let cleared_ws = sessions
        .set_message_label(session.id, msg.id, "   \t ")
        .await?;
    assert_eq!(cleared_ws.label, None);

    sessions
        .set_message_label(session.id, msg.id, "retry")
        .await?;
    let cleared_empty = sessions.set_message_label(session.id, msg.id, "").await?;
    assert_eq!(cleared_empty.label, None);

    let stored = sessions.list_messages(session.id).await?;
    assert_eq!(stored.messages[0].label, None);

    for (sid, mid) in [
        (session.id, Uuid::new_v4()),
        (session.id, other_msg.id),
        (other.id, msg.id),
        (Uuid::new_v4(), msg.id),
    ] {
        assert!(matches!(
            sessions.set_message_label(sid, mid, "nope").await,
            Err(SessionError::MessageNotFound)
        ));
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
    sessions.append_message(msg).await?;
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
        let err = sessions.list_messages(session.id).await.err();
        assert!(
            matches!(err, Some(SessionError::Store(_))),
            "{case}: expected Store error, got {err:?}"
        );
    }

    fs::write(&log_path, "")?;
    assert!(matches!(
        open_append_log(&log_path).await,
        Err(SessionError::Store(_))
    ));

    fs::remove_file(&log_path)?;
    fs::create_dir_all(&log_path)?;
    let dir_err = sessions.all_messages(session.id).await.err();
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
