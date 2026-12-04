//! `ProviderService` over Connect on an engine, against an OpenAI-compatible vendor served on the
//! loopback interface.

use std::error::Error;

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use lemma_proto::lemma::v1::ErrorReason;
use serde_json::{Value, json};

use crate::common::{TestEngine, assert_internal, assert_reason, serve};

type TestResult = Result<(), Box<dyn Error>>;

const LIST: &str = "/lemma.v1.ProviderService/ListProviders";
const CREATE: &str = "/lemma.v1.ProviderService/CreateCustomProvider";
const UPDATE: &str = "/lemma.v1.ProviderService/UpdateCustomProvider";
const UPDATE_PREDEFINED: &str = "/lemma.v1.ProviderService/UpdatePredefinedProvider";
const DELETE: &str = "/lemma.v1.ProviderService/DeleteCustomProvider";
const FETCH: &str = "/lemma.v1.ProviderService/FetchModels";
const CHECK: &str = "/lemma.v1.ProviderService/CheckProvider";
const LIST_WEB: &str = "/lemma.v1.ProviderService/ListWebProviders";
const UPDATE_WEB: &str = "/lemma.v1.ProviderService/UpdateWebProvider";
const ORDER_WEB: &str = "/lemma.v1.ProviderService/SetWebProviderOrder";
const UNKNOWN: &str = "00000000-0000-4000-8000-000000000000";

/// Lists models for the key `sk-1` and answers every chat except for the model `missing`.
async fn vendor() -> Result<String, Box<dyn Error>> {
    let models = get(|headers: HeaderMap| async move {
        if headers.get("authorization").is_none_or(|v| v != "Bearer sk-1") {
            return (StatusCode::UNAUTHORIZED, "bad key".to_owned());
        }
        (StatusCode::OK, json!({ "data": [{ "id": "m1" }, { "id": "m2" }] }).to_string())
    });
    let chat = post(|body: String| async move {
        if body.contains("\"model\":\"missing\"") {
            return (StatusCode::NOT_FOUND, "model not found".to_owned());
        }
        (StatusCode::OK, "data: {\"choices\":[{\"delta\":{\"content\":\"pong\"}}]}\n\ndata: [DONE]\n\n".to_owned())
    });
    let router = Router::new().route("/v1/models", models).route("/v1/chat/completions", chat);
    Ok(format!("{}/v1", serve(router).await?))
}

fn provider(base_url: &str) -> Value {
    json!({
        "apiFormat": "API_FORMAT_OPENAI",
        "identifier": "main",
        "name": "Main",
        "baseUrl": base_url,
        "apiKey": "sk-1",
        "models": [{ "id": "m1", "toolCalling": true }],
        "apiPath": "/chat/completions",
        "modelsPath": "/models",
    })
}

fn id_of(value: &Value) -> Result<String, Box<dyn Error>> {
    value["id"].as_str().map(str::to_owned).ok_or_else(|| format!("no id in {value}").into())
}

async fn create(engine: &TestEngine, body: &Value) -> Result<String, Box<dyn Error>> {
    id_of(&engine.call(CREATE, body).await?.body["provider"])
}

fn web_provider<'body>(body: &'body Value, kind: &str) -> Result<&'body Value, Box<dyn Error>> {
    let mut providers = body["providers"].as_array().into_iter().flatten();
    Ok(providers.find(|provider| provider["kind"] == kind).ok_or(format!("no {kind} in {body}"))?)
}

#[tokio::test]
async fn providers_round_trip_over_connect() -> TestResult {
    let mut engine = TestEngine::open().await?;
    let created = engine.call(CREATE, &provider("https://api.example.com/v1/")).await?;
    let id = id_of(&created.body["provider"])?;
    let listed = engine.call(LIST, &json!({})).await?;
    let updated = engine
        .call(
            UPDATE,
            &json!({
                "id": id,
                "name": " Backup ",
                "baseUrl": " https://proxy.example.com/v1/ ",
                "apiPath": " /v2/chat ",
                "modelsPath": " /v2/models ",
                "enabled": false,
                "models": { "models": [{ "id": "m2", "toolCalling": true }] },
            }),
        )
        .await?;
    let deleted = engine.call(DELETE, &json!({ "id": id })).await?;
    let after = engine.call(LIST, &json!({})).await?;

    let custom = json!({
        "apiFormat": "API_FORMAT_OPENAI",
        "identifier": "main",
        "name": "Main",
        "baseUrl": "https://api.example.com/v1",
        "models": [{ "id": "m1", "toolCalling": true }],
        "apiPath": "/chat/completions",
        "modelsPath": "/models",
    });
    assert_eq!(created.body["provider"], json!({ "id": id, "apiKey": "sk-1", "enabled": true, "custom": custom }));
    assert_eq!(listed.body["providers"][1], created.body["provider"], "custom providers follow DeepSeek");
    let backup = json!({
        "apiFormat": "API_FORMAT_OPENAI",
        "identifier": "main",
        "name": "Backup",
        "baseUrl": "https://proxy.example.com/v1",
        "models": [{ "id": "m2", "toolCalling": true }],
        "apiPath": "/v2/chat",
        "modelsPath": "/v2/models",
    });
    assert_eq!(updated.body["provider"], json!({ "id": id, "apiKey": "sk-1", "custom": backup }), "disabled, key kept");
    assert_eq!(deleted.status, 200, "{deleted:?}");
    assert_eq!(after.body["providers"].as_array().map(Vec::len), Some(1), "{after:?}");
    let deepseek = &after.body["providers"][0];
    assert_eq!(deepseek["predefined"]["identifier"], "deepseek", "the predefined provider remains");

    let deepseek_id = id_of(deepseek)?;
    let enable =
        json!({ "id": deepseek_id, "apiKey": "sk-deepseek", "enabled": true, "defaultApiFormat": "API_FORMAT_OPENAI" });
    let enabled = engine.call(UPDATE_PREDEFINED, &enable).await?;
    let predefined = &enabled.body["provider"];
    let state = (&predefined["enabled"], &predefined["apiKey"], &predefined["predefined"]["defaultApiFormat"]);
    assert_eq!(state, (&json!(true), &json!("sk-deepseek"), &json!("API_FORMAT_OPENAI")), "predefined update");
    for (path, body, reason) in [
        (UPDATE_PREDEFINED, json!({ "id": deepseek_id, "apiKey": "" }), ErrorReason::ProviderKeyRequired),
        (
            UPDATE_PREDEFINED,
            json!({ "id": deepseek_id, "defaultApiFormat": "API_FORMAT_GEMINI" }),
            ErrorReason::ApiFormatInvalid,
        ),
        (
            UPDATE_PREDEFINED,
            json!({ "id": deepseek_id, "defaultApiFormat": "API_FORMAT_UNSPECIFIED" }),
            ErrorReason::ApiFormatInvalid,
        ),
        (FETCH, json!({ "id": deepseek_id }), ErrorReason::ProviderNotFound),
        (DELETE, json!({ "id": deepseek_id }), ErrorReason::ProviderNotFound),
    ] {
        assert_reason(&engine.call(path, &body).await?, reason);
    }

    for (index, api_format) in
        ["API_FORMAT_OPENAI", "API_FORMAT_ANTHROPIC", "API_FORMAT_GEMINI"].into_iter().enumerate()
    {
        let mut body = provider("https://api.example.com");
        body["apiFormat"] = json!(api_format);
        body["identifier"] = json!(format!("p{index}"));
        let reply = engine.call(CREATE, &body).await?;
        assert_eq!(reply.body["provider"]["custom"]["apiFormat"], api_format, "{reply:?}");
    }
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn invalid_provider_requests_carry_their_reasons() -> TestResult {
    let mut engine = TestEngine::open().await?;
    create(&engine, &provider("https://api.example.com")).await?;
    let mut unspecified = provider("https://api.example.com");
    unspecified["apiFormat"] = json!("API_FORMAT_UNSPECIFIED");
    let mut blank_identifier = provider("https://api.example.com");
    blank_identifier["identifier"] = json!(" ");

    for (path, body, reason) in [
        (CREATE, unspecified, ErrorReason::ApiFormatInvalid),
        (CREATE, blank_identifier, ErrorReason::ProviderIdentifierInvalid),
        (CREATE, provider(" "), ErrorReason::ProviderFieldsRequired),
        (CREATE, provider("ftp://api.example.com"), ErrorReason::ProviderBaseUrlInvalid),
        (UPDATE, json!({ "id": UNKNOWN, "baseUrl": "api.example.com" }), ErrorReason::ProviderBaseUrlInvalid),
        (CREATE, provider("https://api.example.com"), ErrorReason::ProviderIdentifierTaken),
        (UPDATE, json!({ "id": "x", "name": "n" }), ErrorReason::IdInvalid),
        (UPDATE, json!({ "id": UNKNOWN, "name": "n" }), ErrorReason::ProviderNotFound),
        (DELETE, json!({ "id": UNKNOWN }), ErrorReason::ProviderNotFound),
        (DELETE, json!({ "id": "x" }), ErrorReason::IdInvalid),
        (FETCH, json!({}), ErrorReason::IdInvalid),
        (FETCH, json!({ "id": "x" }), ErrorReason::IdInvalid),
        (FETCH, json!({ "id": UNKNOWN }), ErrorReason::ProviderNotFound),
        (CHECK, json!({ "id": UNKNOWN, "model": " " }), ErrorReason::ModelRequired),
        (CHECK, json!({ "model": "m1" }), ErrorReason::IdInvalid),
        (CHECK, json!({ "id": UNKNOWN, "model": "m1" }), ErrorReason::ProviderNotFound),
        (CHECK, json!({ "id": "x", "model": "m1" }), ErrorReason::IdInvalid),
    ] {
        assert_reason(&engine.call(path, &body).await?, reason);
    }
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn web_providers_round_trip_and_reject_invalid_requests() -> TestResult {
    let mut engine = TestEngine::open().await?;
    let listed = engine.call(LIST_WEB, &json!({})).await?;
    let native = id_of(web_provider(&listed.body, "KIND_NATIVE")?)?;
    let exa = id_of(web_provider(&listed.body, "KIND_EXA")?)?;
    let deepseek = id_of(web_provider(&listed.body, "KIND_DEEPSEEK")?)?;
    let exa_enabled = engine.call(UPDATE_WEB, &json!({ "id": exa, "apiKey": "sk-exa", "enabled": true })).await?;
    let deepseek_enabled =
        engine.call(UPDATE_WEB, &json!({ "id": deepseek, "apiKey": "sk-deepseek", "enabled": true })).await?;
    let search = engine.call(ORDER_WEB, &json!({ "function": "FUNCTION_SEARCH", "ids": [deepseek, exa] })).await?;
    let fetch =
        engine.call(ORDER_WEB, &json!({ "function": "FUNCTION_FETCH", "ids": [deepseek, exa, native] })).await?;
    let cleared = engine.call(UPDATE_WEB, &json!({ "id": exa, "apiKey": "" })).await?;

    let seeded: Vec<_> =
        listed.body["providers"].as_array().into_iter().flatten().map(|p| (&p["kind"], &p["name"])).collect();
    assert_eq!(
        seeded,
        [
            (&json!("KIND_NATIVE"), &json!("Native")),
            (&json!("KIND_EXA"), &json!("Exa")),
            (&json!("KIND_DEEPSEEK"), &json!("DeepSeek"))
        ]
    );
    assert_eq!(listed.body["providers"][0]["enabled"], true, "native starts enabled");
    assert_eq!(
        (&exa_enabled.body["provider"]["apiKey"], &deepseek_enabled.body["provider"]["apiKey"]),
        (&json!("sk-exa"), &json!("sk-deepseek"))
    );
    let search_rank = |kind| web_provider(&search.body, kind).map(|p| p["searchRank"].as_i64().unwrap_or_default());
    assert_eq!((search_rank("KIND_DEEPSEEK")?, search_rank("KIND_EXA")?), (0, 1), "search ranks");
    assert_eq!(web_provider(&fetch.body, "KIND_NATIVE")?["fetchRank"], 2, "native fetches last");
    let cleared = &cleared.body["provider"];
    let disabled = !cleared["enabled"].as_bool().unwrap_or_default();
    assert!(disabled && cleared.get("apiKey").is_none(), "clearing the key disables the provider: {cleared}");

    for (path, body, reason) in [
        (UPDATE_WEB, json!({ "id": exa, "enabled": true }), ErrorReason::ProviderKeyRequired),
        (UPDATE_WEB, json!({ "id": "x", "enabled": true }), ErrorReason::IdInvalid),
        (UPDATE_WEB, json!({ "id": UNKNOWN, "enabled": false }), ErrorReason::ProviderNotFound),
        (ORDER_WEB, json!({ "function": "FUNCTION_UNSPECIFIED" }), ErrorReason::ProviderFieldsRequired),
        (ORDER_WEB, json!({ "function": "FUNCTION_SEARCH", "ids": ["x"] }), ErrorReason::IdInvalid),
        (ORDER_WEB, json!({ "function": "FUNCTION_SEARCH", "ids": [] }), ErrorReason::ProviderNotFound),
        (ORDER_WEB, json!({ "function": "FUNCTION_SEARCH", "ids": [exa, exa] }), ErrorReason::ProviderNotFound),
        (
            ORDER_WEB,
            json!({ "function": "FUNCTION_SEARCH", "ids": [exa, deepseek, native] }),
            ErrorReason::ProviderNotFound,
        ),
    ] {
        assert_reason(&engine.call(path, &body).await?, reason);
    }
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn fetches_and_checks_reach_the_vendor_and_failures_are_internal() -> TestResult {
    let mut engine = TestEngine::open().await?;
    let base_url = vendor().await?;
    let id = create(&engine, &provider(&base_url)).await?;
    let mut bad_key = provider(&base_url);
    bad_key["identifier"] = json!("bad");
    bad_key["apiKey"] = json!("sk-2");
    let bad_id = create(&engine, &bad_key).await?;

    let fetched = engine.call(FETCH, &json!({ "id": id })).await?;
    let answering = engine.call(CHECK, &json!({ "id": id, "model": " m1 " })).await?;
    let missing = engine.call(CHECK, &json!({ "id": id, "model": "missing" })).await?;

    assert_eq!(fetched.body, json!({ "models": ["m1", "m2"] }), "fetched with the stored key");
    assert_internal(&engine.call(FETCH, &json!({ "id": bad_id })).await?, "fetch models: upstream 401: bad key");
    assert_eq!((answering.status, &answering.body), (200, &json!({})), "an answering model passes");
    let failed = json!({ "error": "upstream 404: model not found" });
    assert_eq!((missing.status, &missing.body), (200, &failed), "a failed check is a response");

    engine.reopen_with_secret_key("rotated").await?;
    assert_internal(&engine.call(FETCH, &json!({ "id": id })).await?, "crypto: decrypt failed");
    engine.close().await;
    assert_internal(&engine.call(LIST, &json!({})).await?, "db: ");
    Ok(())
}
