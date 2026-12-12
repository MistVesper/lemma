//! Session flows against a migrated `session_index` table, `.jsonl` logs, and `BlobStore`.

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use lemma_adapter::{HttpConnector, ReqwestTransport};
use lemma_core::{ContentBlock, Message as CoreMessage, StopReason, TextContent};
use lemma_model::ApiFormat;
use lemma_provider::{CreateProviderInput, ProviderModel, ProviderService};
use lemma_session::{
    BranchTarget, Message, MessageBody, MessageStatus, SessionError, SessionService, SessionTree,
    build_context_path, is_valid_turn_boundary,
};
use uuid::Uuid;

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
        body: MessageBody(CoreMessage::User {
            content: vec![ContentBlock::Text(TextContent {
                text: text.to_owned(),
            })],
        }),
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
    message.body = MessageBody(CoreMessage::Assistant {
        content: vec![ContentBlock::Text(TextContent {
            text: text.to_owned(),
        })],
        stop_reason: StopReason::Stop,
        usage: None,
    });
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
    message.body = MessageBody(CoreMessage::ToolResult {
        tool_call_id: tool_call_id.to_owned(),
        tool_name: tool_name.to_owned(),
        content: Vec::new(),
        is_error: false,
        details: None,
        started_at: None,
        finished_at: None,
    });
    message
}

#[tokio::test]
async fn a_session_stores_the_canonical_path_of_its_directory() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let dir = TempDir::new()?;
    let canonical = dunce::canonicalize(&dir.0)?;
    let spelled = dir.0.join(".");
    let db = lemma_db::in_memory().await?;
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
    let db = lemma_db::in_memory().await?;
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
async fn deleting_a_session_deletes_its_log_and_handles_missing_or_directory_logs()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let doomed = sessions.create(None).await?;
    let unlinked = sessions.create(None).await?;
    let blocked = sessions.create(None).await?;
    let kept = sessions.create(None).await?;
    append_chain(&sessions, doomed.id, 3).await?;
    append_chain(&sessions, kept.id, 2).await?;

    sessions.delete(doomed.id).await?;
    let again = sessions.delete(doomed.id).await;

    fs::remove_file(
        data.0
            .join("sessions")
            .join(format!("{}.jsonl", unlinked.id)),
    )?;
    sessions.delete(unlinked.id).await?;

    let blocked_path = data
        .0
        .join("sessions")
        .join(format!("{}.jsonl", blocked.id));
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
        1,
        "remaining sessions"
    );
    assert!(
        matches!(again, Err(SessionError::NotFound)),
        "second delete: {again:?}"
    );
    assert!(
        matches!(blocked_delete, Err(SessionError::Store(_))),
        "directory at log path fails delete: {blocked_delete:?}"
    );
    Ok(())
}

#[tokio::test]
async fn list_messages_returns_session_tree_in_append_order_with_active_leaf_and_labels()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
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
    let foreign = entry(other.id, None, "foreign", at(5));
    for msg in [m0.clone(), m1.clone(), m2.clone(), foreign] {
        sessions.append_message(msg).await?;
    }
    sessions
        .set_message_label(session.id, m0.id, "root")
        .await?;
    sessions.set_leaf(session.id, Some(m2.id)).await?;

    let tree = sessions.list_messages(session.id).await?;
    let ids: Vec<Uuid> = tree.messages.iter().map(|m| m.id).collect();
    assert_eq!(tree.leaf_id, Some(m2.id), "active leaf");
    assert_eq!(ids, [m0.id, m1.id, m2.id], "append order");
    assert_eq!(
        tree.messages[0].label.as_deref(),
        Some("root"),
        "persisted label"
    );
    assert_eq!(
        tree.messages[2].status,
        MessageStatus::Error,
        "error status"
    );
    assert_eq!(
        tree.messages[2].error.as_deref(),
        Some("upstream closed"),
        "error message"
    );
    assert_eq!(tree.messages[2].role(), "assistant", "assistant role");
    assert_eq!(
        tree.messages[2],
        tree.messages[2].clone(),
        "message clone and eq"
    );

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
    let db = lemma_db::in_memory().await?;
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
    assert!(
        matches!(blank, Err(SessionError::TitleRequired)),
        "blank title: {blank:?}"
    );
    assert!(
        matches!(missing_rename, Err(SessionError::NotFound)),
        "missing rename: {missing_rename:?}"
    );
    Ok(())
}

#[tokio::test]
async fn deleting_a_provider_keeps_the_messages_and_sessions_that_used_it()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
    let providers = ProviderService::new(
        db.clone(),
        "test-secret-key",
        HttpConnector::new(ReqwestTransport::new()),
    );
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
    assert_eq!(kept.id, answer_id, "message survives");
    assert_eq!(kept.provider_id, Some(provider.id), "message provider id");
    assert_eq!(kept.model.as_deref(), Some("model-a"), "message model");
    assert_eq!(
        kept.api_format,
        Some(ApiFormat::OpenAiCompatible),
        "message api format"
    );
    Ok(())
}

#[tokio::test]
async fn the_context_path_runs_from_the_root_to_the_leaf() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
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
    assert_eq!(texts, ["m0", "m1", "m2"], "root-first path");
    assert!(
        matches!(&without_root, Err(SessionError::Missing(m)) if m == &format!("node {} missing in tree", ids[0])),
        "path through an absent node: {without_root:?}"
    );
    Ok(())
}

#[tokio::test]
async fn session_methods_report_database_and_log_failures() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db.clone(), &data.0);
    let id = sessions.create(None).await?.id;
    let msg = entry(id, None, "hello", at(0));
    sessions.append_message(msg.clone()).await?;

    let missing_session_append = sessions
        .append_message(entry(Uuid::new_v4(), None, "orphan", at(1)))
        .await;
    assert!(
        matches!(missing_session_append, Err(SessionError::Store(_))),
        "append to missing log fails: {missing_session_append:?}"
    );

    sqlx::query("DROP TABLE session_index").execute(&db).await?;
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
    let rebuilt = sessions.rebuild_index().await;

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
        ("rebuild index", rebuilt.err()),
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
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let empty = sessions.create(None).await?;
    let session = sessions.create(None).await?;

    let (empty_session, empty_parent, empty_fmt) = sessions
        .resolve_branch_parent(empty.id, BranchTarget::ActiveLeaf)
        .await?;
    assert_eq!(empty_session.id, empty.id, "empty session returned");
    assert_eq!(empty_parent, None, "empty active leaf parent");
    assert_eq!(empty_fmt, None, "empty active leaf format");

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
    let branch_b_assistant = assistant_entry(
        session.id,
        Some(branch_b_user.id),
        "b answer",
        Some(ApiFormat::Gemini),
        at(5),
    );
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
        root_user.clone(),
        assistant_base.clone(),
        branch_a_user.clone(),
        branch_a_assistant.clone(),
        branch_b_user.clone(),
        branch_b_assistant.clone(),
        branch_b_tool.clone(),
        legacy_user.clone(),
        legacy_assistant.clone(),
    ] {
        sessions.append_message(msg).await?;
    }

    sessions.update_leaf(session.id, branch_a_user.id).await?;
    let (_, active_parent, active_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::ActiveLeaf)
        .await?;
    assert_eq!(active_parent, Some(branch_a_user.id), "active leaf parent");
    assert_eq!(
        active_fmt,
        Some(ApiFormat::OpenAiCompatible),
        "active leaf inherits ancestor assistant format"
    );

    let (_, root_parent, root_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::Root)
        .await?;
    assert_eq!(root_parent, None, "root branch has no parent");
    assert_eq!(root_fmt, None, "root branch has no inherited format");

    let (_, msg_a_parent, msg_a_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::Message(branch_a_assistant.id))
        .await?;
    assert_eq!(msg_a_parent, Some(branch_a_assistant.id), "branch a parent");
    assert_eq!(msg_a_fmt, Some(ApiFormat::Anthropic), "branch a format");

    let (_, msg_b_parent, msg_b_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::Message(branch_b_tool.id))
        .await?;
    assert_eq!(msg_b_parent, Some(branch_b_tool.id), "branch b tool parent");
    assert_eq!(msg_b_fmt, Some(ApiFormat::Gemini), "branch b format");

    let (_, base_parent, base_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::Message(assistant_base.id))
        .await?;
    assert_eq!(
        base_parent,
        Some(assistant_base.id),
        "base assistant parent"
    );
    assert_eq!(
        base_fmt,
        Some(ApiFormat::OpenAiCompatible),
        "base assistant format"
    );

    sessions
        .update_leaf(session.id, legacy_assistant.id)
        .await?;
    let (_, _, legacy_fmt) = sessions
        .resolve_branch_parent(session.id, BranchTarget::ActiveLeaf)
        .await?;
    assert_eq!(legacy_fmt, None, "legacy assistant has no format");

    assert!(
        matches!(
            sessions
                .resolve_branch_parent(session.id, BranchTarget::Message(root_user.id))
                .await,
            Err(SessionError::InvalidBranchPoint)
        ),
        "user message branch target rejected"
    );
    assert!(
        matches!(
            sessions
                .resolve_branch_parent(session.id, BranchTarget::Message(Uuid::new_v4()))
                .await,
            Err(SessionError::MessageNotFound)
        ),
        "missing message branch target rejected"
    );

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
    assert!(
        matches!(
            sessions
                .resolve_branch_parent(session.id, BranchTarget::Message(broken_tool.id))
                .await,
            Err(SessionError::Missing(_))
        ),
        "broken ancestor chain rejected"
    );

    sessions.update_leaf(empty.id, Uuid::new_v4()).await?;
    assert!(
        matches!(
            sessions
                .resolve_branch_parent(empty.id, BranchTarget::ActiveLeaf)
                .await,
            Err(SessionError::Missing(_))
        ),
        "missing active leaf node"
    );
    assert!(
        matches!(
            sessions
                .resolve_branch_parent(Uuid::new_v4(), BranchTarget::Root)
                .await,
            Err(SessionError::NotFound)
        ),
        "missing session"
    );
    Ok(())
}

#[tokio::test]
async fn set_leaf_validates_turn_boundaries_and_rewinds() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session = sessions.create(None).await?;
    let other = sessions.create(None).await?;

    let user = entry(session.id, None, "run tools", at(0));
    let assistant_tool_call = assistant_entry(
        session.id,
        Some(user.id),
        "calling",
        Some(ApiFormat::Anthropic),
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
    let mut assistant_final = assistant_entry(
        session.id,
        Some(tool_res_2.id),
        "done",
        Some(ApiFormat::Anthropic),
        at(4),
    );
    assistant_final.status = MessageStatus::Aborted;
    let other_assistant = assistant_entry(other.id, None, "other", None, at(6));

    for msg in [
        user.clone(),
        assistant_tool_call.clone(),
        tool_res_1.clone(),
        tool_res_2.clone(),
        assistant_final.clone(),
        other_assistant.clone(),
    ] {
        sessions.append_message(msg).await?;
    }

    let entries = sessions.all_messages(session.id).await?;
    assert!(
        is_valid_turn_boundary(assistant_final.id, &entries).is_ok(),
        "aborted assistant without tool children is valid"
    );

    let updated = sessions
        .set_leaf(session.id, Some(assistant_final.id))
        .await?;
    assert_eq!(
        updated.leaf_id,
        Some(assistant_final.id),
        "set leaf to assistant"
    );

    let updated = sessions.set_leaf(session.id, Some(tool_res_2.id)).await?;
    assert_eq!(
        updated.leaf_id,
        Some(tool_res_2.id),
        "set leaf to terminal tool result"
    );

    let rewound = sessions.set_leaf(session.id, None).await?;
    assert_eq!(rewound.leaf_id, None, "rewind leaf to root");

    assert!(
        matches!(
            sessions.set_leaf(Uuid::new_v4(), None).await,
            Err(SessionError::NotFound)
        ),
        "missing session"
    );
    for invalid_id in [Uuid::new_v4(), other_assistant.id] {
        assert!(
            matches!(
                sessions.set_leaf(session.id, Some(invalid_id)).await,
                Err(SessionError::MessageNotFound)
            ),
            "unknown or foreign message {invalid_id}"
        );
    }
    for bad_boundary in [user.id, assistant_tool_call.id, tool_res_1.id] {
        assert!(
            matches!(
                sessions.set_leaf(session.id, Some(bad_boundary)).await,
                Err(SessionError::InvalidBranchPoint)
            ),
            "invalid boundary {bad_boundary}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn set_message_label_sets_trims_clears_and_rejects_foreign_messages()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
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
    assert_eq!(
        labeled.label.as_deref(),
        Some("main branch"),
        "trimmed label stored"
    );

    let cleared_ws = sessions
        .set_message_label(session.id, msg.id, "   \t ")
        .await?;
    assert_eq!(cleared_ws.label, None, "whitespace clears label");

    sessions
        .set_message_label(session.id, msg.id, "retry")
        .await?;
    let cleared_empty = sessions.set_message_label(session.id, msg.id, "").await?;
    assert_eq!(cleared_empty.label, None, "empty string clears label");

    let stored = sessions.list_messages(session.id).await?;
    assert_eq!(stored.messages[0].label, None, "persisted cleared label");

    for (sid, mid) in [
        (session.id, Uuid::new_v4()),
        (session.id, other_msg.id),
        (other.id, msg.id),
        (Uuid::new_v4(), msg.id),
    ] {
        assert!(
            matches!(
                sessions.set_message_label(sid, mid, "nope").await,
                Err(SessionError::MessageNotFound)
            ),
            "reject ({sid}, {mid})"
        );
    }
    Ok(())
}

#[tokio::test]
async fn malformed_or_corrupt_jsonl_logs_fail_as_store_errors() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session = sessions.create(None).await?;
    let log_path = data
        .0
        .join("sessions")
        .join(format!("{}.jsonl", session.id));
    let header_line = fs::read_to_string(&log_path)?;

    let msg = assistant_entry(session.id, None, "hello", Some(ApiFormat::Anthropic), at(0));
    sessions.append_message(msg).await?;
    let with_msg = fs::read_to_string(&log_path)?;

    let unknown_target_label = format!(
        "{with_msg}{{\"type\":\"label\",\"target_id\":\"{}\",\"label\":\"dangling\",\"created_at\":\"2026-01-01T00:00:00Z\"}}\n",
        Uuid::new_v4()
    );
    fs::write(&log_path, unknown_target_label)?;
    assert_eq!(
        sessions.all_messages(session.id).await?[0].label,
        None,
        "label for unknown message id is ignored"
    );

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

    fs::remove_file(&log_path)?;
    fs::create_dir_all(&log_path)?;
    let dir_err = sessions.all_messages(session.id).await.err();
    assert!(
        matches!(dir_err, Some(SessionError::Store(_))),
        "directory at log path fails read: {dir_err:?}"
    );
    Ok(())
}

#[tokio::test]
async fn rebuild_index_recovers_sessions_preserves_valid_leaves_and_prunes_stale_rows()
-> Result<(), Box<dyn Error>> {
    let empty_data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
    let fresh = SessionService::new(db.clone(), &empty_data.0);
    sqlx::query(
        "INSERT INTO session_index (id, title, leaf_id, directory, created_at, updated_at)
         VALUES (?, 'stale', NULL, NULL, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
    )
    .bind(Uuid::new_v4())
    .execute(&db)
    .await?;
    fresh.rebuild_index().await?;
    assert!(
        fresh.list_sessions().await?.is_empty(),
        "missing sessions dir clears stale rows"
    );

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

    let fallback = sessions.create(None).await?;
    let fu = entry(fallback.id, None, "q2", at(4));
    let fa = assistant_entry(fallback.id, Some(fu.id), "a2", None, at(5));
    sessions.append_message(fu.clone()).await?;
    sessions.append_message(fa.clone()).await?;
    sessions.update_leaf(fallback.id, fu.id).await?;

    let empty_session = sessions.create(None).await?;
    let stale = sessions.create(None).await?;
    fs::remove_file(data.0.join("sessions").join(format!("{}.jsonl", stale.id)))?;
    fs::write(data.0.join("sessions").join("ignore.tmp"), "scratch")?;
    sqlx::query("DELETE FROM session_index WHERE id = ?")
        .bind(empty_session.id)
        .execute(&db)
        .await?;

    sessions.rebuild_index().await?;

    assert_eq!(
        sessions.find(stale.id).await?,
        None,
        "stale row without jsonl removed"
    );
    let rebuilt_branched = sessions
        .find(branched.id)
        .await?
        .ok_or("branched missing")?;
    assert_eq!(rebuilt_branched.title, "Branched", "title restored");
    assert_eq!(
        rebuilt_branched.leaf_id,
        Some(a1.id),
        "valid non-last branch leaf preserved"
    );
    let rebuilt_fallback = sessions
        .find(fallback.id)
        .await?
        .ok_or("fallback missing")?;
    assert_eq!(
        rebuilt_fallback.leaf_id,
        Some(fa.id),
        "invalid user leaf falls back to last message"
    );
    let rebuilt_empty = sessions
        .find(empty_session.id)
        .await?
        .ok_or("empty session missing")?;
    assert_eq!(rebuilt_empty.leaf_id, None, "empty session leaf is None");

    let file_data = TempDir::new()?;
    fs::write(file_data.0.join("sessions"), "not a directory")?;
    let broken = SessionService::new(db, &file_data.0);
    assert!(
        matches!(broken.rebuild_index().await, Err(SessionError::Store(_))),
        "file at sessions_dir fails rebuild_index"
    );
    Ok(())
}

#[tokio::test]
async fn an_append_that_did_not_complete_is_ignored_and_replaced_by_the_next_append()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session = sessions.create(None).await?;
    let first = entry(session.id, None, "first", at(0));
    sessions.append_message(first.clone()).await?;
    let log_path = data
        .0
        .join("sessions")
        .join(format!("{}.jsonl", session.id));
    let mut torn = fs::read(&log_path)?;
    torn.extend_from_slice(b"{\"type\":\"message\",\"body\":\"\xe4\xbd");
    fs::write(&log_path, torn)?;

    let before = sessions.all_messages(session.id).await?;
    let second = entry(session.id, Some(first.id), "second", at(1));
    sessions.append_message(second.clone()).await?;
    let after = sessions.all_messages(session.id).await?;

    assert_eq!(
        before.iter().map(|m| m.id).collect::<Vec<_>>(),
        vec![first.id],
        "reads ignore the incomplete line"
    );
    assert_eq!(
        after.iter().map(|m| m.id).collect::<Vec<_>>(),
        vec![first.id, second.id],
        "the next append replaces the incomplete line"
    );
    Ok(())
}

#[tokio::test]
async fn rebuild_index_ignores_incomplete_appends_and_deletes_incomplete_creates()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let kept = sessions.create(None).await?;
    sessions.rename(kept.id, "Kept").await?;
    let sessions_dir = data.0.join("sessions");
    let kept_log = sessions_dir.join(format!("{}.jsonl", kept.id));
    let mut torn = fs::read(&kept_log)?;
    torn.extend_from_slice(b"{\"type\":\"session_info\",\"title\":\"Lo");
    fs::write(&kept_log, torn)?;
    let partial_header = sessions_dir.join(format!("{}.jsonl", Uuid::new_v4()));
    fs::write(&partial_header, b"{\"type\":\"header\",\"vers")?;
    let empty = sessions_dir.join(format!("{}.jsonl", Uuid::new_v4()));
    fs::write(&empty, b"")?;

    sessions.rebuild_index().await?;

    let listed = sessions.list_sessions().await?;
    assert_eq!(
        listed
            .iter()
            .map(|s| (s.id, s.title.as_str()))
            .collect::<Vec<_>>(),
        vec![(kept.id, "Kept")],
        "only the session whose create completed is listed"
    );
    assert!(!partial_header.exists(), "a partial header is deleted");
    assert!(!empty.exists(), "an empty log is deleted");
    Ok(())
}

#[tokio::test]
async fn rebuild_index_names_a_session_log_with_a_corrupt_line() -> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db, &data.0);
    let session = sessions.create(None).await?;
    let log_path = data
        .0
        .join("sessions")
        .join(format!("{}.jsonl", session.id));
    let mut corrupt = fs::read(&log_path)?;
    corrupt.extend_from_slice(b"not-json\n");
    fs::write(&log_path, corrupt)?;

    let error = sessions.rebuild_index().await.err();

    assert!(
        matches!(&error, Some(SessionError::Store(message)) if message.contains(&log_path.display().to_string())),
        "{error:?}"
    );
    Ok(())
}

#[tokio::test]
async fn blob_store_deduplicates_validates_hashes_and_reports_io_errors()
-> Result<(), Box<dyn Error>> {
    let data = TempDir::new()?;
    let db = lemma_db::in_memory().await?;
    let sessions = SessionService::new(db.clone(), &data.0);
    let blobs = sessions.blobs();

    let hash1 = blobs.put(b"binary payload").await?;
    let hash2 = blobs.put(b"binary payload").await?;
    assert_eq!(hash1, hash2, "duplicate content yields same sha256");
    assert_eq!(hash1.len(), 64, "64 hex chars");
    assert_eq!(
        blobs.get(&hash1).await?,
        Some(b"binary payload".to_vec()),
        "stored blob round-trips"
    );

    let absent = "0".repeat(64);
    assert_eq!(blobs.get(&absent).await?, None, "missing blob returns None");

    let upper = "A".repeat(64);
    for invalid in ["short", "../secrets.json", upper.as_str()] {
        let err = blobs.get(invalid).await;
        assert!(
            matches!(err, Err(SessionError::InvalidBlobHash(_))),
            "invalid hash {invalid}: {err:?}"
        );
    }

    let dir_hash = "f".repeat(64);
    fs::create_dir_all(data.0.join("blobs").join(&dir_hash))?;
    assert!(
        matches!(blobs.get(&dir_hash).await, Err(SessionError::Store(_))),
        "directory at blob path fails read"
    );

    let blocked_data = TempDir::new()?;
    fs::write(blocked_data.0.join("blobs"), "file")?;
    let blocked = SessionService::new(db, &blocked_data.0);
    assert!(
        matches!(blocked.blobs().put(b"x").await, Err(SessionError::Store(_))),
        "file at blobs_dir fails put"
    );
    Ok(())
}
