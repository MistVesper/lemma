//! `ProviderService` over Connect on an engine: provider CRUD, baked presets,
//! `capability_catalog` and `param_catalog` responses, algebraic `ParamSpec`
//! validation across all four API formats, and web provider ordering.

mod common;

use std::error::Error;
use std::fs;

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use common::{
    Expected, TestEngine, assert_expected, assert_failure, assert_internal, data_loss_failure,
    failure_of, field_failure, fields_failure, model_violation, not_found_failure,
    precondition_failure, serve, violation,
};
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::failure::Kind;
use lemma_proto::lemma::v1::field_violation::{Field, Rule};
use lemma_proto::lemma::v1::not_found::Resource;
use serde_json::{Value, json};

const LIST: &str = "/lemma.v1.ProviderService/ListProviders";
const CREATE: &str = "/lemma.v1.ProviderService/CreateProvider";
const UPDATE: &str = "/lemma.v1.ProviderService/UpdateProvider";
const RESET: &str = "/lemma.v1.ProviderService/ResetProvider";
const DELETE: &str = "/lemma.v1.ProviderService/DeleteProvider";
const FETCH: &str = "/lemma.v1.ProviderService/FetchModels";
const CHECK: &str = "/lemma.v1.ProviderService/CheckProvider";
const LIST_WEB: &str = "/lemma.v1.ProviderService/ListWebProviders";
const UPDATE_WEB: &str = "/lemma.v1.ProviderService/UpdateWebProvider";
const ORDER_WEB: &str = "/lemma.v1.ProviderService/SetWebProviderOrder";

async fn vendor() -> Result<String, Box<dyn Error>> {
    let router = Router::new()
        .route(
            "/v1/models",
            get(|headers: HeaderMap| async move {
                if headers
                    .get("authorization")
                    .is_none_or(|v| v != "Bearer sk-1")
                {
                    return (StatusCode::UNAUTHORIZED, "bad key".to_owned());
                }
                (
                    StatusCode::OK,
                    json!({ "data": [{ "id": "m1" }, { "id": "m2" }] }).to_string(),
                )
            }),
        )
        .route(
            "/v1/chat/completions",
            post(|body: String| async move {
                if body.contains("\"model\":\"missing\"") {
                    return (StatusCode::NOT_FOUND, "model not found".to_owned());
                }
                (
                    StatusCode::OK,
                    "data: {\"choices\":[{\"delta\":{\"content\":\"pong\"}}]}\n\ndata: [DONE]\n\n"
                        .to_owned(),
                )
            }),
        );
    Ok(format!("{}/v1", serve(router).await?))
}

fn provider(base_url: &str) -> Value {
    json!({
        "apiFormat": "API_FORMAT_OPENAI",
        "identifier": "main",
        "name": "Main",
        "baseUrl": base_url,
        "apiKey": "sk-1",
        "models": [{
            "id": "m1",
            "name": "Model 1",
            "enabled": true,
            "contextWindow": 128000,
            "vendor": "openai",
            "capabilities": {
                "tools": true,
                "developerRole": true,
                "streamIncludeUsage": true,
                "promptCacheKey": true,
            },
            "params": [{
                "key": "stream",
                "flag": { "defaultValue": true },
            }],
        }, {
            "id": "missing",
            "name": "Missing upstream",
            "enabled": true,
            "contextWindow": 128000,
        }],
        "apiPath": "/chat/completions",
        "modelsPath": "/models",
    })
}

async fn create(engine: &TestEngine, body: &Value) -> Result<String, Box<dyn Error>> {
    let reply = engine.call(CREATE, body).await?;
    reply.body["provider"]["id"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("no provider id in {reply:?}").into())
}

fn web_id(body: &Value, kind: &str) -> Result<String, Box<dyn Error>> {
    body["providers"]
        .as_array()
        .and_then(|providers| providers.iter().find(|provider| provider["kind"] == kind))
        .and_then(|provider| provider["id"].as_str())
        .map(str::to_owned)
        .ok_or_else(|| format!("no {kind} provider in {body}").into())
}

#[tokio::test]
async fn providers_and_catalogs_round_trip_through_create_list_update_and_delete()
-> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;

    let created = engine
        .call(CREATE, &provider("https://api.example.com/v1/"))
        .await?;
    let id = created.body["provider"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let listed = engine.call(LIST, &json!({})).await?;
    let cap_catalog = listed.body["capabilityCatalog"]
        .as_array()
        .ok_or("missing capabilityCatalog")?;
    let param_catalog = listed.body["paramCatalog"]
        .as_array()
        .ok_or("missing paramCatalog")?;
    assert!(!cap_catalog.is_empty(), "capabilityCatalog populated");
    assert!(!param_catalog.is_empty(), "paramCatalog populated");
    assert!(
        param_catalog.iter().any(|item| {
            item["apiFormat"] == "API_FORMAT_OPENAI"
                && item["template"]["key"] == "reasoning_effort"
                && item["surface"] == "PARAM_SURFACE_PILL"
                && item["reasoning"] == true
        }),
        "paramCatalog carries template, surface, and reasoning metadata"
    );
    assert!(
        param_catalog
            .iter()
            .filter(|item| item["template"]["key"] == "temperature")
            .all(|item| item["reasoning"].is_null()),
        "sampling parameters are not reasoning parameters"
    );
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
                "models": {
                    "models": [{
                        "id": "m2",
                        "name": "Model 2",
                        "enabled": true,
                        "contextWindow": 256000,
                        "capabilities": { "tools": true },
                    }],
                },
            }),
        )
        .await?;
    let deleted = engine.call(DELETE, &json!({ "id": id })).await?;
    let after = engine.call(LIST, &json!({})).await?;

    assert_eq!(created.body["provider"]["source"], "PROVIDER_SOURCE_CUSTOM");
    assert_eq!(created.body["provider"]["identifier"], "main");
    assert_eq!(created.body["provider"]["name"], "Main");
    assert_eq!(
        created.body["provider"]["baseUrl"],
        "https://api.example.com/v1"
    );
    assert_eq!(created.body["provider"]["models"][0]["id"], "m1");
    assert_eq!(
        created.body["provider"]["models"][0]["capabilities"]["developerRole"],
        true
    );
    let providers = listed.body["providers"]
        .as_array()
        .ok_or("missing providers")?;
    assert_eq!(providers.last(), Some(&created.body["provider"]));
    assert_eq!(updated.body["provider"]["name"], "Backup");
    assert_eq!(
        updated.body["provider"]["baseUrl"],
        "https://proxy.example.com/v1"
    );
    assert_eq!(updated.body["provider"]["models"][0]["id"], "m2");
    assert_eq!(deleted.status, 200);
    assert_eq!(
        after.body["providers"].as_array().map(Vec::len),
        Some(providers.len() - 1)
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn predefined_providers_customize_and_reset_via_unified_rpcs() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let base_url = vendor().await?;
    let listed = engine.call(LIST, &json!({})).await?;
    let ds = listed.body["providers"]
        .as_array()
        .and_then(|list| list.iter().find(|p| p["identifier"] == "deepseek-chat"))
        .ok_or("deepseek-chat preset missing")?;
    let id = ds["id"].as_str().ok_or("no id")?.to_owned();

    let without_key = engine
        .call(UPDATE, &json!({ "id": id, "enabled": true }))
        .await?;
    assert_failure(
        &without_key,
        &precondition_failure(v1::failed_precondition::Reason::ApiKeyRequired),
    );

    let updated = engine
        .call(
            UPDATE,
            &json!({
                "id": id,
                "apiKey": "sk-1",
                "enabled": true,
                "baseUrl": base_url,
                "modelsPath": "/models",
            }),
        )
        .await?;
    assert_eq!(updated.body["provider"]["enabled"], true);
    assert_eq!(updated.body["provider"]["presetModified"], true);

    let fetched = engine.call(FETCH, &json!({ "id": id })).await?;
    assert_eq!(fetched.body, json!({ "models": ["m1", "m2"] }));

    let deleted = engine.call(DELETE, &json!({ "id": id })).await?;
    assert_failure(&deleted, &not_found_failure(Resource::Provider));

    let reset = engine.call(RESET, &json!({ "id": id })).await?;
    assert_eq!(reset.status, 200);
    assert_eq!(
        reset.body["provider"]["baseUrl"],
        "https://api.deepseek.com"
    );
    assert_eq!(reset.body["provider"]["apiKey"], "sk-1");
    assert_eq!(reset.body["provider"]["enabled"], true);
    assert!(reset.body["provider"].get("presetModified").is_none());
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn all_param_domains_round_trip_and_invalid_params_report_their_failure()
-> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;

    let created = engine
        .call(
            CREATE,
            &json!({
                "apiFormat": "API_FORMAT_OPENAI",
                "identifier": "algebraic",
                "baseUrl": "https://api.example.com/v1",
                "models": [{
                    "id": "gpt-test",
                    "enabled": true,
                    "contextWindow": 128000,
                    "capabilities": {
                        "tools": true,
                        "imageInput": true,
                        "audioInput": true,
                        "fileInput": true,
                        "developerRole": true,
                        "streamIncludeUsage": true,
                        "promptCacheKey": true,
                        "deepseekWebSearch": true,
                        "glmWebSearch": true,
                    },
                    "params": [
                        { "key": "stop", "stringList": { "maxItems": 4 } },
                        { "key": "temperature", "floatRange": { "min": 0.0, "max": 2.0, "defaultValue": 0.7 } },
                        { "key": "max_completion_tokens", "intRange": { "min": 1, "max": 65536, "defaultValue": 4096 } },
                        { "key": "reasoning_effort", "choice": { "values": ["high", "low"], "defaultValue": "high" } },
                        { "key": "stream", "flag": { "defaultValue": true } },
                    ],
                }],
            }),
        )
        .await?;
    assert_eq!(created.status, 200, "{created:?}");
    let params = created.body["provider"]["models"][0]["params"]
        .as_array()
        .ok_or("missing params")?;
    assert_eq!(params.len(), 5);
    assert_eq!(
        params[0]["key"], "reasoning_effort",
        "params sorted into canonical catalog order"
    );
    let effort_param = params
        .iter()
        .find(|p| p["key"] == "reasoning_effort")
        .ok_or("missing reasoning_effort")?;
    assert_eq!(
        effort_param["choice"]["values"],
        json!(["low", "high"]),
        "enum choices normalized into canonical catalog order"
    );

    for (bad_param, expected) in [
        (
            json!({ "key": "stream" }),
            Expected::Internal("model parameter `stream` has no domain"),
        ),
        (
            json!({ "key": "thinking_level", "choice": { "values": ["HIGH"] } }),
            Expected::Internal("invalid model parameter `thinking_level`"),
        ),
        (
            json!({ "key": "temperature", "flag": { "defaultValue": true } }),
            Expected::Internal("invalid model parameter `temperature`"),
        ),
        (
            json!({ "key": "temperature", "floatRange": { "min": 2.0, "max": 1.0 } }),
            Expected::Failure(fields_failure(vec![model_violation(
                Field::ModelParam,
                Rule::OutOfRange,
                1,
                "temperature",
            )])),
        ),
    ] {
        let rejected = engine
            .call(
                CREATE,
                &json!({
                    "apiFormat": "API_FORMAT_OPENAI",
                    "identifier": "bad-params",
                    "baseUrl": "https://api.example.com/v1",
                    "models": [
                        { "id": "m", "enabled": true, "contextWindow": 128000 },
                        { "id": "m2", "enabled": true, "contextWindow": 128000, "params": [bad_param] },
                    ],
                }),
            )
            .await?;
        assert_expected(&rejected, &expected);
    }

    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn web_providers_round_trip_through_update_and_reorder() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let listed = engine.call(LIST_WEB, &json!({})).await?;
    let native = web_id(&listed.body, "KIND_NATIVE")?;
    let exa = web_id(&listed.body, "KIND_EXA")?;
    let deepseek = web_id(&listed.body, "KIND_DEEPSEEK")?;

    let without_key = engine
        .call(UPDATE_WEB, &json!({ "id": exa, "enabled": true }))
        .await?;
    let exa_enabled = engine
        .call(
            UPDATE_WEB,
            &json!({ "id": exa, "apiKey": "sk-exa", "enabled": true }),
        )
        .await?;
    let deepseek_enabled = engine
        .call(
            UPDATE_WEB,
            &json!({ "id": deepseek, "apiKey": "sk-deepseek", "enabled": true }),
        )
        .await?;
    let search_order = engine
        .call(
            ORDER_WEB,
            &json!({ "function": "FUNCTION_SEARCH", "ids": [deepseek, exa] }),
        )
        .await?;
    let fetch_order = engine
        .call(
            ORDER_WEB,
            &json!({ "function": "FUNCTION_FETCH", "ids": [deepseek, exa, native] }),
        )
        .await?;
    let cleared = engine
        .call(UPDATE_WEB, &json!({ "id": exa, "apiKey": "" }))
        .await?;
    assert_failure(
        &without_key,
        &precondition_failure(v1::failed_precondition::Reason::ApiKeyRequired),
    );
    assert_eq!(exa_enabled.body["provider"]["apiKey"], "sk-exa");
    assert_eq!(deepseek_enabled.body["provider"]["apiKey"], "sk-deepseek");
    assert_eq!(search_order.status, 200);
    assert_eq!(fetch_order.status, 200);
    assert!(
        !cleared.body["provider"]["enabled"]
            .as_bool()
            .unwrap_or_default()
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn each_api_format_and_failures_round_trip() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;

    for (index, kind) in [
        "API_FORMAT_OPENAI",
        "API_FORMAT_OPENAI_RESPONSES",
        "API_FORMAT_ANTHROPIC",
        "API_FORMAT_GEMINI",
    ]
    .into_iter()
    .enumerate()
    {
        let reply = engine
            .call(
                CREATE,
                &json!({
                    "apiFormat": kind,
                    "identifier": format!("p{index}"),
                    "baseUrl": "https://api.example.com",
                    "models": [
                        { "id": "m", "enabled": true, "contextWindow": 128000, "capabilities": { "tools": true } },
                        { "id": "bare", "enabled": true, "contextWindow": 128000 },
                    ],
                }),
            )
            .await?;
        assert_eq!(reply.body["provider"]["apiFormat"], kind);
        assert_eq!(
            reply.body["provider"]["models"][0]["capabilities"]["tools"],
            true
        );
        assert_eq!(
            reply.body["provider"]["models"][1]["capabilities"],
            json!({})
        );
        let id = reply.body["provider"]["id"]
            .as_str()
            .ok_or("no provider id")?;
        let updated = engine
            .call(
                UPDATE,
                &json!({
                    "id": id,
                    "models": { "models": [{ "id": "bare", "enabled": true, "contextWindow": 128000 }] },
                }),
            )
            .await?;
        assert_eq!(
            updated.body["provider"]["models"][0]["capabilities"],
            json!({})
        );
    }

    let unknown = "00000000-0000-4000-8000-000000000000";
    let mut no_kind = provider("https://api.example.com");
    no_kind["apiFormat"] = json!("API_FORMAT_UNSPECIFIED");
    let mut blank_identifier = provider("https://api.example.com");
    blank_identifier["identifier"] = json!(" ");
    let cases = [
        (
            engine.call(CREATE, &no_kind).await?,
            Expected::Internal("invalid API format"),
        ),
        (
            engine
                .call(CREATE, &provider("ftp://api.example.com"))
                .await?,
            Expected::Failure(field_failure(Field::ProviderBaseUrl, Rule::Malformed)),
        ),
        (
            engine.call(RESET, &json!({ "id": unknown })).await?,
            Expected::Failure(not_found_failure(Resource::Provider)),
        ),
        (
            engine.call(DELETE, &json!({ "id": unknown })).await?,
            Expected::Failure(not_found_failure(Resource::Provider)),
        ),
        (
            engine
                .call(CHECK, &json!({ "id": unknown, "model": " " }))
                .await?,
            Expected::Failure(field_failure(Field::Model, Rule::Required)),
        ),
        (
            engine
                .call(ORDER_WEB, &json!({ "function": "FUNCTION_UNSPECIFIED" }))
                .await?,
            Expected::Internal("unknown web function"),
        ),
        (
            engine.call(CREATE, &blank_identifier).await?,
            Expected::Failure(field_failure(Field::ProviderIdentifier, Rule::Required)),
        ),
        (
            engine.call(CREATE, &provider(" ")).await?,
            Expected::Failure(field_failure(Field::ProviderBaseUrl, Rule::Required)),
        ),
        (
            engine
                .call(
                    ORDER_WEB,
                    &json!({ "function": "FUNCTION_SEARCH", "ids": ["not-a-uuid"] }),
                )
                .await?,
            Expected::Internal("invalid id `not-a-uuid`"),
        ),
        (
            engine
                .call(
                    UPDATE,
                    &json!({ "id": unknown, "models": { "models": [] } }),
                )
                .await?,
            Expected::Failure(not_found_failure(Resource::Provider)),
        ),
    ];
    for (reply, expected) in &cases {
        assert_expected(reply, expected);
    }

    let base_url = vendor().await?;
    let id = create(&engine, &provider(&base_url)).await?;
    let taken = engine.call(CREATE, &provider(&base_url)).await?;
    assert_failure(
        &taken,
        &field_failure(Field::ProviderIdentifier, Rule::Taken),
    );
    let answering = engine
        .call(CHECK, &json!({ "id": id, "model": " m1 " }))
        .await?;
    let missing = engine
        .call(CHECK, &json!({ "id": id, "model": "missing" }))
        .await?;
    let unlisted = engine
        .call(CHECK, &json!({ "id": id, "model": "unlisted" }))
        .await?;
    assert_eq!((answering.status, &answering.body), (200, &json!({})));
    assert_eq!(missing.body["code"], "failed_precondition", "{missing:?}");
    assert!(
        matches!(
            failure_of(&missing.body).kind,
            Some(Kind::FailedPrecondition(_))
        ),
        "a failed check returns its classified failure as the RPC error: {missing:?}"
    );
    assert_failure(&unlisted, &not_found_failure(Resource::Model));

    engine.reopen_with_secret_key("rotated").await?;
    let fetched = engine.call(FETCH, &json!({ "id": id })).await?;
    assert_failure(
        &fetched,
        &data_loss_failure(v1::data_loss::Reason::ApiKeyUnreadable, "decrypt failed"),
    );
    fs::create_dir(engine.data_dir().join("providers.json.tmp"))?;
    let unwritten = engine
        .call(UPDATE, &json!({ "id": id, "name": "Renamed" }))
        .await?;
    assert_internal(&unwritten, "store: ");
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_provider_input_reports_every_violation_in_one_failure() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;

    let rejected = engine
        .call(
            CREATE,
            &json!({
                "apiFormat": "API_FORMAT_OPENAI",
                "identifier": " ",
                "baseUrl": " ",
                "models": [
                    { "id": " ", "enabled": true, "contextWindow": 128000 },
                    { "id": "m1", "enabled": true, "contextWindow": 0 },
                    { "id": "m1", "enabled": true, "contextWindow": 128000 },
                ],
            }),
        )
        .await?;

    assert_failure(
        &rejected,
        &fields_failure(vec![
            violation(Field::ProviderIdentifier, Rule::Required),
            violation(Field::ProviderBaseUrl, Rule::Required),
            model_violation(Field::ModelId, Rule::Required, 0, ""),
            model_violation(Field::ModelContextWindow, Rule::Required, 1, ""),
            model_violation(Field::ModelId, Rule::Taken, 2, ""),
        ]),
    );
    engine.close().await;
    Ok(())
}
