use std::fmt::Debug;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::adapter::http_transport::HttpTransport;
use crate::adapter::web::web_api::WebApi;
use crate::model::ToolSpec;
use crate::tool::{BoxToolFuture, ToolError, WebFetchBackend, WebSearchBackend};

#[derive(Debug, Clone)]
pub struct ExaWebBackend<T>(WebApi<T>);

impl<T: HttpTransport> ExaWebBackend<T> {
    pub fn new(base_url: String, api_key: String, transport: T) -> Self {
        Self(WebApi::new(base_url, ("x-api-key".to_owned(), api_key), transport))
    }
}

impl<T: HttpTransport + Debug> WebSearchBackend for ExaWebBackend<T> {
    fn name(&self) -> &'static str {
        "exa"
    }

    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "web_search".to_owned(),
            description: "Searches the web with Exa and returns titles, URLs, dates, and highlights.".to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Required nonempty search query."},
                    "numResults": {"type": "integer", "minimum": 1, "maximum": 100, "description": "Optional result count from 1 to 100; defaults to 10 when omitted."},
                    "type": {"type": "string", "enum": ["auto", "lite", "deep-lite", "deep"], "description": "Optional search mode: auto (default), lite, deep-lite, or deep."},
                    "includeDomains": {"type": "array", "items": {"type": "string"}, "description": "Optional domains to include; all domains are eligible by default."},
                    "excludeDomains": {"type": "array", "items": {"type": "string"}, "description": "Optional domains to exclude; none are excluded by default."},
                    "startPublishedDate": {"type": "string", "description": "Optional inclusive ISO 8601 publication-date lower bound; no lower bound by default."},
                    "endPublishedDate": {"type": "string", "description": "Optional inclusive ISO 8601 publication-date upper bound; no upper bound by default."},
                    "contents": {
                        "type": "object",
                        "description": "Optional content settings; defaults to highlights enabled when omitted.",
                        "properties": {
                            "highlights": {
                                "oneOf": [{"type": "boolean"}, {"type": "object", "properties": {"query": {"type": "string", "description": "Optional highlight-ranking query; Exa's default applies when omitted."}}}],
                                "description": "Boolean or query object controlling highlights; enabled by default when contents is omitted."
                            }
                        }
                    }
                },
                "required": ["query"]
            }),
        }
    }

    fn search<'exec>(&'exec self, args: Value) -> BoxToolFuture<'exec> {
        Box::pin(async move {
            let mut body = if let Value::Object(map) = args { map } else { Map::new() };
            body.entry("type").or_insert_with(|| json!("auto"));
            body.entry("contents").or_insert_with(|| json!({"highlights": true}));
            let response: ExaSearchResponse = self.0.post("/search", Value::Object(body), "Exa search").await?;
            let results: Vec<Value> = response
                .results
                .into_iter()
                .map(|result| {
                    json!({
                        "title": result.title.unwrap_or_default(),
                        "url": result.url,
                        "date": result.published_date,
                        "text": result.highlights.join("\n"),
                    })
                })
                .collect();
            Ok(json!({"provider": "exa", "results": results}))
        })
    }

    fn fallback_args(&self, args: &Value) -> Value {
        let mut translated = Map::new();
        translated.insert("query".to_owned(), args.get("query").cloned().unwrap_or(Value::Null));
        if let Some(count) = args.get("count") {
            translated.insert("numResults".to_owned(), count.clone());
        }
        Value::Object(translated)
    }
}

impl<T: HttpTransport + Debug> WebFetchBackend for ExaWebBackend<T> {
    fn name(&self) -> &'static str {
        "exa"
    }

    /// Fails on the first non-success status, a missing result, or empty text.
    fn fetch<'exec>(&'exec self, url: String) -> BoxToolFuture<'exec> {
        Box::pin(async move {
            let body = json!({"ids": [url], "text": {}});
            let response: ExaFetchResponse = self.0.post("/contents", body, "Exa fetch").await?;
            if let Some(status) = response.statuses.into_iter().find(|status| status.status != "success") {
                let error = status.error.unwrap_or_else(|| json!(status.status));
                return Err(ToolError::Execution(format!("Exa fetch failed: {error}")));
            }
            let result = response
                .results
                .into_iter()
                .next()
                .ok_or_else(|| ToolError::Execution("Exa fetch returned no result".to_owned()))?;
            let content = result
                .text
                .filter(|text| !text.is_empty())
                .ok_or_else(|| ToolError::Execution("Exa fetch returned empty content".to_owned()))?;
            Ok(json!({
                "provider": "exa",
                "url": result.url.unwrap_or(url),
                "title": result.title.unwrap_or_default(),
                "content": content,
            }))
        })
    }
}

#[derive(Deserialize)]
struct ExaSearchResponse {
    results: Vec<ExaSearchResult>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExaSearchResult {
    title: Option<String>,
    url: String,
    published_date: Option<String>,
    #[serde(default)]
    highlights: Vec<String>,
}

#[derive(Deserialize)]
struct ExaFetchResponse {
    results: Vec<ExaFetchResult>,
    #[serde(default)]
    statuses: Vec<ExaStatus>,
}

#[derive(Deserialize)]
struct ExaFetchResult {
    title: Option<String>,
    url: Option<String>,
    text: Option<String>,
}

#[derive(Deserialize)]
struct ExaStatus {
    status: String,
    error: Option<Value>,
}
