use std::fmt::Debug;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::adapter::http_transport::HttpTransport;
use crate::adapter::web::web_api::WebApi;
use crate::model::ToolSpec;
use crate::tool::{BoxToolFuture, WebFetchBackend, WebSearchBackend};

#[derive(Debug, Clone)]
pub struct DeepSeekWebBackend<T>(WebApi<T>);

impl<T: HttpTransport> DeepSeekWebBackend<T> {
    pub fn new(base_url: String, mut api_key: String, transport: T) -> Self {
        api_key.insert_str(0, "Bearer ");
        Self(WebApi::new(base_url, ("authorization".to_owned(), api_key), transport))
    }
}

impl<T: HttpTransport + Debug> WebSearchBackend for DeepSeekWebBackend<T> {
    fn name(&self) -> &'static str {
        "deepseek"
    }

    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "web_search".to_owned(),
            description: "Searches the web with DeepSeek and returns titles, URLs, dates, and summaries.".to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Required nonempty search query."},
                    "count": {"type": "integer", "minimum": 1, "maximum": 50, "description": "Optional result count from 1 to 50; defaults to 10 when omitted."},
                    "ori_question": {"type": "string", "description": "Optional original user question for search context; omitted by default."},
                    "localization": {"type": "string", "description": "Optional localization setting for search; the backend default applies when omitted."}
                },
                "required": ["query"]
            }),
        }
    }

    fn search<'exec>(&'exec self, args: Value) -> BoxToolFuture<'exec> {
        Box::pin(async move {
            let response: DeepSeekSearchResponse = self.0.post("/v1/tools/search", args, "DeepSeek search").await?;
            let results: Vec<Value> = response
                .results
                .into_iter()
                .map(|result| {
                    json!({
                        "title": result.title,
                        "url": result.url,
                        "date": result.date,
                        "text": result.summary.unwrap_or_default(),
                    })
                })
                .collect();
            Ok(json!({"provider": "deepseek", "results": results}))
        })
    }

    fn fallback_args(&self, args: &Value) -> Value {
        let mut translated = Map::new();
        translated.insert("query".to_owned(), args.get("query").cloned().unwrap_or(Value::Null));
        if let Some(count) = args.get("numResults") {
            translated.insert("count".to_owned(), count.clone());
        }
        Value::Object(translated)
    }
}

impl<T: HttpTransport + Debug> WebFetchBackend for DeepSeekWebBackend<T> {
    fn name(&self) -> &'static str {
        "deepseek"
    }

    fn fetch<'exec>(&'exec self, url: String) -> BoxToolFuture<'exec> {
        Box::pin(async move {
            let body = json!({"url": url});
            let response: DeepSeekFetchResponse = self.0.post("/v1/tools/fetch", body, "DeepSeek fetch").await?;
            Ok(json!({"provider": "deepseek", "url": url, "title": response.title, "content": response.content}))
        })
    }
}

#[derive(Deserialize)]
struct DeepSeekSearchResponse {
    results: Vec<DeepSeekSearchResult>,
}

#[derive(Deserialize)]
struct DeepSeekSearchResult {
    title: String,
    url: String,
    date: Option<String>,
    summary: Option<String>,
}

#[derive(Deserialize)]
struct DeepSeekFetchResponse {
    title: String,
    content: String,
}
