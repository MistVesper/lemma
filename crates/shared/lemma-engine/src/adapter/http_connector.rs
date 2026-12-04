use serde::Deserialize;
use serde_json::Value;

use crate::adapter::http_transport::HttpTransport;
use crate::adapter::sse::{self, SseParser};
use crate::adapter::{anthropic, gemini, openai};
use crate::model::{Adapter, ApiFormat, BoxEventStream, Connector, Endpoint, ModelError, ModelRequest};

/// Binds endpoints to the adapter for their API format, all sending HTTP through one transport.
#[derive(Debug, Clone)]
pub struct HttpConnector<T> {
    transport: T,
}

impl<T: HttpTransport> HttpConnector<T> {
    pub fn new(transport: T) -> Self {
        Self { transport }
    }
}

#[derive(Debug)]
pub struct ModelAdapter<T> {
    transport: T,
    endpoint: Endpoint,
}

impl<T: HttpTransport> Connector for HttpConnector<T> {
    type Adapter = ModelAdapter<T>;

    fn connect(&self, endpoint: Endpoint) -> ModelAdapter<T> {
        ModelAdapter { transport: self.transport.clone(), endpoint }
    }

    async fn list_models(&self, endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        let path = match (endpoint.models_path.as_str(), endpoint.api_format) {
            ("", ApiFormat::OpenAiCompatible) => "/models",
            ("", ApiFormat::Anthropic) => "/v1/models",
            ("", ApiFormat::Gemini) => "/v1beta/models",
            (path, _) => path,
        };
        let url = format!("{}{path}", base_url(&endpoint));
        let body = self.transport.get_json(url, credential_headers(&endpoint)).await?;
        let bad_list = |e: serde_json::Error| ModelError::new(format!("bad model list: {e}"));
        Ok(match endpoint.api_format {
            ApiFormat::Gemini => {
                let list: GeminiModelList = serde_json::from_value(body).map_err(bad_list)?;
                let id = |m: NameOnly| m.name.strip_prefix("models/").map(str::to_owned).unwrap_or(m.name);
                list.models.into_iter().map(id).collect()
            }
            ApiFormat::OpenAiCompatible | ApiFormat::Anthropic => {
                let list: ModelList = serde_json::from_value(body).map_err(bad_list)?;
                list.data.into_iter().map(|m| m.id).collect()
            }
        })
    }
}

impl<T: HttpTransport> Adapter for ModelAdapter<T> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let (body, parser): (Value, Box<dyn SseParser>) = match self.endpoint.api_format {
            ApiFormat::OpenAiCompatible => (openai::body(&req), Box::<openai::Parser>::default()),
            ApiFormat::Anthropic => (anthropic::body(&req), Box::<anthropic::Parser>::default()),
            ApiFormat::Gemini => (gemini::body(&req), Box::<gemini::Parser>::default()),
        };
        let url = stream_url(&self.endpoint, &req.model);
        let bytes = self.transport.post_stream(url, credential_headers(&self.endpoint), body).await?;
        Ok(sse::events_from_sse(bytes, parser))
    }
}

fn stream_url(endpoint: &Endpoint, model: &str) -> String {
    let path = match (endpoint.api_path.as_str(), endpoint.api_format) {
        ("", ApiFormat::OpenAiCompatible) => "/chat/completions",
        ("", ApiFormat::Anthropic) => "/v1/messages",
        ("", ApiFormat::Gemini) => "/v1beta/models/{model}:streamGenerateContent?alt=sse",
        (path, _) => path,
    };
    match endpoint.api_format {
        ApiFormat::Gemini => format!("{}{}", base_url(endpoint), path.replace("{model}", model)),
        ApiFormat::OpenAiCompatible | ApiFormat::Anthropic => format!("{}{path}", base_url(endpoint)),
    }
}

fn base_url(endpoint: &Endpoint) -> &str {
    if !endpoint.base_url.is_empty() {
        return endpoint.base_url.trim_end_matches('/');
    }
    match endpoint.api_format {
        ApiFormat::OpenAiCompatible => "https://api.openai.com/v1",
        ApiFormat::Anthropic => "https://api.anthropic.com",
        ApiFormat::Gemini => "https://generativelanguage.googleapis.com",
    }
}

fn credential_headers(endpoint: &Endpoint) -> Vec<(String, String)> {
    let key = &endpoint.api_key;
    let mut headers = Vec::new();
    if endpoint.api_format == ApiFormat::Anthropic {
        headers.push(("anthropic-version".to_owned(), "2023-06-01".to_owned()));
    }
    if !key.is_empty() {
        headers.push(match endpoint.api_format {
            ApiFormat::OpenAiCompatible => ("authorization".to_owned(), format!("Bearer {key}")),
            ApiFormat::Anthropic => ("x-api-key".to_owned(), key.clone()),
            ApiFormat::Gemini => ("x-goog-api-key".to_owned(), key.clone()),
        });
    }
    headers
}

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
