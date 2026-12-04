//! `SessionService` over Connect on an engine: the session lifecycle and the error reasons clients
//! receive.

use std::error::Error;
use std::fs;

use lemma_proto::lemma::v1::ErrorReason;
use serde_json::{Value, json};

use crate::common::{DataDir, Reply, TestEngine, assert_internal, assert_reason};

const LIST: &str = "/lemma.v1.SessionService/ListSessions";
const CREATE: &str = "/lemma.v1.SessionService/CreateSession";
const RENAME: &str = "/lemma.v1.SessionService/RenameSession";
const MESSAGES: &str = "/lemma.v1.SessionService/ListMessages";
const SET_LEAF: &str = "/lemma.v1.SessionService/SetSessionLeaf";
const SET_LABEL: &str = "/lemma.v1.SessionService/SetMessageLabel";
const DELETE: &str = "/lemma.v1.SessionService/DeleteSession";

fn session_id(reply: &Reply) -> Result<String, Box<dyn Error>> {
    reply.body["session"]["id"].as_str().map(str::to_owned).ok_or_else(|| format!("no session id in {reply:?}").into())
}

#[tokio::test]
async fn sessions_are_created_in_a_directory_renamed_listed_and_deleted() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    let canonical = dunce::canonicalize(&dir.0)?;

    let created = engine.call(CREATE, &json!({ "directory": dir.0.join(".") })).await?;
    let id = session_id(&created)?;
    let renamed = engine.call(RENAME, &json!({ "id": id, "title": " Plans " })).await?;
    let listed = engine.call(LIST, &json!({})).await?;
    let messages = engine.call(MESSAGES, &json!({ "sessionId": id })).await?;
    let rewound = engine.call(SET_LEAF, &json!({ "sessionId": id })).await?;
    let cleared = engine.call(SET_LEAF, &json!({ "sessionId": id, "leafId": "" })).await?;
    let deleted = engine.call(DELETE, &json!({ "id": id })).await?;
    let after = engine.call(LIST, &json!({})).await?;

    assert_eq!(created.body["session"]["directory"], json!(canonical.to_string_lossy()), "{created:?}");
    assert!(created.body["session"]["updatedAt"].is_string(), "creation time: {created:?}");
    let renamed_session = &renamed.body["session"];
    assert_eq!((&renamed_session["id"], &renamed_session["title"]), (&json!(id), &json!("Plans")), "renamed");
    assert_eq!(listed.body["sessions"], json!([renamed_session]), "listed sessions");
    assert_eq!(messages.body, json!({}), "an empty session has no messages");
    for reply in [&rewound, &cleared] {
        assert_eq!(reply.status, 200, "{reply:?}");
        assert!(reply.body["session"].get("leafId").is_none(), "an omitted or empty leafId clears the leaf: {reply:?}");
    }
    assert_eq!((deleted.status, &after.body), (200, &json!({})), "no sessions left");
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn invalid_requests_carry_their_reasons_and_change_nothing() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let id = session_id(&engine.call(CREATE, &json!({})).await?)?;
    let unknown = "00000000-0000-4000-8000-000000000000";
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    let file = dir.0.join("file");
    fs::write(&file, "x")?;
    let calls = [
        (CREATE, json!({ "directory": "relative" }), ErrorReason::DirectoryNotFound),
        (CREATE, json!({ "directory": dir.0.join("missing") }), ErrorReason::DirectoryNotFound),
        (CREATE, json!({ "directory": file }), ErrorReason::DirectoryNotFound),
        (RENAME, json!({ "id": id, "title": " " }), ErrorReason::TitleRequired),
        (RENAME, json!({ "id": "x", "title": "t" }), ErrorReason::IdInvalid),
        (RENAME, json!({ "id": unknown, "title": "t" }), ErrorReason::SessionNotFound),
        (MESSAGES, json!({ "sessionId": "x" }), ErrorReason::IdInvalid),
        (MESSAGES, json!({ "sessionId": unknown }), ErrorReason::SessionNotFound),
        (SET_LEAF, json!({ "sessionId": "x" }), ErrorReason::IdInvalid),
        (SET_LEAF, json!({ "sessionId": id, "leafId": "x" }), ErrorReason::IdInvalid),
        (SET_LEAF, json!({ "sessionId": unknown }), ErrorReason::SessionNotFound),
        (SET_LEAF, json!({ "sessionId": id, "leafId": unknown }), ErrorReason::MessageNotFound),
        (SET_LABEL, json!({ "sessionId": "x", "messageId": unknown, "label": "hi" }), ErrorReason::IdInvalid),
        (SET_LABEL, json!({ "sessionId": id, "messageId": "x", "label": "hi" }), ErrorReason::IdInvalid),
        (SET_LABEL, json!({ "sessionId": id, "messageId": unknown, "label": "hi" }), ErrorReason::MessageNotFound),
        (DELETE, json!({ "id": "x" }), ErrorReason::IdInvalid),
        (DELETE, json!({ "id": unknown }), ErrorReason::SessionNotFound),
    ];

    for (path, body, reason) in calls {
        assert_reason(&engine.call(path, &body).await?, reason);
    }
    let listed = engine.call(LIST, &json!({})).await?;
    let ids: Vec<&Value> = listed.body["sessions"].as_array().into_iter().flatten().map(|s| &s["id"]).collect();
    assert_eq!(ids, [&json!(id)], "rejected calls change nothing");
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_database_failure_is_an_internal_error() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    engine.close().await;

    assert_internal(&engine.call(LIST, &json!({})).await?, "db: ");
    assert_internal(&engine.call(CREATE, &json!({})).await?, "db: ");
    Ok(())
}
