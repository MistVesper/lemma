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
    AddProviderEndpointRequest, CheckProviderRequest, CreateProviderRequest, DeleteProviderRequest,
    FetchModelsRequest, Model, ModelChoice, Provider, ProviderEndpoint,
    RemoveProviderEndpointRequest, Reply, Request, ResetProviderRequest, SetDefaultModelRequest,
    SetWebProviderOrderRequest, UpdateProviderEndpointRequest, UpdateProviderRequest,
    UpdateWebProviderRequest, WebFunction, WebProvider, WebProviderKind,
};
use lemma_core::{
    ApiFormat, FailureReason, Field, FieldRule, ModelCapabilities, ParamDomain, ParamSpec,
    ParamSurface,
};
use serde_json::json;

const UNKNOWN: &str = "unknown";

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
        id: "main".to_owned(),
        name: "Main".to_owned(),
        api_format: ApiFormat::OpenAiChatCompletions,
        base_url: base_url.to_owned(),
        api_key: "sk-1".to_owned(),
        api_path: "/chat/completions".to_owned(),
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

fn unchanged(endpoint_id: &str) -> UpdateProviderEndpointRequest {
    UpdateProviderEndpointRequest {
        endpoint_id: endpoint_id.to_owned(),
        base_url: None,
        api_key: None,
        enabled: None,
        api_path: None,
        models: None,
    }
}

fn rename(id: &str, name: &str) -> Request {
    Request::UpdateProvider(UpdateProviderRequest {
        id: id.to_owned(),
        name: name.to_owned(),
    })
}

fn add_endpoint(provider_id: &str, api_format: ApiFormat) -> Request {
    Request::AddProviderEndpoint(AddProviderEndpointRequest {
        provider_id: provider_id.to_owned(),
        api_format,
        base_url: "https://api.example.com".to_owned(),
    })
}

fn remove_endpoint(endpoint_id: &str) -> Request {
    Request::RemoveProviderEndpoint(RemoveProviderEndpointRequest {
        endpoint_id: endpoint_id.to_owned(),
    })
}

fn delete(id: &str) -> Request {
    Request::DeleteProvider(DeleteProviderRequest { id: id.to_owned() })
}

fn reset(id: &str) -> Request {
    Request::ResetProvider(ResetProviderRequest { id: id.to_owned() })
}

fn check(endpoint_id: &str, model: &str) -> Request {
    Request::CheckProvider(CheckProviderRequest {
        endpoint_id: endpoint_id.to_owned(),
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
    let endpoint = &created.endpoints[0];
    let updated = call!(
        engine,
        UpdateProviderEndpoint(UpdateProviderEndpointRequest {
            base_url: Some(" https://proxy.example.com/v1/ ".to_owned()),
            api_path: Some(" /v2/chat ".to_owned()),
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
            ..unchanged(&endpoint.id)
        })
    );
    let renamed = engine.call(rename(&created.id, " Backup ")).await;
    let deleted = engine.call(delete(&created.id)).await;
    let after = call!(engine, ListProviders).providers;

    let request = provider("https://api.example.com/v1");
    assert_eq!(
        created,
        Provider {
            id: "main".to_owned(),
            name: request.name,
            builtin: false,
            resettable: false,
            endpoints: vec![ProviderEndpoint {
                id: "main:openai-chat-completions".to_owned(),
                api_format: request.api_format,
                enabled: true,
                base_url: request.base_url,
                api_path: request.api_path,
                api_key: request.api_key,
                models: vec![
                    request.models[0].clone(),
                    Model {
                        name: "missing".to_owned(),
                        ..model("missing")
                    }
                ],
            }],
        }
    );
    assert_eq!(listed.last(), Some(&created), "custom providers come last");
    assert_eq!(
        updated,
        Provider {
            endpoints: vec![ProviderEndpoint {
                enabled: false,
                base_url: "https://proxy.example.com/v1".to_owned(),
                api_path: "/v2/chat".to_owned(),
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
                ..endpoint.clone()
            }],
            ..created
        }
    );
    assert_eq!(
        renamed,
        Ok(Reply::UpdateProvider(Provider {
            name: "Backup".to_owned(),
            ..updated
        }))
    );
    assert_eq!(deleted, Ok(Reply::DeleteProvider));
    assert_eq!(after, listed[..listed.len() - 1]);
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn endpoints_are_added_to_and_removed_from_custom_providers() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let created = call!(engine, CreateProvider(provider("https://api.example.com")));

    let added = engine
        .call(add_endpoint("main", ApiFormat::OpenAiResponses))
        .await;
    let Ok(Reply::AddProviderEndpoint(added)) = added else {
        panic!("{added:?}");
    };
    assert_eq!(
        added.endpoints,
        [
            ProviderEndpoint {
                id: "main:openai-responses".to_owned(),
                api_format: ApiFormat::OpenAiResponses,
                enabled: false,
                base_url: "https://api.example.com".to_owned(),
                api_path: String::new(),
                api_key: String::new(),
                models: Vec::new(),
            },
            created.endpoints[0].clone(),
        ]
    );
    assert_internal(
        &engine
            .call(add_endpoint("main", ApiFormat::OpenAiResponses))
            .await,
        "provider endpoint exists",
    );
    assert_eq!(
        engine.call(remove_endpoint("main:openai-responses")).await,
        Ok(Reply::RemoveProviderEndpoint(created))
    );
    assert_internal(
        &engine
            .call(remove_endpoint("main:openai-chat-completions"))
            .await,
        "last provider endpoint",
    );
    for request in [
        add_endpoint("glm", ApiFormat::AnthropicMessages),
        remove_endpoint("deepseek:anthropic-messages"),
        remove_endpoint("main:openai-responses"),
    ] {
        assert_eq!(
            engine.call(request.clone()).await,
            Err(rejected(FailureReason::ProviderNotFound)),
            "{request:?}"
        );
    }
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
async fn a_built_in_provider_is_customized_and_reset_but_not_deleted() -> Result<(), Box<dyn Error>>
{
    let (_dir, engine) = open_engine().await?;
    let base_url = vendor().await?;
    let preset = call!(engine, ListProviders)
        .providers
        .into_iter()
        .find(|provider| provider.id == "deepseek")
        .ok_or("deepseek preset missing")?;
    assert!(preset.builtin && !preset.resettable, "{preset:?}");
    let endpoint_id = preset.endpoints[0].id.as_str();

    let without_key = engine
        .call(Request::UpdateProviderEndpoint(
            UpdateProviderEndpointRequest {
                enabled: Some(true),
                ..unchanged(endpoint_id)
            },
        ))
        .await;
    assert_eq!(without_key, Err(rejected(FailureReason::ApiKeyRequired)));

    let updated = call!(
        engine,
        UpdateProviderEndpoint(UpdateProviderEndpointRequest {
            api_key: Some("sk-1".to_owned()),
            enabled: Some(true),
            base_url: Some(base_url),
            ..unchanged(endpoint_id)
        })
    );
    assert!(
        updated.endpoints[0].enabled && updated.resettable,
        "{updated:?}"
    );
    assert_eq!(
        updated.endpoints[1..],
        preset.endpoints[1..],
        "the other endpoints are left alone"
    );
    let fetched = call!(
        engine,
        FetchModels(FetchModelsRequest {
            endpoint_id: endpoint_id.to_owned()
        })
    );
    assert_eq!(fetched, ["m1", "m2"]);

    assert_eq!(
        engine.call(delete("deepseek")).await,
        Err(rejected(FailureReason::ProviderNotFound))
    );
    assert_eq!(
        engine.call(reset("deepseek")).await,
        Ok(Reply::ResetProvider(preset)),
        "a reset removes the settings and the key"
    );
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn parameters_are_stored_in_catalog_order_and_unknown_ones_are_internal_errors()
-> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let with_params = |id: &str, params: Vec<ParamSpec>| CreateProviderRequest {
        id: id.to_owned(),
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
    let stored = &created.endpoints[0].models[1].params;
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
            id: " ".to_owned(),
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
        .call(Request::UpdateProviderEndpoint(
            UpdateProviderEndpointRequest {
                base_url: Some("ftp://api.example.com".to_owned()),
                models: Some(models),
                ..unchanged(&stored.endpoints[0].id)
            },
        ))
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
    for request in [
        order(WebFunction::Search, &["bing", &exa.id]),
        update_web("bing", None, None),
    ] {
        assert_eq!(
            engine.call(request.clone()).await,
            Err(rejected(FailureReason::ProviderNotFound)),
            "{request:?}"
        );
    }
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn every_api_format_keeps_its_models() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    for api_format in ApiFormat::ALL {
        let created = call!(
            engine,
            CreateProvider(CreateProviderRequest {
                id: api_format.as_str().to_owned(),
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
        let [endpoint] = created.endpoints.as_slice() else {
            panic!("{created:?}");
        };
        assert_eq!(endpoint.api_format, api_format);
        assert!(endpoint.models[0].capabilities.tools, "{endpoint:?}");
    }
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn rejected_provider_calls_carry_their_failures() -> Result<(), Box<dyn Error>> {
    let (dir, engine) = open_engine().await?;
    let base_url = vendor().await?;
    let created = call!(engine, CreateProvider(provider(&base_url)));
    let endpoint_id = created.endpoints[0].id.as_str();

    let no_provider = || rejected(FailureReason::ProviderNotFound);
    for (request, expected) in [
        (
            Request::CreateProvider(provider(&base_url)),
            broken_fields(vec![(Field::ProviderIdentifier, FieldRule::Taken)]),
        ),
        (reset(UNKNOWN), no_provider()),
        (delete(UNKNOWN), no_provider()),
        (
            Request::UpdateProviderEndpoint(UpdateProviderEndpointRequest {
                models: Some(Vec::new()),
                ..unchanged(UNKNOWN)
            }),
            no_provider(),
        ),
        (rename(UNKNOWN, "x"), no_provider()),
        (
            add_endpoint(UNKNOWN, ApiFormat::OpenAiResponses),
            no_provider(),
        ),
        (check("main", "m1"), no_provider()),
        (
            check(UNKNOWN, " "),
            broken_fields(vec![(Field::Model, FieldRule::Required)]),
        ),
        (
            check(endpoint_id, "unlisted"),
            rejected(FailureReason::ModelNotFound),
        ),
    ] {
        let answer = engine.call(request.clone()).await;
        assert_eq!(answer, Err(expected), "answer to {request:?}");
    }
    assert_eq!(
        engine.call(check(endpoint_id, " m1 ")).await,
        Ok(Reply::CheckProvider)
    );
    let missing = engine.call(check(endpoint_id, "missing")).await;
    assert!(
        matches!(&missing, Err(failure)
            if failure.reason == FailureReason::EndpointMismatch
                && failure.detail.contains("model not found")),
        "a failed check returns the failure the adapter classified: {missing:?}"
    );

    fs::create_dir(dir.0.join("providers.json.tmp"))?;
    let unwritten = engine.call(rename("main", "Renamed")).await;
    assert_internal(&unwritten, "store: ");
    engine.close().await;
    Ok(())
}

#[tokio::test]
async fn default_model_round_trips_and_validates_through_engine() -> Result<(), Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    assert_eq!(call!(engine, ListProviders).default_model, None);

    let created = call!(engine, CreateProvider(provider("https://api.example.com")));
    let endpoint_id = created.endpoints[0].id.clone();
    let target = ModelChoice {
        endpoint_id: endpoint_id.clone(),
        model: "m1".to_owned(),
    };

    assert_eq!(
        engine
            .call(Request::SetDefaultModel(SetDefaultModelRequest {
                model: Some(target.clone()),
            }))
            .await,
        Ok(Reply::SetDefaultModel)
    );
    assert_eq!(call!(engine, ListProviders).default_model, Some(target));

    assert_eq!(
        engine
            .call(Request::SetDefaultModel(SetDefaultModelRequest {
                model: None,
            }))
            .await,
        Ok(Reply::SetDefaultModel)
    );
    assert_eq!(call!(engine, ListProviders).default_model, None);

    for (model, expected) in [
        (
            ModelChoice {
                endpoint_id: endpoint_id.clone(),
                model: " ".to_owned(),
            },
            broken_fields(vec![(Field::Model, FieldRule::Required)]),
        ),
        (
            ModelChoice {
                endpoint_id: "unknown:openai-chat-completions".to_owned(),
                model: "m1".to_owned(),
            },
            rejected(FailureReason::ProviderNotFound),
        ),
        (
            ModelChoice {
                endpoint_id,
                model: "unlisted".to_owned(),
            },
            rejected(FailureReason::ModelNotFound),
        ),
    ] {
        assert_eq!(
            engine
                .call(Request::SetDefaultModel(SetDefaultModelRequest {
                    model: Some(model),
                }))
                .await,
            Err(expected)
        );
    }
    engine.close().await;
    Ok(())
}
