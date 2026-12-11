//! `ProviderService` over Connect on an engine, against an
//! OpenAI-compatible vendor served on the loopback interface.

mod common;

use std::error::Error;

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use common::{TestEngine, assert_internal, assert_reason, serve};
use lemma_proto::lemma::v1::ErrorReason;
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
            "openaiChat": {
                "tools": true,
                "developerRole": true,
                "streamIncludeUsage": true,
                "promptCacheKey": true,
                "stream": { "defaultValue": true },
            },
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
async fn providers_round_trip_through_create_list_update_and_delete() -> Result<(), Box<dyn Error>>
{
    let mut engine = TestEngine::open().await?;

    let created = engine
        .call(CREATE, &provider("https://api.example.com/v1/"))
        .await?;
    let id = created.body["provider"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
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
                "models": {
                    "models": [{
                        "id": "m2",
                        "name": "Model 2",
                        "enabled": true,
                        "openaiChat": { "tools": true },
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
        created.body["provider"]["models"][0]["openaiChat"]["developerRole"],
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
    assert_reason(&without_key, ErrorReason::ProviderKeyRequired);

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
    assert_reason(&deleted, ErrorReason::ProviderNotFound);

    let reset = engine.call(RESET, &json!({ "id": id })).await?;
    assert_eq!(reset.status, 200);
    assert_eq!(
        reset.body["provider"]["baseUrl"],
        "https://api.deepseek.com"
    );
    assert_eq!(reset.body["provider"]["apiKey"], "sk-1");
    assert_eq!(reset.body["provider"]["enabled"], true);
    assert!(
        reset.body["provider"].get("presetModified").is_none(),
        "false bool omitted in proto3 JSON"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn openai_chat_all_27_features_round_trip_through_provider_rpc() -> Result<(), Box<dyn Error>>
{
    let mut engine = TestEngine::open().await?;
    let full_features = json!({
        "tools": true,
        "developerRole": true,
        "streamIncludeUsage": true,
        "promptCacheKey": true,
        "imageInput": true,
        "audioInput": true,
        "fileInput": true,
        "videoInput": true,
        "reasoningEffort": {
            "values": [
                "OPENAI_REASONING_EFFORT_NONE",
                "OPENAI_REASONING_EFFORT_MINIMAL",
                "OPENAI_REASONING_EFFORT_LOW",
                "OPENAI_REASONING_EFFORT_MEDIUM",
                "OPENAI_REASONING_EFFORT_HIGH",
                "OPENAI_REASONING_EFFORT_XHIGH",
                "OPENAI_REASONING_EFFORT_MAX",
            ],
            "defaultValue": "OPENAI_REASONING_EFFORT_MEDIUM",
        },
        "thinking": {
            "types": [
                "OPENAI_THINKING_TYPE_ENABLED",
                "OPENAI_THINKING_TYPE_DISABLED",
            ],
            "defaultType": "OPENAI_THINKING_TYPE_ENABLED",
        },
        "enableThinking": { "defaultValue": true },
        "serviceTier": {
            "values": [
                "OPENAI_SERVICE_TIER_AUTO",
                "OPENAI_SERVICE_TIER_DEFAULT",
                "OPENAI_SERVICE_TIER_FLEX",
                "OPENAI_SERVICE_TIER_SCALE",
                "OPENAI_SERVICE_TIER_PRIORITY",
                "OPENAI_SERVICE_TIER_FAST",
            ],
            "defaultValue": "OPENAI_SERVICE_TIER_AUTO",
        },
        "webSearchOptions": {
            "contextSizes": [
                "OPENAI_SEARCH_CONTEXT_SIZE_LOW",
                "OPENAI_SEARCH_CONTEXT_SIZE_MEDIUM",
                "OPENAI_SEARCH_CONTEXT_SIZE_HIGH",
            ],
            "defaultContextSize": "OPENAI_SEARCH_CONTEXT_SIZE_MEDIUM",
        },
        "deepseekWebSearch": true,
        "glmWebSearch": true,
        "maxCompletionTokens": { "max": 65536, "defaultValue": 8192 },
        "maxTokens": { "max": 16384, "defaultValue": 4096 },
        "verbosity": {
            "values": [
                "OPENAI_VERBOSITY_LOW",
                "OPENAI_VERBOSITY_MEDIUM",
                "OPENAI_VERBOSITY_HIGH",
            ],
            "defaultValue": "OPENAI_VERBOSITY_MEDIUM",
        },
        "promptCacheOptions": {
            "ttls": ["OPENAI_PROMPT_CACHE_TTL_30M"],
            "defaultValue": {
                "mode": "OPENAI_PROMPT_CACHE_MODE_IMPLICIT",
                "ttl": "OPENAI_PROMPT_CACHE_TTL_30M",
            },
        },
        "promptCacheRetention": {
            "values": [
                "OPENAI_PROMPT_CACHE_RETENTION_IN_MEMORY",
                "OPENAI_PROMPT_CACHE_RETENTION_24H",
            ],
            "defaultValue": "OPENAI_PROMPT_CACHE_RETENTION_24H",
        },
        "temperature": { "min": 0.0, "max": 2.0, "defaultValue": 0.7 },
        "topP": { "min": 0.0, "max": 1.0, "defaultValue": 0.9 },
        "topK": { "min": 1, "max": 100, "defaultValue": 40 },
        "frequencyPenalty": { "min": -2.0, "max": 2.0, "defaultValue": 0.0 },
        "presencePenalty": { "min": -2.0, "max": 2.0, "defaultValue": 0.0 },
        "parallelToolCalls": { "defaultValue": true },
        "stop": { "maxSequences": 4 },
    });

    let created = engine
        .call(
            CREATE,
            &json!({
                "apiFormat": "API_FORMAT_OPENAI",
                "identifier": "full-chat",
                "name": "Full Chat",
                "baseUrl": "https://api.openai.com/v1",
                "apiKey": "sk-full",
                "models": [{
                    "id": "gpt-5.6",
                    "name": "GPT-5.6",
                    "enabled": true,
                    "contextWindow": 1048576,
                    "vendor": "openai",
                    "releaseDate": "2026-10-01",
                    "openaiChat": full_features,
                }],
            }),
        )
        .await?;
    assert_eq!(created.status, 200, "{created:?}");
    let got = &created.body["provider"]["models"][0]["openaiChat"];
    assert_eq!(
        got["reasoningEffort"]["values"].as_array().map(Vec::len),
        Some(7)
    );
    assert_eq!(
        got["serviceTier"]["values"].as_array().map(Vec::len),
        Some(6)
    );
    assert_eq!(
        got["promptCacheOptions"]["ttls"][0],
        "OPENAI_PROMPT_CACHE_TTL_30M"
    );
    assert_eq!(
        got["promptCacheRetention"]["defaultValue"],
        "OPENAI_PROMPT_CACHE_RETENTION_24H"
    );
    assert_eq!(got["stop"]["maxSequences"], 4);

    let full_responses = json!({
        "tools": true,
        "encryptedReasoning": true,
        "promptCacheKey": true,
        "imageInput": true,
        "fileInput": true,
        "stream": { "defaultValue": true },
        "store": { "defaultValue": false },
        "reasoningEffort": {
            "values": ["OPENAI_REASONING_EFFORT_MEDIUM", "OPENAI_REASONING_EFFORT_HIGH"],
            "defaultValue": "OPENAI_REASONING_EFFORT_MEDIUM",
        },
        "reasoningSummary": {
            "values": [
                "OPENAI_REASONING_SUMMARY_AUTO",
                "OPENAI_REASONING_SUMMARY_CONCISE",
                "OPENAI_REASONING_SUMMARY_DETAILED",
            ],
            "defaultValue": "OPENAI_REASONING_SUMMARY_AUTO",
        },
        "reasoningContext": {
            "values": [
                "OPENAI_REASONING_CONTEXT_AUTO",
                "OPENAI_REASONING_CONTEXT_CURRENT_TURN",
                "OPENAI_REASONING_CONTEXT_ALL_TURNS",
            ],
            "defaultValue": "OPENAI_REASONING_CONTEXT_CURRENT_TURN",
        },
        "reasoningMode": {
            "values": ["OPENAI_REASONING_MODE_STANDARD", "OPENAI_REASONING_MODE_PRO"],
            "defaultValue": "OPENAI_REASONING_MODE_PRO",
        },
        "serviceTier": {
            "values": [
                "OPENAI_RESPONSES_SERVICE_TIER_AUTO",
                "OPENAI_RESPONSES_SERVICE_TIER_DEFAULT",
                "OPENAI_RESPONSES_SERVICE_TIER_FLEX",
                "OPENAI_RESPONSES_SERVICE_TIER_SCALE",
                "OPENAI_RESPONSES_SERVICE_TIER_PRIORITY",
                "OPENAI_RESPONSES_SERVICE_TIER_FAST",
                "OPENAI_RESPONSES_SERVICE_TIER_ULTRAFAST",
            ],
            "defaultValue": "OPENAI_RESPONSES_SERVICE_TIER_FLEX",
        },
        "webSearch": {
            "contextSizes": ["OPENAI_SEARCH_CONTEXT_SIZE_MEDIUM"],
            "defaultContextSize": "OPENAI_SEARCH_CONTEXT_SIZE_MEDIUM",
        },
        "toolChoice": {
            "values": [
                "OPENAI_TOOL_CHOICE_AUTO",
                "OPENAI_TOOL_CHOICE_NONE",
                "OPENAI_TOOL_CHOICE_REQUIRED",
                "OPENAI_TOOL_CHOICE_REQUIRED_FIRST_STEP",
            ],
            "defaultValue": "OPENAI_TOOL_CHOICE_REQUIRED_FIRST_STEP",
        },
        "maxOutputTokens": { "max": 128000 },
        "maxToolCalls": { "max": 16 },
        "textVerbosity": { "values": ["OPENAI_VERBOSITY_MEDIUM"] },
        "promptCacheOptions": {
            "ttls": [
                "OPENAI_RESPONSES_PROMPT_CACHE_TTL_30M",
                "OPENAI_RESPONSES_PROMPT_CACHE_TTL_12H",
            ],
            "defaultValue": {
                "mode": "OPENAI_PROMPT_CACHE_MODE_EXPLICIT",
                "ttl": "OPENAI_RESPONSES_PROMPT_CACHE_TTL_12H",
            },
        },
        "promptCacheRetention": {
            "values": ["OPENAI_PROMPT_CACHE_RETENTION_24H"],
        },
        "temperature": { "min": 0.0, "max": 2.0 },
        "topP": { "min": 0.0, "max": 1.0 },
        "parallelToolCalls": { "defaultValue": true },
    });
    let resp_created = engine
        .call(
            CREATE,
            &json!({
                "apiFormat": "API_FORMAT_OPENAI_RESPONSES",
                "identifier": "full-responses",
                "name": "Full Responses",
                "baseUrl": "https://api.openai.com/v1",
                "apiKey": "sk-resp",
                "models": [{
                    "id": "gpt-5.6-sol",
                    "name": "GPT-5.6 Sol",
                    "enabled": true,
                    "openaiResponses": full_responses,
                }],
            }),
        )
        .await?;
    assert_eq!(resp_created.status, 200, "{resp_created:?}");
    let got_resp = &resp_created.body["provider"]["models"][0]["openaiResponses"];
    assert_eq!(
        got_resp["serviceTier"]["values"].as_array().map(Vec::len),
        Some(7)
    );
    assert_eq!(
        got_resp["toolChoice"]["values"].as_array().map(Vec::len),
        Some(4)
    );
    assert_eq!(
        got_resp["promptCacheOptions"]["defaultValue"]["ttl"],
        "OPENAI_RESPONSES_PROMPT_CACHE_TTL_12H"
    );
    assert_eq!(
        json!([
            got_resp["reasoningContext"]["defaultValue"],
            got_resp["reasoningMode"]["defaultValue"],
            got_resp["serviceTier"]["defaultValue"],
            got_resp["toolChoice"]["defaultValue"],
        ]),
        json!([
            "OPENAI_REASONING_CONTEXT_CURRENT_TURN",
            "OPENAI_REASONING_MODE_PRO",
            "OPENAI_RESPONSES_SERVICE_TIER_FLEX",
            "OPENAI_TOOL_CHOICE_REQUIRED_FIRST_STEP",
        ])
    );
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
    assert_reason(&without_key, ErrorReason::ProviderKeyRequired);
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
async fn each_api_format_and_error_reasons_round_trip() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;

    for (index, (kind, feat_key)) in [
        ("API_FORMAT_OPENAI", "openaiChat"),
        ("API_FORMAT_OPENAI_RESPONSES", "openaiResponses"),
        ("API_FORMAT_ANTHROPIC", "anthropic"),
        ("API_FORMAT_GEMINI", "gemini"),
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
                        { "id": "m", "enabled": true, feat_key: { "tools": true } },
                        { "id": "bare", "enabled": true },
                    ],
                }),
            )
            .await?;
        assert_eq!(reply.body["provider"]["apiFormat"], kind);
        assert_eq!(reply.body["provider"]["models"][1][feat_key], json!({}));
        let id = reply.body["provider"]["id"]
            .as_str()
            .ok_or("no provider id")?;
        let updated = engine
            .call(
                UPDATE,
                &json!({
                    "id": id,
                    "models": { "models": [{ "id": "bare", "enabled": true }] },
                }),
            )
            .await?;
        assert_eq!(updated.body["provider"]["models"][0][feat_key], json!({}));
    }

    let unknown = "00000000-0000-4000-8000-000000000000";
    let mut no_kind = provider("https://api.example.com");
    no_kind["apiFormat"] = json!("API_FORMAT_UNSPECIFIED");
    let mut blank_identifier = provider("https://api.example.com");
    blank_identifier["identifier"] = json!(" ");
    let cases = [
        (
            engine.call(CREATE, &no_kind).await?,
            ErrorReason::ApiFormatInvalid,
        ),
        (
            engine
                .call(CREATE, &provider("ftp://api.example.com"))
                .await?,
            ErrorReason::ProviderBaseUrlInvalid,
        ),
        (
            engine.call(RESET, &json!({ "id": unknown })).await?,
            ErrorReason::ProviderNotFound,
        ),
        (
            engine.call(DELETE, &json!({ "id": unknown })).await?,
            ErrorReason::ProviderNotFound,
        ),
        (
            engine
                .call(CHECK, &json!({ "id": unknown, "model": " " }))
                .await?,
            ErrorReason::ModelRequired,
        ),
        (
            engine
                .call(ORDER_WEB, &json!({ "function": "FUNCTION_UNSPECIFIED" }))
                .await?,
            ErrorReason::ProviderFieldsRequired,
        ),
        (
            engine.call(CREATE, &blank_identifier).await?,
            ErrorReason::ProviderIdentifierInvalid,
        ),
        (
            engine.call(CREATE, &provider(" ")).await?,
            ErrorReason::ProviderFieldsRequired,
        ),
        (
            engine
                .call(
                    ORDER_WEB,
                    &json!({ "function": "FUNCTION_SEARCH", "ids": ["not-a-uuid"] }),
                )
                .await?,
            ErrorReason::IdInvalid,
        ),
        (
            engine
                .call(
                    UPDATE,
                    &json!({ "id": unknown, "models": { "models": [] } }),
                )
                .await?,
            ErrorReason::ProviderNotFound,
        ),
    ];
    for (reply, reason) in &cases {
        assert_reason(reply, *reason);
    }

    let base_url = vendor().await?;
    let id = create(&engine, &provider(&base_url)).await?;
    let taken = engine.call(CREATE, &provider(&base_url)).await?;
    assert_reason(&taken, ErrorReason::ProviderIdentifierTaken);
    let answering = engine
        .call(CHECK, &json!({ "id": id, "model": " m1 " }))
        .await?;
    let missing = engine
        .call(CHECK, &json!({ "id": id, "model": "missing" }))
        .await?;
    assert_eq!((answering.status, &answering.body), (200, &json!({})));
    assert_eq!(
        missing.body,
        json!({ "error": "upstream 404: model not found" })
    );

    engine.reopen_with_secret_key("rotated").await?;
    let fetched = engine.call(FETCH, &json!({ "id": id })).await?;
    assert_internal(&fetched, "crypto: decrypt failed");
    engine.close().await;

    let closed = engine.call(LIST, &json!({})).await?;
    assert_internal(&closed, "db: ");
    Ok(())
}

#[tokio::test]
async fn anthropic_all_20_features_round_trip_through_provider_rpc() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let full_features = json!({
        "tools": true,
        "imageInput": true,
        "fileInput": true,
        "deepseekWebSearch": true,
        "stream": { "defaultValue": true },
        "maxTokens": { "max": 128000, "defaultValue": 128000 },
        "effort": {
            "values": [
                "ANTHROPIC_EFFORT_LOW",
                "ANTHROPIC_EFFORT_MEDIUM",
                "ANTHROPIC_EFFORT_HIGH",
                "ANTHROPIC_EFFORT_XHIGH",
                "ANTHROPIC_EFFORT_MAX",
            ],
            "defaultValue": "ANTHROPIC_EFFORT_HIGH",
        },
        "thinking": {
            "types": [
                "ANTHROPIC_THINKING_TYPE_ADAPTIVE",
                "ANTHROPIC_THINKING_TYPE_ENABLED",
                "ANTHROPIC_THINKING_TYPE_DISABLED",
                "ANTHROPIC_THINKING_TYPE_BETWEEN_TOOLS",
            ],
            "defaultType": "ANTHROPIC_THINKING_TYPE_ADAPTIVE",
        },
        "thinkingDisplay": {
            "values": [
                "ANTHROPIC_THINKING_DISPLAY_SUMMARIZED",
                "ANTHROPIC_THINKING_DISPLAY_OMITTED",
            ],
            "defaultValue": "ANTHROPIC_THINKING_DISPLAY_SUMMARIZED",
        },
        "thinkingBudgetTokens": { "min": 1024, "max": 64000, "defaultValue": 16384 },
        "webSearch": { "maxUsesLimit": 10, "defaultMaxUses": 5 },
        "cacheControl": {
            "ttls": [
                "ANTHROPIC_CACHE_TTL_5M",
                "ANTHROPIC_CACHE_TTL_1H",
            ],
            "defaultValue": { "ttl": "ANTHROPIC_CACHE_TTL_5M" },
        },
        "toolChoice": {
            "values": [
                "ANTHROPIC_TOOL_CHOICE_AUTO",
                "ANTHROPIC_TOOL_CHOICE_NONE",
                "ANTHROPIC_TOOL_CHOICE_ANY",
                "ANTHROPIC_TOOL_CHOICE_ANY_FIRST_STEP",
            ],
            "defaultValue": "ANTHROPIC_TOOL_CHOICE_AUTO",
        },
        "disableParallelToolUse": { "defaultValue": true },
        "serviceTier": {
            "values": [
                "ANTHROPIC_SERVICE_TIER_AUTO",
                "ANTHROPIC_SERVICE_TIER_STANDARD_ONLY",
            ],
            "defaultValue": "ANTHROPIC_SERVICE_TIER_AUTO",
        },
        "speed": {
            "values": [
                "ANTHROPIC_SPEED_STANDARD",
                "ANTHROPIC_SPEED_FAST",
            ],
            "defaultValue": "ANTHROPIC_SPEED_STANDARD",
        },
        "stopSequences": { "maxSequences": 16 },
        "temperature": { "min": 0.1, "max": 1.0, "defaultValue": 0.5 },
        "topP": { "min": 0.1, "max": 1.0, "defaultValue": 0.9 },
        "topK": { "min": 1, "max": 100, "defaultValue": 40 },
    });
    let created = engine
        .call(
            CREATE,
            &json!({
                "apiFormat": "API_FORMAT_ANTHROPIC",
                "identifier": "full-anthropic",
                "name": "Full Anthropic",
                "baseUrl": "https://api.anthropic.com",
                "apiKey": "sk-ant",
                "models": [{
                    "id": "claude-opus-5-5",
                    "name": "Claude Opus 5.5",
                    "enabled": true,
                    "contextWindow": 1000000,
                    "anthropic": full_features,
                }],
            }),
        )
        .await?;
    assert_eq!(created.status, 200, "{created:?}");
    assert_eq!(
        created.body["provider"]["models"][0]["anthropic"],
        full_features
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn gemini_all_23_features_round_trip_through_provider_rpc() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let full_features = json!({
        "tools": true,
        "imageInput": true,
        "audioInput": true,
        "fileInput": true,
        "videoInput": true,
        "googleSearch": true,
        "urlContext": true,
        "stream": { "defaultValue": true },
        "store": { "defaultValue": false },
        "thinkingLevel": {
            "values": [
                "GEMINI_THINKING_LEVEL_MINIMAL",
                "GEMINI_THINKING_LEVEL_LOW",
                "GEMINI_THINKING_LEVEL_MEDIUM",
                "GEMINI_THINKING_LEVEL_HIGH",
                "GEMINI_THINKING_LEVEL_XHIGH",
            ],
            "defaultValue": "GEMINI_THINKING_LEVEL_HIGH",
        },
        "thinkingBudget": { "min": -1, "max": 32768, "defaultValue": 4096 },
        "includeThoughts": { "defaultValue": true },
        "serviceTier": {
            "values": [
                "GEMINI_SERVICE_TIER_STANDARD",
                "GEMINI_SERVICE_TIER_FLEX",
                "GEMINI_SERVICE_TIER_PRIORITY",
            ],
            "defaultValue": "GEMINI_SERVICE_TIER_STANDARD",
        },
        "maxOutputTokens": { "max": 65536, "defaultValue": 65536 },
        "functionCallingMode": {
            "values": [
                "GEMINI_FUNCTION_CALLING_MODE_AUTO",
                "GEMINI_FUNCTION_CALLING_MODE_NONE",
                "GEMINI_FUNCTION_CALLING_MODE_ANY",
                "GEMINI_FUNCTION_CALLING_MODE_VALIDATED",
                "GEMINI_FUNCTION_CALLING_MODE_ANY_FIRST_STEP",
            ],
            "defaultValue": "GEMINI_FUNCTION_CALLING_MODE_AUTO",
        },
        "temperature": { "min": 0.1, "max": 2.0, "defaultValue": 1.0 },
        "topP": { "min": 0.1, "max": 1.0, "defaultValue": 0.95 },
        "topK": { "min": 1, "max": 64, "defaultValue": 40 },
        "stopSequences": { "maxSequences": 5 },
        "presencePenalty": { "min": -2.0, "max": 2.0, "defaultValue": 0.25 },
        "frequencyPenalty": { "min": -2.0, "max": 2.0, "defaultValue": -0.25 },
        "seed": { "defaultValue": 42 },
        "mediaResolution": {
            "values": [
                "GEMINI_MEDIA_RESOLUTION_LOW",
                "GEMINI_MEDIA_RESOLUTION_MEDIUM",
                "GEMINI_MEDIA_RESOLUTION_HIGH",
            ],
            "defaultValue": "GEMINI_MEDIA_RESOLUTION_HIGH",
        },
    });
    let created = engine
        .call(
            CREATE,
            &json!({
                "apiFormat": "API_FORMAT_GEMINI",
                "identifier": "full-gemini",
                "name": "Full Gemini",
                "baseUrl": "https://generativelanguage.googleapis.com",
                "apiKey": "goog-key",
                "models": [{
                    "id": "gemini-4-neon",
                    "name": "Gemini 4 Neon",
                    "enabled": true,
                    "contextWindow": 1048576,
                    "gemini": full_features,
                }],
            }),
        )
        .await?;
    assert_eq!(created.status, 200, "{created:?}");
    assert_eq!(
        created.body["provider"]["models"][0]["gemini"],
        full_features
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn unspecified_enum_values_in_model_features_are_dropped() -> Result<(), Box<dyn Error>> {
    let mut engine = TestEngine::open().await?;
    let cases = [
        (
            "API_FORMAT_OPENAI",
            "openaiChat",
            json!({
                "reasoningEffort": {
                    "values": ["OPENAI_REASONING_EFFORT_UNSPECIFIED"],
                    "defaultValue": "OPENAI_REASONING_EFFORT_UNSPECIFIED",
                },
                "thinking": {
                    "types": ["OPENAI_THINKING_TYPE_UNSPECIFIED"],
                    "defaultType": "OPENAI_THINKING_TYPE_UNSPECIFIED",
                },
                "serviceTier": {
                    "values": ["OPENAI_SERVICE_TIER_UNSPECIFIED"],
                    "defaultValue": "OPENAI_SERVICE_TIER_UNSPECIFIED",
                },
                "webSearchOptions": {
                    "contextSizes": ["OPENAI_SEARCH_CONTEXT_SIZE_UNSPECIFIED"],
                    "defaultContextSize": "OPENAI_SEARCH_CONTEXT_SIZE_UNSPECIFIED",
                },
                "verbosity": {
                    "values": ["OPENAI_VERBOSITY_UNSPECIFIED"],
                    "defaultValue": "OPENAI_VERBOSITY_UNSPECIFIED",
                },
                "promptCacheOptions": {
                    "ttls": ["OPENAI_PROMPT_CACHE_TTL_UNSPECIFIED"],
                    "defaultValue": {
                        "mode": "OPENAI_PROMPT_CACHE_MODE_UNSPECIFIED",
                        "ttl": "OPENAI_PROMPT_CACHE_TTL_UNSPECIFIED",
                    },
                },
                "promptCacheRetention": {
                    "values": ["OPENAI_PROMPT_CACHE_RETENTION_UNSPECIFIED"],
                    "defaultValue": "OPENAI_PROMPT_CACHE_RETENTION_UNSPECIFIED",
                },
                "toolChoice": {
                    "values": ["OPENAI_TOOL_CHOICE_UNSPECIFIED"],
                    "defaultValue": "OPENAI_TOOL_CHOICE_UNSPECIFIED",
                },
            }),
            json!({
                "reasoningEffort": {},
                "thinking": {},
                "serviceTier": {},
                "webSearchOptions": {},
                "verbosity": {},
                "promptCacheOptions": { "defaultValue": {} },
                "promptCacheRetention": {},
                "toolChoice": {},
            }),
        ),
        (
            "API_FORMAT_OPENAI_RESPONSES",
            "openaiResponses",
            json!({
                "reasoningSummary": {
                    "values": ["OPENAI_REASONING_SUMMARY_UNSPECIFIED"],
                    "defaultValue": "OPENAI_REASONING_SUMMARY_UNSPECIFIED",
                },
                "reasoningContext": {
                    "values": ["OPENAI_REASONING_CONTEXT_UNSPECIFIED"],
                    "defaultValue": "OPENAI_REASONING_CONTEXT_UNSPECIFIED",
                },
                "reasoningMode": {
                    "values": ["OPENAI_REASONING_MODE_UNSPECIFIED"],
                    "defaultValue": "OPENAI_REASONING_MODE_UNSPECIFIED",
                },
                "serviceTier": {
                    "values": ["OPENAI_RESPONSES_SERVICE_TIER_UNSPECIFIED"],
                    "defaultValue": "OPENAI_RESPONSES_SERVICE_TIER_UNSPECIFIED",
                },
                "promptCacheOptions": {
                    "ttls": ["OPENAI_RESPONSES_PROMPT_CACHE_TTL_UNSPECIFIED"],
                    "defaultValue": {
                        "mode": "OPENAI_PROMPT_CACHE_MODE_UNSPECIFIED",
                        "ttl": "OPENAI_RESPONSES_PROMPT_CACHE_TTL_UNSPECIFIED",
                    },
                },
            }),
            json!({
                "reasoningSummary": {},
                "reasoningContext": {},
                "reasoningMode": {},
                "serviceTier": {},
                "promptCacheOptions": { "defaultValue": {} },
            }),
        ),
        (
            "API_FORMAT_ANTHROPIC",
            "anthropic",
            json!({
                "effort": {
                    "values": ["ANTHROPIC_EFFORT_UNSPECIFIED"],
                    "defaultValue": "ANTHROPIC_EFFORT_UNSPECIFIED",
                },
                "thinking": {
                    "types": ["ANTHROPIC_THINKING_TYPE_UNSPECIFIED"],
                    "defaultType": "ANTHROPIC_THINKING_TYPE_UNSPECIFIED",
                },
                "thinkingDisplay": {
                    "values": ["ANTHROPIC_THINKING_DISPLAY_UNSPECIFIED"],
                    "defaultValue": "ANTHROPIC_THINKING_DISPLAY_UNSPECIFIED",
                },
                "cacheControl": {
                    "ttls": ["ANTHROPIC_CACHE_TTL_UNSPECIFIED"],
                    "defaultValue": { "ttl": "ANTHROPIC_CACHE_TTL_UNSPECIFIED" },
                },
                "toolChoice": {
                    "values": ["ANTHROPIC_TOOL_CHOICE_UNSPECIFIED"],
                    "defaultValue": "ANTHROPIC_TOOL_CHOICE_UNSPECIFIED",
                },
                "serviceTier": {
                    "values": ["ANTHROPIC_SERVICE_TIER_UNSPECIFIED"],
                    "defaultValue": "ANTHROPIC_SERVICE_TIER_UNSPECIFIED",
                },
                "speed": {
                    "values": ["ANTHROPIC_SPEED_UNSPECIFIED"],
                    "defaultValue": "ANTHROPIC_SPEED_UNSPECIFIED",
                },
            }),
            json!({
                "effort": {},
                "thinking": {},
                "thinkingDisplay": {},
                "cacheControl": { "defaultValue": {} },
                "toolChoice": {},
                "serviceTier": {},
                "speed": {},
            }),
        ),
        (
            "API_FORMAT_GEMINI",
            "gemini",
            json!({
                "thinkingLevel": {
                    "values": ["GEMINI_THINKING_LEVEL_UNSPECIFIED"],
                    "defaultValue": "GEMINI_THINKING_LEVEL_UNSPECIFIED",
                },
                "serviceTier": {
                    "values": ["GEMINI_SERVICE_TIER_UNSPECIFIED"],
                    "defaultValue": "GEMINI_SERVICE_TIER_UNSPECIFIED",
                },
                "functionCallingMode": {
                    "values": ["GEMINI_FUNCTION_CALLING_MODE_UNSPECIFIED"],
                    "defaultValue": "GEMINI_FUNCTION_CALLING_MODE_UNSPECIFIED",
                },
                "mediaResolution": {
                    "values": ["GEMINI_MEDIA_RESOLUTION_UNSPECIFIED"],
                    "defaultValue": "GEMINI_MEDIA_RESOLUTION_UNSPECIFIED",
                },
            }),
            json!({
                "thinkingLevel": {},
                "serviceTier": {},
                "functionCallingMode": {},
                "mediaResolution": {},
            }),
        ),
    ];
    for (index, (format, feat_key, features, kept)) in cases.into_iter().enumerate() {
        let created = engine
            .call(
                CREATE,
                &json!({
                    "apiFormat": format,
                    "identifier": format!("unspecified-{index}"),
                    "baseUrl": "https://api.example.com",
                    "models": [{ "id": "m", "enabled": true, feat_key: features }],
                }),
            )
            .await?;
        assert_eq!(
            created.body["provider"]["models"][0][feat_key], kept,
            "{format}"
        );
    }
    engine.close().await;
    Ok(())
}
