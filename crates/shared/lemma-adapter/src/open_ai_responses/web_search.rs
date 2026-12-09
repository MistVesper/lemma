use std::mem;

use lemma_core::{StreamEvent, WebSearchContent, WebSearchSource};

use super::event::{OutputItem, RawAnnotation, WebSearchAction};

#[derive(Default)]
pub(super) struct SearchTracker {
    searches: Vec<SearchEntry>,
    citations: Vec<WebSearchSource>,
}

struct SearchEntry {
    id: String,
    query: String,
    has_sources: bool,
    started: bool,
    ended: bool,
}

impl SearchTracker {
    pub(super) fn item_added(
        &mut self,
        output_index: Option<usize>,
        item: OutputItem,
    ) -> Vec<StreamEvent> {
        let id = item
            .id
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("ws_{}", output_index.unwrap_or(self.searches.len())));
        let query = action_query(item.action.as_ref());
        if let Some(existing) = self.searches.iter_mut().find(|entry| entry.id == id) {
            if !query.is_empty() {
                existing.query.clone_from(&query);
            }
            if existing.started {
                return Vec::new();
            }
            existing.started = true;
            return vec![StreamEvent::WebSearchStart { id, query }];
        }
        self.searches.push(SearchEntry {
            id: id.clone(),
            query: query.clone(),
            has_sources: false,
            started: true,
            ended: false,
        });
        vec![StreamEvent::WebSearchStart { id, query }]
    }

    pub(super) fn item_done(
        &mut self,
        output_index: Option<usize>,
        item: OutputItem,
    ) -> Vec<StreamEvent> {
        let id = item
            .id
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("ws_{}", output_index.unwrap_or(self.searches.len())));
        let query = action_query(item.action.as_ref());
        let sources = action_sources(item.action);
        let mut out = Vec::new();
        let final_query = if let Some(entry) = self.searches.iter_mut().find(|e| e.id == id) {
            if !query.is_empty() {
                entry.query.clone_from(&query);
            }
            if !entry.started {
                entry.started = true;
                out.push(StreamEvent::WebSearchStart {
                    id: id.clone(),
                    query: entry.query.clone(),
                });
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
                started: true,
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
        let Some(url) = annotation.url.filter(|s| !s.is_empty()) else {
            return;
        };
        if self.citations.iter().any(|src| src.url == url) {
            return;
        }
        let title = annotation
            .title
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| url.clone());
        self.citations.push(WebSearchSource {
            title,
            url,
            snippet: String::new(),
        });
    }

    pub(super) fn flush(&mut self, events: &mut Vec<StreamEvent>) {
        for entry in &mut self.searches {
            if entry.started && !entry.ended {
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
        if self.citations.is_empty() {
            return;
        }
        let citations = mem::take(&mut self.citations);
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
    let mut out = Vec::new();
    let Some(act) = action else {
        return out;
    };
    for raw in act.sources {
        let Some(url) = raw.url.filter(|s| !s.is_empty()) else {
            continue;
        };
        if out.iter().any(|src: &WebSearchSource| src.url == url) {
            continue;
        }
        let title = raw
            .title
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| url.clone());
        out.push(WebSearchSource {
            title,
            url,
            snippet: String::new(),
        });
    }
    out
}
