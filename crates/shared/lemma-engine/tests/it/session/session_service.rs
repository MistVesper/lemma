//! Sessions and message trees against a migrated in-memory database.

use std::error::Error;

use chrono::DateTime;
use lemma_engine::adapter::{HttpConnector, ReqwestTransport};
use lemma_engine::db;
use lemma_engine::model::{ApiFormat, ContentBlock, Message as CoreMessage, StopReason, TextContent};
use lemma_engine::provider::{CreateCustomInput, ProviderModel, ProviderService};
use lemma_engine::session::{
    BranchTarget, LastModel, Message, MessageStatus, MessageUpdate, SessionError, SessionService, SessionTree,
    build_context_path,
};
use uuid::Uuid;

type TestResult = Result<(), Box<dyn Error>>;

fn user(text: &str) -> CoreMessage {
    CoreMessage::User { content: vec![ContentBlock::Text(TextContent { text: text.to_owned() })] }
}

fn assistant(text: &str) -> CoreMessage {
    let content = vec![ContentBlock::Text(TextContent { text: text.to_owned() })];
    CoreMessage::Assistant { content, stop_reason: StopReason::Stop, usage: None }
}

fn tool_result() -> CoreMessage {
    let (tool_call_id, tool_name) = ("call-1".to_owned(), "read_file".to_owned());
    CoreMessage::ToolResult { tool_call_id, tool_name, content: Vec::new(), is_error: false }
}

/// A settled message created `millis` after a fixed instant.
fn node(session_id: Uuid, parent_id: Option<Uuid>, body: CoreMessage, millis: i64) -> Message {
    let at = DateTime::from_timestamp_millis(1_700_000_000_000 + millis).unwrap_or_default();
    Message {
        id: Uuid::new_v4(),
        session_id,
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
    }
}

fn child(parent: &Message, body: CoreMessage, millis: i64) -> Message {
    node(parent.session_id, Some(parent.id), body, millis)
}

async fn append(sessions: &SessionService, messages: &[&Message]) -> TestResult {
    for &message in messages {
        sessions.append_message(message.clone()).await?;
    }
    Ok(())
}

#[tokio::test]
async fn sessions_keep_their_turn_state_and_delete_their_messages() -> TestResult {
    let sessions = SessionService::new(db::in_memory().await?);
    let older = sessions.create(None).await?;
    let newer = sessions.create(None).await?;
    let question = node(older.id, None, user("hi"), 0);
    append(&sessions, &[&question, &node(newer.id, None, user("kept"), 1)]).await?;
    let model = |name: &str| LastModel { provider_id: Uuid::new_v4(), model: name.to_owned() };
    let latest = model("model-b");

    sessions.update_leaf(older.id, question.id).await?;
    sessions.update_last_model(older.id, model("model-a")).await?;
    sessions.update_last_model(older.id, latest.clone()).await?;
    let found = sessions.find(older.id).await?.ok_or("session vanished")?;
    let order: Vec<Uuid> = sessions.list_sessions().await?.iter().map(|s| s.id).collect();
    sessions.delete(older.id).await?;

    assert_eq!((found.leaf_id, found.last_model), (Some(question.id), Some(latest)), "turn state");
    assert_eq!(order, [older.id, newer.id], "most recently updated first");
    assert!(sessions.all_messages(older.id).await?.is_empty(), "deleted session's messages");
    assert_eq!(sessions.all_messages(newer.id).await?.len(), 1, "other session's messages");
    Ok(())
}

#[tokio::test]
async fn messages_list_oldest_first_with_labels_and_settled_placeholders() -> TestResult {
    let sessions = SessionService::new(db::in_memory().await?);
    let session = sessions.create(None).await?.id;
    let other = sessions.create(None).await?.id;
    let empty = sessions.list_messages(session).await?;
    let root = Message { label: Some("root".to_owned()), ..node(session, None, user("question"), 0) };
    let first = child(&root, assistant("a1"), 10);
    let placeholder = Message {
        status: MessageStatus::Streaming,
        provider_id: Some(Uuid::new_v4()),
        model: Some("m".to_owned()),
        ..child(&root, assistant(""), 10)
    };
    let foreign = node(other, None, user("foreign"), 5);
    append(&sessions, &[&root, &first, &placeholder, &foreign]).await?;
    let error = Some("upstream closed".to_owned());
    let settled = MessageUpdate { body: assistant("partial"), status: MessageStatus::Error, error };

    sessions.update_message(placeholder.id, settled.clone()).await?;
    sessions.set_leaf(session, Some(placeholder.id)).await?;
    let tree = sessions.list_messages(session).await?;

    assert_eq!(empty, SessionTree { leaf_id: None, messages: Vec::new() }, "empty tree");
    let mut tied = [first.id, placeholder.id];
    tied.sort_unstable();
    let ids: Vec<Uuid> = tree.messages.iter().map(|m| m.id).collect();
    assert_eq!(ids, [root.id, tied[0], tied[1]], "oldest first, timestamp ties ordered by id");
    assert_eq!((tree.leaf_id, &tree.messages[0]), (Some(placeholder.id), &root), "leaf and stored root");
    let answer = tree.messages.iter().find(|m| m.id == placeholder.id).ok_or("placeholder vanished")?;
    let state = (&answer.body, answer.status, &answer.error, answer.parent_id, answer.provider_id, &answer.model);
    let expected = (
        &settled.body,
        settled.status,
        &settled.error,
        placeholder.parent_id,
        placeholder.provider_id,
        &placeholder.model,
    );
    assert_eq!(state, expected, "settling replaces only body, status, and error");

    let labeled = sessions.set_message_label(session, root.id, "  main branch  ").await?;
    let blank = sessions.set_message_label(session, root.id, " \t ").await?;
    sessions.set_message_label(session, root.id, "retry").await?;
    let emptied = sessions.set_message_label(session, root.id, "").await?;
    let labels = [labeled.label, blank.label, emptied.label, sessions.all_messages(session).await?[0].label.clone()];
    assert_eq!(labels, [Some("main branch".to_owned()), None, None, None], "trimmed, blank clears, persisted");
    let foreign_pairs = [(session, Uuid::new_v4()), (session, foreign.id), (other, root.id), (Uuid::new_v4(), root.id)];
    for (session_id, message_id) in foreign_pairs {
        let rejected = sessions.set_message_label(session_id, message_id, "nope").await;
        assert!(matches!(rejected, Err(SessionError::MessageNotFound)), "({session_id}, {message_id}): {rejected:?}");
    }
    let missing = sessions.list_messages(Uuid::new_v4()).await;
    assert!(matches!(missing, Err(SessionError::NotFound)), "missing session: {missing:?}");
    Ok(())
}

#[tokio::test]
async fn turns_continue_from_settled_boundaries_and_inherit_the_nearest_api_format() -> TestResult {
    let sessions = SessionService::new(db::in_memory().await?);
    let session = sessions.create(None).await?.id;
    let other = sessions.create(None).await?.id;
    let empty = sessions.create(None).await?.id;
    let root = node(session, None, user("question"), 0);
    let base = Message { api_format: Some(ApiFormat::OpenAiCompatible), ..child(&root, assistant("base"), 1) };
    let a_user = child(&base, user("branch a"), 2);
    let a = Message { api_format: Some(ApiFormat::Anthropic), ..child(&a_user, assistant("a"), 3) };
    let b_user = child(&base, user("branch b"), 4);
    let b = Message { api_format: Some(ApiFormat::Gemini), ..child(&b_user, assistant("b"), 5) };
    let b_tool = child(&b, tool_result(), 6);
    let b_last_tool = child(&b_tool, tool_result(), 7);
    let legacy_user = child(&a, user("follow-up"), 8);
    let legacy = Message { status: MessageStatus::Aborted, ..child(&legacy_user, assistant("legacy"), 9) };
    let streaming = Message { status: MessageStatus::Streaming, ..child(&root, assistant(""), 10) };
    let gap = Uuid::new_v4();
    let orphan = node(session, Some(gap), user("orphan"), 11);
    let orphan_tool = child(&orphan, tool_result(), 12);
    let foreign = node(other, None, assistant("other"), 13);
    let tree = [&root, &base, &a_user, &a, &b_user, &b, &b_tool, &b_last_tool, &legacy_user, &legacy, &streaming];
    append(&sessions, &tree).await?;
    append(&sessions, &[&orphan, &orphan_tool, &foreign]).await?;
    let (unknown, dangling) = (Uuid::new_v4(), Uuid::new_v4());
    let invalid = "invalid branch point";

    let resolutions = [
        (empty, None, BranchTarget::ActiveLeaf, Ok((None, None))),
        (session, Some(a_user.id), BranchTarget::ActiveLeaf, Ok((Some(a_user.id), Some(ApiFormat::OpenAiCompatible)))),
        (session, None, BranchTarget::Root, Ok((None, None))),
        (session, None, BranchTarget::Message(a.id), Ok((Some(a.id), Some(ApiFormat::Anthropic)))),
        (session, None, BranchTarget::Message(b_last_tool.id), Ok((Some(b_last_tool.id), Some(ApiFormat::Gemini)))),
        (session, None, BranchTarget::Message(base.id), Ok((Some(base.id), Some(ApiFormat::OpenAiCompatible)))),
        (session, Some(legacy.id), BranchTarget::ActiveLeaf, Ok((Some(legacy.id), None))),
        (session, Some(streaming.id), BranchTarget::ActiveLeaf, Err(invalid.to_owned())),
        (session, None, BranchTarget::Message(root.id), Err(invalid.to_owned())),
        (session, None, BranchTarget::Message(unknown), Err("message not found".to_owned())),
        (session, None, BranchTarget::Message(orphan_tool.id), Err(format!("not found: node {gap} missing in tree"))),
        (empty, Some(dangling), BranchTarget::ActiveLeaf, Err(format!("not found: node {dangling} missing in tree"))),
        (unknown, None, BranchTarget::Root, Err("session not found".to_owned())),
    ];
    for (session_id, leaf, target, expected) in resolutions {
        if let Some(leaf) = leaf {
            sessions.update_leaf(session_id, leaf).await?;
        }
        let resolved = sessions.resolve_branch_parent(session_id, target).await;
        let resolved = resolved.map(|(_, parent_id, api_format)| (parent_id, api_format)).map_err(|e| e.to_string());
        assert_eq!(resolved, expected, "{target:?} in {session_id}");
    }

    let leaves = [
        (session, Some(legacy.id), Ok(Some(legacy.id))),
        (session, Some(b_last_tool.id), Ok(Some(b_last_tool.id))),
        (session, None, Ok(None)),
        (unknown, None, Err("session not found")),
        (session, Some(unknown), Err("message not found")),
        (session, Some(foreign.id), Err("message not found")),
        (session, Some(streaming.id), Err(invalid)),
        (session, Some(root.id), Err(invalid)),
        (session, Some(b.id), Err(invalid)),
        (session, Some(b_tool.id), Err(invalid)),
    ];
    for (session_id, leaf, expected) in leaves {
        let set = sessions.set_leaf(session_id, leaf).await.map(|s| s.leaf_id).map_err(|e| e.to_string());
        assert_eq!(set, expected.map_err(str::to_owned), "leaf {leaf:?} in {session_id}");
    }

    let entries = sessions.all_messages(session).await?;
    let path = build_context_path(&entries, b_last_tool.id)?;
    assert_eq!(path, [&root, &base, &b_user, &b, &b_tool, &b_last_tool].map(|m| m.body.clone()), "root-first context");
    let broken = build_context_path(&entries, orphan_tool.id).map_err(|e| e.to_string());
    assert_eq!(broken, Err(format!("not found: node {gap} missing in tree")), "context through an absent message");
    Ok(())
}

#[tokio::test]
async fn store_failures_and_corrupt_rows_are_store_errors() -> TestResult {
    let db = db::in_memory().await?;
    let sessions = SessionService::new(db.clone());
    let id = sessions.create(None).await?.id;
    let message = node(id, None, user("hi"), 0);
    sessions.append_message(message.clone()).await?;
    sqlx::query("UPDATE messages SET api_format = 'bogus'").execute(&db).await?;
    let mut failures = vec![("corrupt api format", sessions.list_messages(id).await.err())];

    sqlx::query("DROP TABLE messages").execute(&db).await?;
    let settled = MessageUpdate { body: user("settled"), status: MessageStatus::Done, error: None };
    failures.extend([
        ("list messages", sessions.list_messages(id).await.err()),
        ("resolve branch parent", sessions.resolve_branch_parent(id, BranchTarget::ActiveLeaf).await.err()),
        ("set leaf", sessions.set_leaf(id, Some(Uuid::new_v4())).await.err()),
        ("set label", sessions.set_message_label(id, Uuid::new_v4(), "branch").await.err()),
        ("append message", sessions.append_message(message).await.err()),
        ("update message", sessions.update_message(Uuid::new_v4(), settled).await.err()),
        ("all messages", sessions.all_messages(id).await.err()),
    ]);

    sqlx::query("DROP TABLE sessions").execute(&db).await?;
    let last_model = LastModel { provider_id: Uuid::new_v4(), model: "m".to_owned() };
    failures.extend([
        ("list sessions", sessions.list_sessions().await.err()),
        ("find", sessions.find(id).await.err()),
        ("rename", sessions.rename(id, "Plans").await.err()),
        ("create", sessions.create(None).await.err()),
        ("delete", sessions.delete(id).await.err()),
        ("update leaf", sessions.update_leaf(id, Uuid::new_v4()).await.err()),
        ("update last model", sessions.update_last_model(id, last_model).await.err()),
        ("set leaf without sessions", sessions.set_leaf(id, None).await.err()),
        ("list messages without sessions", sessions.list_messages(id).await.err()),
        ("resolve without sessions", sessions.resolve_branch_parent(id, BranchTarget::Root).await.err()),
    ]);
    for (operation, failure) in failures {
        assert!(matches!(failure, Some(SessionError::Store(_))), "{operation}: {failure:?}");
    }
    Ok(())
}

#[tokio::test]
async fn deleting_a_provider_keeps_the_messages_and_sessions_that_used_it() -> TestResult {
    let db = db::in_memory().await?;
    let providers = ProviderService::new(db.clone(), "test-secret-key", HttpConnector::new(ReqwestTransport::new()));
    let sessions = SessionService::new(db);
    let provider = providers
        .create_custom(CreateCustomInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "main".to_owned(),
            name: "Main".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-original".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![ProviderModel { id: "model-a".to_owned(), tool_calling: true }],
        })
        .await?;
    let session = sessions.create(None).await?.id;
    let model = Some("model-a".to_owned());
    let answer = Message { provider_id: Some(provider.id), model, ..node(session, None, assistant("hello"), 0) };
    let last_model = LastModel { provider_id: provider.id, model: "model-a".to_owned() };
    sessions.append_message(answer.clone()).await?;
    sessions.update_last_model(session, last_model.clone()).await?;

    providers.delete_custom(provider.id).await?;

    assert_eq!(sessions.all_messages(session).await?, [answer], "message keeps its provider and model");
    let kept = sessions.find(session).await?.and_then(|s| s.last_model);
    assert_eq!(kept, Some(last_model), "session keeps its last model");
    Ok(())
}
