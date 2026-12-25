//! Provider calls on an engine: provider CRUD, built-in presets, the capability and
//! parameter catalogs, model validation across all four API formats, web providers, and the
//! failures clients receive.

mod common;

use std::error::Error;
use std::fs;

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use common::{
    assert_internal, broken_fields, call, choice, flag, model, open_engine, param, rejected, serve,
};
use lemma_core::wire::{
    CheckProviderRequest, CreateProviderRequest, DeleteProviderRequest, FetchModelsRequest, Model,
    Provider, ProviderSource, Reply, Request, ResetProviderRequest, SetWebProviderOrderRequest,
    UpdateProviderRequest, UpdateWebProviderRequest, WebFunction, WebProvider, WebProviderKind,
};
use lemma_core::{
    ApiFormat, FailureReason, Field, FieldRule, ModelCapabilities, ParamDomain, ParamSpec,
    ParamSurface,
};
use serde_json::json;

const UNKNOWN: &str = "00000000-0000-4000-8000-000000000000";

async fn vendor() -> Result<String, Box<dyn Error>> {
    let models = get(|headers: HeaderMap| async move {
        if headers
            .get("authorization")
            .is_none_or(|v| v != "Bearer sk-1")
        {
            return (StatusCode::UNAUTHORIZED, "bad key".to_owned());
        }
        let models = json!({ "data": [{ "id": "m1" }, { "id": "m2" }] });
        (StatusCode::OK, models.to_string())
    });
    let completions = post(|body: String| async move {
        if body.contains("\"model\":\"missing\"") {
            return (StatusCode::NOT_FOUND, "model not found");
        }
        (
            StatusCode::OK,
            "data: {\"choices\":[{\"delta\":{\"content\":\"pong\"}}]}\n\ndata: [DONE]\n\n",
        )
    });
    let router = Router::new()
        .route("/v1/models", models)
        .route("/v1/chat/completions", completions);
    Ok(format!("{}/v1", serve(router).await?))
}

fn provider(base_url: &str) -> CreateProviderRequest {
    CreateProviderRequest {
        identifier: "main".to_owned(),
        name: "Main".to_owned(),
        api_format: ApiFormat::OpenAiChatCompletions,
        base_url: base_url.to_owned(),
        api_key: "sk-1".to_owned(),
        api_path: "/chat/completions".to_owned(),
        models_path: "/models".to_owned(),
        models: vec![
            Model {
                name: "Model 1".to_owned(),
                vendor: "openai".to_owned(),
                capabilities: ModelCapabilities {
                    tools: true,
                    developer_role: true,
                    ..ModelCapabilities::default()
                },
                params: vec![param("stream", flag(true))],
                ..model("m1")
            },
            model("missing"),
        ],
    }
}

fn unchanged(id: &str) -> UpdateProviderRequest {
    UpdateProviderRequest {
        id: id.to_owned(),
        api_format: None,
        name: None,
        base_url: None,
        api_key: None,
        enabled: None,
        api_path: None,
        models_path: None,
        models: None,
    }
}

fn delete(id: &str) -> Request {
    Request::DeleteProvider(DeleteProviderRequest { id: id.to_owned() })
}

fn reset(id: &str) -> Request {
    Request::ResetProvider(ResetProviderRequest { id: id.to_owned() })
}

fn check(id: &str, model: &str) -> Request {
    Request::CheckProvider(CheckProviderRequest {
        id: id.to_owned(),
        model: model.to_owned(),
    })
}

fn order(function: WebFunction, ids: &[&str]) -> Request {
    Request::SetWebProviderOrder(SetWebProviderOrderRequest {
        function,
        ids: ids.iter().map(|&id| id.to_owned()).collect(),
    })
}

fn update_web(id: &str, api_key: Option<&str>, enabled: Option<bool>) -> Request {
    Request::UpdateWebProvider(UpdateWebProviderRequest {
        id: id.to_owned(),
        api_key: api_key.map(str::to_owned),
        enabled,
    })
}

#[tokio::test]
async fn a_provider_is_created_listed_updated_and_deleted() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;

    let created = call!(
        engine,
        CreateProvider(provider("https://api.example.com/v1/"))
    );
    let listed = call!(engine, ListProviders).providers;
    let updated = call!(
        engine,
        UpdateProvider(UpdateProviderRequest {
            name: Some(" Backup ".to_owned()),
            base_url: Some(" https://proxy.example.com/v1/ ".to_owned()),
            api_path: Some(" /v2/chat ".to_owned()),
            models_path: Some(" /v2/models ".to_owned()),
            enabled: Some(false),
            models: Some(vec![
                Model {
                    context_window: Some(u32::MAX.into()),
                    ..model("m2")
                },
                Model {
                    context_window: None,
                    ..model("m3")
                }
            ]),
            ..unchanged(&created.id)
        })
    );
    let deleted = engine.call(delete(&created.id)).await;
    let after = call!(engine, ListProviders).providers;

    let request = provider("https://api.example.com/v1");
    assert_eq!(
        created,
        Provider {
            id: created.id.clone(),
            source: ProviderSource::Custom,
            formats: vec![request.api_format],
            identifier: request.identifier,
            name: request.name,
            enabled: true,
            api_format: request.api_format,
            base_url: request.base_url,
            api_path: request.api_path,
            models_path: request.models_path,
            api_key: request.api_key,
            models: vec![
                request.models[0].clone(),
                Model {
                    name: "missing".to_owned(),
                    ..model("missing")
                }
            ],
            preset_modified: false,
        }
    );
    assert_eq!(listed.last(), Some(&created), "custom providers come last");
    assert_eq!(
        updated,
        Provider {
            name: "Backup".to_owned(),
            enabled: false,
            base_url: "https://proxy.example.com/v1".to_owned(),
            api_path: "/v2/chat".to_owned(),
            models_path: "/v2/models".to_owned(),
            models: vec![
                Model {
                    name: "m2".to_owned(),
                    context_window: Some(4_294_967_295),
                    ..model("m2")
                },
                Model {
                    name: "m3".to_owned(),
                    context_window: None,
                    ..model("m3")
                }
            ],
            ..created
        }
    );
    assert_eq!(deleted, Ok(Reply::DeleteProvider));
    assert_eq!(after, listed[..listed.len() - 1]);
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_provider_switches_only_between_its_own_formats() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let chat = call!(engine, ListProviders)
        .providers
        .into_iter()
        .find(|provider| provider.identifier == "deepseek")
        .ok_or("deepseek preset missing")?;
    assert_eq!(chat.formats.first(), Some(&chat.api_format));
    assert!(chat.formats.contains(&ApiFormat::AnthropicMessages));
    let switch = |api_format| UpdateProviderRequest {
        api_format: Some(api_format),
        ..unchanged(&chat.id)
    };

    let messages = call!(
        engine,
        UpdateProvider(UpdateProviderRequest {
            base_url: Some("https://messages.example.com".to_owned()),
            ..switch(ApiFormat::AnthropicMessages)
        })
    );
    let refused = engine
        .call(Request::UpdateProvider(switch(
            ApiFormat::GoogleGenerativeAi,
        )))
        .await;
    let listed = call!(engine, ListProviders).providers;
    let chat_again = call!(engine, UpdateProvider(switch(chat.api_format)));

    assert_eq!(messages.api_format, ApiFormat::AnthropicMessages);
    assert_eq!(messages.base_url, "https://messages.example.com");
    assert_eq!(messages.formats, chat.formats);
    assert_eq!(
        refused,
        Err(broken_fields(vec![(
            Field::ProviderApiFormat,
            FieldRule::OutOfRange
        )]))
    );
    assert!(
        listed.contains(&messages),
        "a refused switch changes nothing"
    );
    assert_eq!(chat_again.api_format, chat.api_format);
    assert_eq!(chat_again.base_url, chat.base_url);
    assert_eq!(chat_again.models, chat.models);
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn the_catalogs_describe_what_each_api_format_offers() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;

    let listed = call!(engine, ListProviders);

    assert!(
        listed.capability_catalog.iter().any(|item| {
            item.api_format == ApiFormat::GoogleGenerativeAi
                && item.key == "google_search"
                && item.surface == ParamSurface::Web
        }),
        "{:?}",
        listed.capability_catalog
    );
    assert!(
        listed.param_catalog.iter().any(|item| {
            item.api_format == ApiFormat::OpenAiChatCompletions
                && item.template.key == "reasoning_effort"
                && item.surface == ParamSurface::Pill
                && item.reasoning
        }),
        "{:?}",
        listed.param_catalog
    );
    assert!(
        listed
            .param_catalog
            .iter()
            .filter(|item| item.template.key == "temperature")
            .all(|item| !item.reasoning && item.step.is_some()),
        "sampling parameters are not reasoning parameters"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_predefined_provider_is_customized_and_reset_but_not_deleted()
-> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let base_url = vendor().await?;
    let preset = call!(engine, ListProviders)
        .providers
        .into_iter()
        .find(|provider| provider.identifier == "deepseek")
        .ok_or("deepseek preset missing")?;
    assert_eq!(preset.source, ProviderSource::Predefined);
    let id = preset.id.as_str();

    let without_key = engine
        .call(Request::UpdateProvider(UpdateProviderRequest {
            enabled: Some(true),
            ..unchanged(id)
        }))
        .await;
    assert_eq!(without_key, Err(rejected(FailureReason::ApiKeyRequired)));

    let updated = call!(
        engine,
        UpdateProvider(UpdateProviderRequest {
            api_key: Some("sk-1".to_owned()),
            enabled: Some(true),
            base_url: Some(base_url),
            models_path: Some("/models".to_owned()),
            ..unchanged(id)
        })
    );
    assert!(updated.enabled && updated.preset_modified, "{updated:?}");
    let fetched = call!(
        engine,
        FetchModels(FetchModelsRequest { id: id.to_owned() })
    );
    assert_eq!(fetched, ["m1", "m2"]);

    assert_eq!(
        engine.call(delete(id)).await,
        Err(rejected(FailureReason::ProviderNotFound))
    );
    assert_eq!(
        engine.call(reset(id)).await,
        Ok(Reply::ResetProvider(Provider {
            enabled: true,
            api_key: "sk-1".to_owned(),
            ..preset
        })),
        "a reset keeps the key and the enabled flag"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn parameters_are_stored_in_catalog_order_and_unknown_ones_are_internal_errors()
-> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let with_params = |identifier: &str, params: Vec<ParamSpec>| CreateProviderRequest {
        identifier: identifier.to_owned(),
        models: vec![
            model("m"),
            Model {
                params,
                ..model("m2")
            },
        ],
        ..provider("https://api.example.com/v1")
    };
    let temperature = ParamDomain::FloatRange {
        min: 0.0,
        max: 2.0,
        default_value: Some(0.7),
    };
    let max_tokens = ParamDomain::IntRange {
        min: Some(1),
        max: Some(65_536),
        default_value: Some(4096),
    };
    let stop = ParamDomain::StringList { max_items: 4 };

    let created = call!(
        engine,
        CreateProvider(with_params(
            "algebraic",
            vec![
                param("stop", stop.clone()),
                param("temperature", temperature.clone()),
                param("max_completion_tokens", max_tokens.clone()),
                param("reasoning_effort", choice(&["high", "low"], None)),
                param("stream", flag(true)),
            ],
        ))
    );
    let stored = &created.models[1].params;
    assert_eq!(
        stored.first(),
        Some(&param("reasoning_effort", choice(&["low", "high"], None))),
        "parameters and choices follow the catalog"
    );
    for expected in [
        param("stop", stop),
        param("temperature", temperature),
        param("max_completion_tokens", max_tokens),
        param("stream", flag(true)),
    ] {
        assert!(stored.contains(&expected), "{expected:?} in {stored:?}");
    }

    for spec in [
        param("thinking_level", choice(&["HIGH"], None)),
        param("temperature", flag(true)),
    ] {
        let detail = format!("invalid model parameter `{}`", spec.key);
        let request = Request::CreateProvider(with_params("bad", vec![spec]));
        assert_internal(&engine.call(request).await, &detail);
    }
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn a_provider_input_reports_every_violation_in_one_failure() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let window = |id: &str, context_window: i64| Model {
        context_window: Some(context_window),
        ..model(id)
    };
    let inverted = ParamDomain::FloatRange {
        min: 2.0,
        max: 1.0,
        default_value: None,
    };
    let models = vec![
        model(" "),
        window("m1", 0),
        window("m1", -1),
        Model {
            params: vec![param("temperature", inverted)],
            ..window("m2", 4_294_967_296)
        },
        window("m3", i64::MIN),
        Model {
            context_window: None,
            ..model("m4")
        },
    ];
    let row_violations = vec![
        (Field::ModelId { model_index: 0 }, FieldRule::Required),
        (
            Field::ModelContextWindow { model_index: 1 },
            FieldRule::OutOfRange,
        ),
        (Field::ModelId { model_index: 2 }, FieldRule::Taken),
        (
            Field::ModelContextWindow { model_index: 2 },
            FieldRule::OutOfRange,
        ),
        (
            Field::ModelContextWindow { model_index: 3 },
            FieldRule::OutOfRange,
        ),
        (
            Field::ModelParam {
                model_index: 3,
                param_key: "temperature".to_owned(),
            },
            FieldRule::OutOfRange,
        ),
        (
            Field::ModelContextWindow { model_index: 4 },
            FieldRule::OutOfRange,
        ),
    ];

    let created = engine
        .call(Request::CreateProvider(CreateProviderRequest {
            identifier: " ".to_owned(),
            models: models.clone(),
            ..provider(" ")
        }))
        .await;
    let mut violations = vec![
        (Field::ProviderIdentifier, FieldRule::Required),
        (Field::ProviderBaseUrl, FieldRule::Required),
    ];
    violations.extend(row_violations.clone());
    assert_eq!(created, Err(broken_fields(violations)));

    let stored = call!(
        engine,
        CreateProvider(provider("https://api.example.com/v1"))
    );
    let updated = engine
        .call(Request::UpdateProvider(UpdateProviderRequest {
            base_url: Some("ftp://api.example.com".to_owned()),
            models: Some(models),
            ..unchanged(&stored.id)
        }))
        .await;
    let mut violations = vec![(Field::ProviderBaseUrl, FieldRule::Malformed)];
    violations.extend(row_violations);
    assert_eq!(updated, Err(broken_fields(violations)));
    assert_eq!(
        call!(engine, ListProviders).providers.last(),
        Some(&stored),
        "a rejected update changes nothing"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn web_providers_are_enabled_and_reordered() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let listed = call!(engine, ListWebProviders);
    let [native, exa, deepseek] = listed.as_slice() else {
        panic!("{listed:?}");
    };
    let kinds: Vec<_> = listed.iter().map(|provider| provider.kind).collect();
    assert_eq!(
        kinds,
        [
            WebProviderKind::Native,
            WebProviderKind::Exa,
            WebProviderKind::DeepSeek
        ]
    );

    assert_eq!(
        engine.call(update_web(&exa.id, None, Some(true))).await,
        Err(rejected(FailureReason::ApiKeyRequired))
    );
    assert_eq!(
        engine
            .call(update_web(&exa.id, Some("sk-exa"), Some(true)))
            .await,
        Ok(Reply::UpdateWebProvider(WebProvider {
            enabled: true,
            api_key: "sk-exa".to_owned(),
            ..exa.clone()
        }))
    );
    let searched = engine
        .call(order(WebFunction::Search, &[&deepseek.id, &exa.id]))
        .await;
    assert!(
        matches!(&searched, Ok(Reply::SetWebProviderOrder(providers))
            if providers.iter().map(|p| p.search_rank).eq([0, 1, 0])),
        "{searched:?}"
    );
    let fetched = engine
        .call(order(
            WebFunction::Fetch,
            &[&deepseek.id, &exa.id, &native.id],
        ))
        .await;
    assert!(
        matches!(&fetched, Ok(Reply::SetWebProviderOrder(providers))
            if providers.iter().map(|p| p.fetch_rank).eq([2, 1, 0])),
        "{fetched:?}"
    );
    let cleared = engine.call(update_web(&exa.id, Some(""), None)).await;
    assert!(
        matches!(&cleared, Ok(Reply::UpdateWebProvider(exa)) if !exa.enabled),
        "clearing the key disables the provider: {cleared:?}"
    );
    assert_internal(
        &engine
            .call(order(WebFunction::Search, &["not-a-uuid"]))
            .await,
        "invalid id `not-a-uuid`",
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn every_api_format_keeps_its_models() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    for api_format in [
        ApiFormat::OpenAiChatCompletions,
        ApiFormat::OpenAiResponses,
        ApiFormat::AnthropicMessages,
        ApiFormat::GoogleGenerativeAi,
    ] {
        let created = call!(
            engine,
            CreateProvider(CreateProviderRequest {
                identifier: api_format.as_str().to_owned(),
                api_format,
                models: vec![Model {
                    capabilities: ModelCapabilities {
                        tools: true,
                        ..ModelCapabilities::default()
                    },
                    ..model("m")
                }],
                ..provider("https://api.example.com")
            })
        );
        assert_eq!(created.api_format, api_format);
        assert!(created.models[0].capabilities.tools, "{created:?}");
    }
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn rejected_provider_calls_carry_their_failures() -> Result<(), Box<dyn Error>> {
    let (dir, engine) = open_engine().await?;
    let base_url = vendor().await?;
    let created = call!(engine, CreateProvider(provider(&base_url)));
    let id = created.id.as_str();

    let no_provider = || rejected(FailureReason::ProviderNotFound);
    for (request, expected) in [
        (
            Request::CreateProvider(provider(&base_url)),
            broken_fields(vec![(Field::ProviderIdentifier, FieldRule::Taken)]),
        ),
        (reset(UNKNOWN), no_provider()),
        (delete(UNKNOWN), no_provider()),
        (
            Request::UpdateProvider(UpdateProviderRequest {
                models: Some(Vec::new()),
                ..unchanged(UNKNOWN)
            }),
            no_provider(),
        ),
        (
            check(UNKNOWN, " "),
            broken_fields(vec![(Field::Model, FieldRule::Required)]),
        ),
        (
            check(id, "unlisted"),
            rejected(FailureReason::ModelNotFound),
        ),
    ] {
        let answer = engine.call(request.clone()).await;
        assert_eq!(answer, Err(expected), "answer to {request:?}");
    }
    assert_eq!(
        engine.call(check(id, " m1 ")).await,
        Ok(Reply::CheckProvider)
    );
    let missing = engine.call(check(id, "missing")).await;
    assert!(
        matches!(&missing, Err(failure)
            if failure.reason == FailureReason::EndpointMismatch
                && failure.detail.contains("model not found")),
        "a failed check returns the failure the adapter classified: {missing:?}"
    );

    fs::create_dir(dir.0.join("providers.json.tmp"))?;
    let unwritten = engine
        .call(Request::UpdateProvider(UpdateProviderRequest {
            name: Some("Renamed".to_owned()),
            ..unchanged(id)
        }))
        .await;
    assert_internal(&unwritten, "store: ");
    engine.close().await;
    Ok(())
}
