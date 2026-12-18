use lemma_core::StreamEvent;
use serde_json::Value;

use crate::adapter::web_search_tracker::WebSearchTracker;

use super::chunk::{GroundingMeta, ServerToolCall, UrlContextMeta};

#[derive(Default)]
pub(super) struct GroundingCollector {
    tracker: WebSearchTracker,
}

impl GroundingCollector {
    pub(super) fn record_grounding(&mut self, grounding: GroundingMeta) {
        for query in grounding.queries {
            self.tracker.push_query(query);
        }
        for chunk in grounding.chunks {
            if let Some(web) = chunk.web {
                self.tracker.push_source(web.uri, web.title, String::new());
            }
        }
    }

    pub(super) fn record_url_context(&mut self, meta: UrlContextMeta) {
        for entry in meta.url_metadata {
            self.tracker
                .push_source(entry.retrieved_url, None, String::new());
        }
    }

    pub(super) fn record_server_call(&mut self, call: ServerToolCall) {
        let Some(args) = call.args else {
            return;
        };
        if let Some(queries) = args.get("queries").and_then(Value::as_array) {
            for item in queries.iter().filter_map(Value::as_str) {
                self.tracker.push_query(item.to_owned());
            }
        }
        if let Some(urls) = args.get("urls").and_then(Value::as_array) {
            for item in urls.iter().filter_map(Value::as_str) {
                self.tracker.push_query(item.to_owned());
                self.tracker
                    .push_source(Some(item.to_owned()), None, String::new());
            }
        }
    }

    pub(super) fn flush(&mut self, events: &mut Vec<StreamEvent>) {
        self.tracker.flush_synthetic("grounding_0", events);
    }
}
