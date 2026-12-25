use lemma_core::{WebSearchContent, WebSearchSource};

use crate::stream_event::StreamEvent;
use crate::web_search_tracker::WebSearchTracker;

use super::event::{OutputItem, RawAnnotation, WebSearchAction};

#[derive(Default)]
pub(super) struct SearchTracker {
    searches: Vec<SearchEntry>,
    citations: WebSearchTracker,
}

struct SearchEntry {
    id: String,
    query: String,
    has_sources: bool,
    ended: bool,
}

impl SearchTracker {
    pub(super) fn item_added(
        &mut self,
        output_index: Option<u32>,
        item: OutputItem,
    ) -> Vec<StreamEvent> {
        let fallback_idx = output_index.map_or(self.searches.len(), |i| i as usize);
        let id = item
            .id
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("ws_{fallback_idx}"));
        let query = action_query(item.action.as_ref());
        if let Some(existing) = self.searches.iter_mut().find(|entry| entry.id == id) {
            if !query.is_empty() {
                existing.query.clone_from(&query);
            }
            return Vec::new();
        }
        self.searches.push(SearchEntry {
            id: id.clone(),
            query: query.clone(),
            has_sources: false,
            ended: false,
        });
        vec![StreamEvent::WebSearchStart { id, query }]
    }

    pub(super) fn item_done(
        &mut self,
        output_index: Option<u32>,
        item: OutputItem,
    ) -> Vec<StreamEvent> {
        let fallback_idx = output_index.map_or(self.searches.len(), |i| i as usize);
        let id = item
            .id
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("ws_{fallback_idx}"));
        let query = action_query(item.action.as_ref());
        let sources = action_sources(item.action);
        let mut out = Vec::new();
        let final_query = if let Some(entry) = self.searches.iter_mut().find(|e| e.id == id) {
            if !query.is_empty() {
                entry.query.clone_from(&query);
            }
            entry.ended = true;
            entry.has_sources = entry.has_sources || !sources.is_empty();
            entry.query.clone()
        } else {
            out.push(StreamEvent::WebSearchStart {
                id: id.clone(),
                query: query.clone(),
            });
            self.searches.push(SearchEntry {
                id: id.clone(),
                query: query.clone(),
                has_sources: !sources.is_empty(),
                ended: true,
            });
            query
        };
        out.push(StreamEvent::WebSearchEnd {
            search: WebSearchContent {
                id,
                query: final_query,
                sources,
            },
        });
        out
    }

    pub(super) fn add_annotation(&mut self, annotation: RawAnnotation) {
        if annotation
            .kind
            .as_deref()
            .is_some_and(|k| k != "url_citation")
        {
            return;
        }
        self.citations
            .push_source(annotation.url, annotation.title, String::new());
    }

    pub(super) fn flush(&mut self, events: &mut Vec<StreamEvent>) {
        for entry in &mut self.searches {
            if !entry.ended {
                entry.ended = true;
                events.push(StreamEvent::WebSearchEnd {
                    search: WebSearchContent {
                        id: entry.id.clone(),
                        query: entry.query.clone(),
                        sources: Vec::new(),
                    },
                });
            }
        }
        if !self.citations.has_sources() {
            return;
        }
        let citations = self.citations.take_sources();
        if let Some(entry) = self.searches.iter_mut().rfind(|e| !e.has_sources) {
            entry.has_sources = true;
            events.push(StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: entry.id.clone(),
                    query: entry.query.clone(),
                    sources: citations,
                },
            });
        } else if self.searches.is_empty() {
            let id = "ws_0".to_owned();
            events.push(StreamEvent::WebSearchStart {
                id: id.clone(),
                query: String::new(),
            });
            events.push(StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id,
                    query: String::new(),
                    sources: citations,
                },
            });
        }
    }
}

fn action_query(action: Option<&WebSearchAction>) -> String {
    action
        .and_then(|act| {
            act.query
                .as_deref()
                .filter(|s| !s.is_empty())
                .or_else(|| act.url.as_deref().filter(|s| !s.is_empty()))
        })
        .unwrap_or_default()
        .to_owned()
}

fn action_sources(action: Option<WebSearchAction>) -> Vec<WebSearchSource> {
    let mut tracker = WebSearchTracker::default();
    if let Some(act) = action {
        for raw in act.sources {
            tracker.push_source(raw.url, raw.title, String::new());
        }
    }
    tracker.take_sources()
}
