use std::collections::HashSet;
use std::mem;

use lemma_core::{WebSearchContent, WebSearchSource};

use crate::stream_event::StreamEvent;

/// Deduplicating collector for vendor web search queries and citation URLs.
#[derive(Debug, Default)]
pub(crate) struct WebSearchTracker {
    seen_queries: HashSet<String>,
    queries: Vec<String>,
    seen_urls: HashSet<String>,
    sources: Vec<WebSearchSource>,
}

impl WebSearchTracker {
    pub(crate) fn push_query(&mut self, query: String) {
        if !query.is_empty() && self.seen_queries.insert(query.clone()) {
            self.queries.push(query);
        }
    }

    pub(crate) fn push_source(
        &mut self,
        raw_url: Option<String>,
        raw_title: Option<String>,
        snippet: String,
    ) {
        let Some(url) = raw_url.filter(|s| !s.is_empty()) else {
            return;
        };
        if !self.seen_urls.insert(url.clone()) {
            return;
        }
        let title = raw_title
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| url.clone());
        self.sources.push(WebSearchSource {
            title,
            url,
            snippet,
        });
    }

    pub(crate) fn has_sources(&self) -> bool {
        !self.sources.is_empty()
    }

    pub(crate) fn take_sources(&mut self) -> Vec<WebSearchSource> {
        self.seen_urls.clear();
        mem::take(&mut self.sources)
    }

    pub(crate) fn flush_synthetic(&mut self, id: &str, events: &mut Vec<StreamEvent>) {
        if self.queries.is_empty() && self.sources.is_empty() {
            return;
        }
        self.seen_queries.clear();
        self.seen_urls.clear();
        let query = mem::take(&mut self.queries).join(", ");
        let sources = mem::take(&mut self.sources);
        let id = id.to_owned();
        events.push(StreamEvent::WebSearchStart {
            id: id.clone(),
            query: query.clone(),
        });
        events.push(StreamEvent::WebSearchEnd {
            search: WebSearchContent { id, query, sources },
        });
    }
}
