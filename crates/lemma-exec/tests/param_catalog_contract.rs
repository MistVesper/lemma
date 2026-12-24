//! Every parameter catalog entry reaches its adapter's request URL or body, so
//! a key added to the catalog fails here until the adapter for its format sends it.

mod common;

use std::collections::HashMap;
use std::error::Error;

use lemma_core::{
    ApiFormat, ModelCapabilities, ModelRequest, PARAM_CATALOG, ParamCatalogEntry, ParamKey,
    ParamSpec, ParamValue, TemplateDomain, ToolSpec, TurnParams, WebSearchMode,
    resolve_turn_params,
};
use serde_json::{Value, json};

use crate::common::{ScriptedTransport, collect, endpoint, user};

#[tokio::test]
async fn every_catalog_parameter_changes_the_request() -> Result<(), Box<dyn Error>> {
    let mut ignored = Vec::new();
    for entry in PARAM_CATALOG {
        let prerequisites = prerequisites(entry.api_format, entry.key);
        let baseline = sent_request(entry, &prerequisites, None).await?;
        let mut reached = false;
        for value in candidate_values(entry.template) {
            reached |= sent_request(entry, &prerequisites, Some(value)).await? != baseline;
        }
        if !reached {
            ignored.push((entry.api_format, entry.key));
        }
    }
    assert!(
        ignored.is_empty(),
        "catalog parameters missing from their requests: {ignored:?}"
    );
    Ok(())
}

fn prerequisites(api_format: ApiFormat, key: ParamKey) -> Vec<(ParamKey, ParamValue)> {
    match (api_format, key) {
        (_, ParamKey::PromptCacheMode | ParamKey::PromptCacheTtl) => {
            vec![(ParamKey::PromptCache, ParamValue::Bool(true))]
        }
        (_, ParamKey::CacheControlTtl) => vec![(ParamKey::CacheControl, ParamValue::Bool(true))],
        (ApiFormat::AnthropicMessages, ParamKey::ThinkingBudgetTokens) => {
            vec![(ParamKey::Thinking, ParamValue::Str("enabled".to_owned()))]
        }
        _ => Vec::new(),
    }
}

fn candidate_values(template: TemplateDomain) -> Vec<ParamValue> {
    match template {
        TemplateDomain::Bool(_) => vec![ParamValue::Bool(true), ParamValue::Bool(false)],
        TemplateDomain::IntRange { min, max, .. } => {
            let low = min.unwrap_or(1);
            vec![
                ParamValue::Int(low),
                ParamValue::Int(max.unwrap_or(low + 1)),
            ]
        }
        TemplateDomain::FloatRange { min, max, .. } => {
            vec![ParamValue::Float(min), ParamValue::Float(max)]
        }
        TemplateDomain::Enum { values, .. } => values
            .iter()
            .map(|value| ParamValue::Str((*value).to_owned()))
            .collect(),
        TemplateDomain::StringList(_) => vec![ParamValue::Strings(vec!["END".to_owned()])],
    }
}

async fn sent_request(
    entry: &ParamCatalogEntry,
    prerequisites: &[(ParamKey, ParamValue)],
    value: Option<ParamValue>,
) -> Result<(String, Value), Box<dyn Error>> {
    let mut specs = vec![entry.template.to_param_spec(entry.key)];
    let mut params = HashMap::new();
    for (key, prerequisite) in prerequisites {
        specs.push(catalog_spec(entry.api_format, *key)?);
        params.insert(key.as_str().to_owned(), prerequisite.clone());
    }
    if let Some(value) = value {
        params.insert(entry.key.as_str().to_owned(), value);
    }
    let plan = resolve_turn_params(
        entry.api_format,
        ModelCapabilities {
            tools: true,
            ..Default::default()
        },
        &specs,
        &TurnParams::Explicit(params),
        WebSearchMode::Builtin,
    );
    let request = ModelRequest {
        model: "m".to_owned(),
        messages: vec![user("Hi")],
        tools: vec![ToolSpec {
            name: "read_file".to_owned(),
            description: "Read file".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        capabilities: plan.capabilities,
        wire: plan.step_params.for_step(0),
        ..Default::default()
    };
    let transport = ScriptedTransport::default();
    let _events = collect(&transport, endpoint(entry.api_format), request).await;
    transport
        .sent()
        .into_iter()
        .find_map(|sent| Some((sent.url, sent.body?)))
        .ok_or_else(|| format!("{:?} sent no request body", entry.api_format).into())
}

fn catalog_spec(api_format: ApiFormat, key: ParamKey) -> Result<ParamSpec, Box<dyn Error>> {
    PARAM_CATALOG
        .iter()
        .find(|entry| entry.api_format == api_format && entry.key == key)
        .map(|entry| entry.template.to_param_spec(key))
        .ok_or_else(|| format!("{api_format:?} catalogs no {key:?}").into())
}
