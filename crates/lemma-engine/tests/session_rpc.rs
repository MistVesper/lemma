//! `SessionService` over Connect on an engine: session lifecycle and
//! the failures clients receive.
mod common;

use std::error::Error;
use std::fs;

use common::{
    DataDir, Expected, Reply, TestEngine, assert_expected, assert_failure, assert_internal,
    directory_failure, field_failure, not_found_failure,
};
use lemma_proto::lemma::v1::field_violation::{Field, Rule};
use lemma_proto::lemma::v1::not_found::Resource;
use serde_json::{Value, json};

const LIST: &str = "/lemma.v1.SessionService/ListSessions";
const CREATE: &str = "/lemma.v1.SessionService/CreateSession";
const RENAME: &str = "/lemma.v1.SessionService/RenameSession";
const MESSAGES: &str = "/lemma.v1.SessionService/ListMessages";
const SET_LEAF: &str = "/lemma.v1.SessionService/SetSessionLeaf";
const SET_LABEL: &str = "/lemma.v1.SessionService/SetMessageLabel";
const DELETE: &str = "/lemma.v1.SessionService/DeleteSession";
const GET_DRAFT: &str = "/lemma.v1.SessionService/GetDraft";
const SET_DRAFT: &str = "/lemma.v1.SessionService/SetDraft";

fn session_id(reply: &Reply) -> Result<String, Box<dyn Error>> {
    reply.body["session"]["id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("no session id in {reply:?}").into())
}

#[tokio::test]
async fn sessions_are_created_renamed_listed_and_deleted() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;

    let created = engine.call(CREATE, &json!({})).await?;
    let id = session_id(&created)?;
    let renamed = engine
        .call(RENAME, &json!({ "id": id, "title": " Plans " }))
        .await?;
    let listed = engine.call(LIST, &json!({})).await?;
    let messages = engine.call(MESSAGES, &json!({ "sessionId": id })).await?;
    let rewound = engine.call(SET_LEAF, &json!({ "sessionId": id })).await?;
    let cleared_leaf = engine
        .call(SET_LEAF, &json!({ "sessionId": id, "leafId": "" }))
        .await?;
    let deleted = engine.call(DELETE, &json!({ "id": id })).await?;
    let after = engine.call(LIST, &json!({})).await?;

    assert_eq!(created.status, 200, "{created:?}");
    assert!(
        created.body["session"]["updatedAt"].is_string(),
        "creation time: {created:?}"
    );
    assert_eq!(
        (
            &renamed.body["session"]["id"],
            &renamed.body["session"]["title"]
        ),
        (&json!(id), &json!("Plans")),
        "renamed session"
    );
    assert_eq!(
        listed.body["sessions"],
        json!([renamed.body["session"]]),
        "listed sessions"
    );
    assert_eq!(messages.body, json!({}), "an empty session has no messages");
    assert_eq!(rewound.status, 200, "{rewound:?}");
    assert!(
        rewound.body["session"].get("leafId").is_none(),
        "omitted leafId clears leaf: {rewound:?}"
    );
    assert_eq!(cleared_leaf.status, 200, "{cleared_leaf:?}");
    assert!(
        cleared_leaf.body["session"].get("leafId").is_none(),
        "empty leafId clears leaf: {cleared_leaf:?}"
    );
    assert_eq!(deleted.status, 200, "{deleted:?}");
    assert_eq!(after.body, json!({}), "no sessions left");
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn drafts_are_kept_per_session_until_cleared_or_their_session_is_deleted()
-> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let id = session_id(&engine.call(CREATE, &json!({})).await?)?;

    let stored = engine
        .call(
            SET_DRAFT,
            &json!({ "sessionId": id, "text": "half a thought" }),
        )
        .await?;
    engine
        .call(SET_DRAFT, &json!({ "text": "next session" }))
        .await?;
    let session_draft = engine.call(GET_DRAFT, &json!({ "sessionId": id })).await?;
    let new_session_draft = engine.call(GET_DRAFT, &json!({})).await?;
    engine.call(SET_DRAFT, &json!({ "text": "" })).await?;
    let cleared = engine.call(GET_DRAFT, &json!({})).await?;
    engine.call(DELETE, &json!({ "id": id })).await?;
    let deleted = engine.call(GET_DRAFT, &json!({ "sessionId": id })).await?;

    assert_eq!(stored.status, 200, "{stored:?}");
    assert_eq!(session_draft.body, json!({ "text": "half a thought" }));
    assert_eq!(new_session_draft.body, json!({ "text": "next session" }));
    assert_eq!(cleared.body, json!({}), "empty text deletes the draft");
    assert_eq!(
        deleted.body,
        json!({}),
        "deleting a session deletes its draft"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn invalid_requests_carry_their_failures() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let id = session_id(&engine.call(CREATE, &json!({})).await?)?;
    let unknown = "00000000-0000-4000-8000-000000000000";
    let calls: [(&str, Value, Expected); 17] = [
        (
            RENAME,
            json!({ "id": id, "title": " " }),
            Expected::Failure(field_failure(Field::SessionTitle, Rule::Required)),
        ),
        (
            RENAME,
            json!({ "id": "x", "title": "t" }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            RENAME,
            json!({ "id": unknown, "title": "t" }),
            Expected::Failure(not_found_failure(Resource::Session)),
        ),
        (
            MESSAGES,
            json!({ "sessionId": "x" }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            SET_LEAF,
            json!({ "sessionId": "x" }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            SET_LEAF,
            json!({ "sessionId": id, "leafId": "x" }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            SET_LEAF,
            json!({ "sessionId": unknown }),
            Expected::Failure(not_found_failure(Resource::Session)),
        ),
        (
            SET_LEAF,
            json!({ "sessionId": id, "leafId": unknown }),
            Expected::Failure(not_found_failure(Resource::Message)),
        ),
        (
            SET_LABEL,
            json!({ "sessionId": "x", "messageId": unknown, "label": "hi" }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            SET_LABEL,
            json!({ "sessionId": id, "messageId": "x", "label": "hi" }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            SET_LABEL,
            json!({ "sessionId": id, "messageId": unknown, "label": "hi" }),
            Expected::Failure(not_found_failure(Resource::Message)),
        ),
        (
            MESSAGES,
            json!({ "sessionId": unknown }),
            Expected::Failure(not_found_failure(Resource::Session)),
        ),
        (
            DELETE,
            json!({ "id": "x" }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            GET_DRAFT,
            json!({ "sessionId": "x" }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            SET_DRAFT,
            json!({ "sessionId": "x", "text": "t" }),
            Expected::Internal("invalid id `x`"),
        ),
        (
            SET_DRAFT,
            json!({ "sessionId": unknown, "text": "t" }),
            Expected::Failure(not_found_failure(Resource::Session)),
        ),
        (
            DELETE,
            json!({ "id": unknown }),
            Expected::Failure(not_found_failure(Resource::Session)),
        ),
    ];

    for (path, body, expected) in calls {
        let reply = engine.call(path, &body).await?;
        assert_expected(&reply, &expected);
    }
    let still_there = engine.call(LIST, &json!({})).await?;
    assert_eq!(
        still_there.body["sessions"][0]["id"],
        json!(id),
        "rejected calls change nothing"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_database_failure_is_an_internal_error() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    engine.close().await;

    let list = engine.call(LIST, &json!({})).await?;
    let create = engine.call(CREATE, &json!({})).await?;

    assert_internal(&list, "db: ");
    assert_internal(&create, "db: ");
    Ok(())
}

#[tokio::test]
async fn the_engine_binds_a_session_to_an_existing_directory() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    let canonical = dunce::canonicalize(&dir.0)?;
    let missing = DataDir::new();

    let created = engine.call(CREATE, &json!({ "directory": dir.0 })).await?;
    let listed = engine.call(LIST, &json!({})).await?;
    let rejected = engine
        .call(CREATE, &json!({ "directory": missing.0 }))
        .await?;

    let expected = Value::from(canonical.to_string_lossy().into_owned());
    assert_eq!(
        created.body["session"]["directory"], expected,
        "{created:?}"
    );
    assert_eq!(
        listed.body["sessions"][0]["directory"], expected,
        "{listed:?}"
    );
    assert_failure(
        &rejected,
        &directory_failure(&missing.0.display().to_string()),
    );
    engine.close().await;
    Ok(())
}
