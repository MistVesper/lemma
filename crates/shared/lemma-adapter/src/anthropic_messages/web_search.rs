use std::mem;

use lemma_core::{StreamEvent, WebSearchContent, WebSearchSource};
use serde_json::Value;

#[derive(Default)]
pub(super) struct ServerSearches {
    pending: Vec<(String, String)>,
}

impl ServerSearches {
    pub(super) fn start(id: String, input: Option<&Value>) -> (String, StreamEvent) {
        let query = extract_query(input);
        let event = StreamEvent::WebSearchStart {
            id,
            query: query.clone(),
        };
        (query, event)
    }

    pub(super) fn record_stop(&mut self, id: String, initial_query: String, args: &str) {
        let parsed = serde_json::from_str::<Value>(args).ok();
        let from_args = extract_query(parsed.as_ref());
        let query = if from_args.is_empty() {
            initial_query
        } else {
            from_args
        };
        self.pending.push((id, query));
    }

    pub(super) fn record_snapshot(&mut self, id: String, query: String) {
        self.pending.push((id, query));
    }

    pub(super) fn finish(&mut self, id: String, content: Option<&Value>) -> StreamEvent {
        let query = self
            .pending
            .iter()
            .position(|(pending_id, _)| *pending_id == id)
            .map_or_default(|idx| self.pending.remove(idx).1);
        let sources = extract_sources(content);
        StreamEvent::WebSearchEnd {
            search: WebSearchContent { id, query, sources },
        }
    }

    pub(super) fn flush(&mut self, events: &mut Vec<StreamEvent>) {
        for (id, query) in mem::take(&mut self.pending) {
            events.push(StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id,
                    query,
                    sources: Vec::new(),
                },
            });
        }
    }
}

fn extract_query(input: Option<&Value>) -> String {
    let Some(val) = input else {
        return String::new();
    };
    if let Some(q) = val
        .get("query")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        return q.to_owned();
    }
    if let Some(items) = val.get("queries").and_then(Value::as_array) {
        let joined: Vec<&str> = items
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .collect();
        if !joined.is_empty() {
            return joined.join(", ");
        }
    }
    val.get("url")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or_default()
        .to_owned()
}

fn extract_sources(content: Option<&Value>) -> Vec<WebSearchSource> {
    let Some(items) = content.and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let Some(url) = item
            .get("url")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if out.iter().any(|src: &WebSearchSource| src.url == url) {
            continue;
        }
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(url)
            .to_owned();
        let snippet = item
            .get("snippet")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                item.get("page_age")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_default()
            .to_owned();
        out.push(WebSearchSource {
            title,
            url: url.to_owned(),
            snippet,
        });
    }
    out
}
