use std::mem;

use lemma_core::{StreamEvent, WebSearchContent, WebSearchSource};
use serde_json::Value;

use super::chunk::{GroundingMeta, ServerToolCall, UrlContextMeta};

#[derive(Default)]
pub(super) struct GroundingCollector {
    queries: Vec<String>,
    sources: Vec<WebSearchSource>,
}

impl GroundingCollector {
    pub(super) fn record_grounding(&mut self, grounding: GroundingMeta) {
        for query in grounding.queries {
            self.push_query(query);
        }
        for chunk in grounding.chunks {
            if let Some(web) = chunk.web {
                self.push_source(web.uri, web.title);
            }
        }
    }

    pub(super) fn record_url_context(&mut self, meta: UrlContextMeta) {
        for entry in meta.url_metadata {
            self.push_source(entry.retrieved_url, None);
        }
    }

    pub(super) fn record_server_call(&mut self, call: ServerToolCall) {
        let Some(args) = call.args else {
            return;
        };
        if let Some(queries) = args.get("queries").and_then(Value::as_array) {
            for item in queries.iter().filter_map(Value::as_str) {
                self.push_query(item.to_owned());
            }
        }
        if let Some(urls) = args.get("urls").and_then(Value::as_array) {
            for item in urls.iter().filter_map(Value::as_str) {
                self.push_query(item.to_owned());
                self.push_source(Some(item.to_owned()), None);
            }
        }
    }

    pub(super) fn flush(&mut self, events: &mut Vec<StreamEvent>) {
        if self.queries.is_empty() && self.sources.is_empty() {
            return;
        }
        let query = mem::take(&mut self.queries).join(", ");
        let sources = mem::take(&mut self.sources);
        let id = "grounding_0".to_owned();
        events.push(StreamEvent::WebSearchStart {
            id: id.clone(),
            query: query.clone(),
        });
        events.push(StreamEvent::WebSearchEnd {
            search: WebSearchContent { id, query, sources },
        });
    }

    fn push_query(&mut self, query: String) {
        if !query.is_empty() && !self.queries.contains(&query) {
            self.queries.push(query);
        }
    }

    fn push_source(&mut self, raw_url: Option<String>, raw_title: Option<String>) {
        let Some(url) = raw_url.filter(|s| !s.is_empty()) else {
            return;
        };
        if self.sources.iter().any(|src| src.url == url) {
            return;
        }
        let title = raw_title
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| url.clone());
        self.sources.push(WebSearchSource {
            title,
            url,
            snippet: String::new(),
        });
    }
}
