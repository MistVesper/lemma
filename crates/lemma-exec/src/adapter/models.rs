use lemma_core::{ApiFormat, Endpoint, ModelError};
use serde::Deserialize;

use crate::adapter::connection;
use crate::adapter::error;
use crate::adapter::http_transport::HttpTransport;
use crate::adapter::upstream_request;

#[derive(Deserialize)]
struct ModelList {
    data: Vec<IdOnly>,
}

#[derive(Deserialize)]
struct IdOnly {
    id: String,
}

#[derive(Deserialize)]
struct GeminiModelList {
    models: Vec<NameOnly>,
}

#[derive(Deserialize)]
struct NameOnly {
    name: String,
}

pub(crate) async fn list_models<T: HttpTransport>(
    transport: &T,
    endpoint: Endpoint,
) -> Result<Vec<String>, ModelError> {
    let default_path = match endpoint.api_format {
        ApiFormat::OpenAiChatCompletions | ApiFormat::OpenAiResponses => "/models",
        ApiFormat::AnthropicMessages => "/v1/models",
        ApiFormat::GoogleGenerativeAi => "/v1beta/models",
    };
    let path = if endpoint.models_path.is_empty() {
        default_path
    } else {
        &endpoint.models_path
    };
    let url = format!("{}{}", connection::base_url(&endpoint), path);
    let headers = connection::credential_headers(&endpoint);
    let body = upstream_request::get_json(transport, &endpoint, url, headers).await?;
    let bad_body = |e: serde_json::Error| error::endpoint_mismatch(format!("bad model list: {e}"));
    match endpoint.api_format {
        ApiFormat::GoogleGenerativeAi => {
            let list: GeminiModelList = serde_json::from_value(body).map_err(bad_body)?;
            Ok(list
                .models
                .into_iter()
                .map(|m| match m.name.strip_prefix("models/") {
                    Some(id) => id.to_string(),
                    None => m.name,
                })
                .collect())
        }
        ApiFormat::OpenAiChatCompletions
        | ApiFormat::OpenAiResponses
        | ApiFormat::AnthropicMessages => {
            let list: ModelList = serde_json::from_value(body).map_err(bad_body)?;
            Ok(list.data.into_iter().map(|m| m.id).collect())
        }
    }
}
