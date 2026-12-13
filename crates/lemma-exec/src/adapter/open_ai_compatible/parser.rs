use std::mem;

use lemma_core::ModelError;
use lemma_core::{StopReason, StreamEvent, ToolCall, Usage, WebSearchContent, WebSearchSource};

use crate::adapter::error;
use crate::adapter::sse::SseParser;

use super::stream_chunk::{
    self, RawAnnotation, RawGlmWebSearch, RawToolCall, RawUsage, StreamChunk,
};

pub(super) struct Parser {
    pub(super) usage: Option<RawUsage>,
    pub(super) stop: StopReason,
    pub(super) tools: Vec<ToolAcc>,
    pub(super) citations: Vec<WebSearchSource>,
}

#[derive(Default)]
pub(super) struct ToolAcc {
    id: String,
    name: String,
    args: String,
    started: bool,
    ended: bool,
}

impl Parser {
    fn usage(&mut self) -> Option<Usage> {
        self.usage.take().map(|u| Usage {
            input: u.prompt_tokens,
            output: u.completion_tokens,
        })
    }

    fn end_tool(acc: &mut ToolAcc) -> StreamEvent {
        acc.ended = true;
        let arguments = serde_json::from_str(&acc.args)
            .unwrap_or_else(|_| serde_json::Value::String(acc.args.clone()));
        StreamEvent::ToolCallEnd {
            call: ToolCall {
                id: acc.id.clone(),
                name: acc.name.clone(),
                arguments,
                replay: None,
            },
        }
    }

    fn end_pending_tools(&mut self, events: &mut Vec<StreamEvent>) {
        for acc in &mut self.tools {
            if acc.started && !acc.ended {
                events.push(Self::end_tool(acc));
            }
        }
    }

    fn has_started_tools(&self) -> bool {
        self.tools.iter().any(|acc| acc.started)
    }

    fn push_citation(
        &mut self,
        raw_url: Option<String>,
        raw_title: Option<String>,
        snippet: String,
    ) {
        let Some(url) = raw_url.filter(|s| !s.is_empty()) else {
            return;
        };
        if self.citations.iter().any(|src| src.url == url) {
            return;
        }
        let title = raw_title
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| url.clone());
        self.citations.push(WebSearchSource {
            title,
            url,
            snippet,
        });
    }

    fn record_annotations(&mut self, annotations: Vec<RawAnnotation>) {
        for ann in annotations {
            if ann.kind.as_deref().is_some_and(|k| k != "url_citation") {
                continue;
            }
            let (raw_url, raw_title) = match ann.url_citation {
                Some(cite) => (cite.url.or(ann.url), cite.title.or(ann.title)),
                None => (ann.url, ann.title),
            };
            self.push_citation(raw_url, raw_title, String::new());
        }
    }

    fn record_glm_search(&mut self, items: Vec<RawGlmWebSearch>) {
        for item in items {
            let snippet = item.content.unwrap_or_default();
            self.push_citation(item.link, item.title, snippet);
        }
    }

    fn flush_citations(&mut self, events: &mut Vec<StreamEvent>) {
        if self.citations.is_empty() {
            return;
        }
        let sources = mem::take(&mut self.citations);
        let id = "web_search_0".to_owned();
        events.push(StreamEvent::WebSearchStart {
            id: id.clone(),
            query: String::new(),
        });
        events.push(StreamEvent::WebSearchEnd {
            search: WebSearchContent {
                id,
                query: String::new(),
                sources,
            },
        });
    }

    fn tool_events(&mut self, calls: Vec<RawToolCall>, events: &mut Vec<StreamEvent>) {
        for call in calls {
            if matches!(
                call.kind.as_deref(),
                Some("deepseek_web_search" | "deepseek_read_url")
            ) || matches!(
                call.function.as_ref().and_then(|f| f.name.as_deref()),
                Some("deepseek_web_search" | "deepseek_read_url")
            ) {
                continue;
            }
            let index = call.index.unwrap_or(0);
            if self.tools.len() <= index {
                self.tools.resize_with(index + 1, ToolAcc::default);
            }
            if let Some(id) = call.id {
                self.tools[index].id = id;
            }
            let fragment = match call.function {
                Some(f) => {
                    if let Some(name) = f.name {
                        self.tools[index].name = name;
                    }
                    f.arguments.filter(|a| !a.is_empty())
                }
                None => None,
            };
            let acc = &mut self.tools[index];
            let start_pending = !acc.started && !acc.id.is_empty() && !acc.name.is_empty();
            if start_pending {
                acc.started = true;
                let id = acc.id.clone();
                let name = acc.name.clone();
                events.push(StreamEvent::ToolCallStart { id, name });
            }
            let acc = &mut self.tools[index];
            if let Some(fragment) = fragment {
                acc.args.push_str(&fragment);
                if acc.started {
                    events.push(StreamEvent::ToolCallDelta { delta: fragment });
                }
            }
        }
    }
}

impl SseParser for Parser {
    fn parse_line(&mut self, data: &str) -> Result<Vec<StreamEvent>, ModelError> {
        if data == "[DONE]" {
            let mut events = Vec::new();
            if self.stop == StopReason::Stop && self.has_started_tools() {
                self.stop = StopReason::ToolUse;
            }
            self.end_pending_tools(&mut events);
            self.flush_citations(&mut events);
            events.push(StreamEvent::Done {
                stop_reason: self.stop,
                usage: self.usage(),
            });
            return Ok(events);
        }
        let chunk: StreamChunk =
            serde_json::from_str(data).map_err(|e| error::protocol(format!("bad chunk: {e}")))?;
        let mut events = Vec::new();
        if let Some(usage) = chunk.usage {
            self.usage = Some(usage);
        }
        self.record_glm_search(chunk.web_search);
        let choice = chunk.choices.into_iter().next();
        if let Some(reason) = choice.as_ref().and_then(|c| c.finish_reason.as_deref()) {
            self.stop = stream_chunk::map_finish_reason(reason);
            if reason == "tool_calls" {
                self.end_pending_tools(&mut events);
            }
        }
        if let Some(delta) = choice.and_then(|c| c.delta) {
            let reasoning = delta
                .reasoning_content
                .or(delta.reasoning)
                .filter(|t| !t.is_empty());
            if let Some(reasoning) = reasoning {
                events.push(StreamEvent::ThinkingDelta { delta: reasoning });
            }
            let content = delta.content.filter(|t| !t.is_empty());
            if let Some(content) = content {
                events.push(StreamEvent::TextDelta { delta: content });
            }
            self.record_annotations(delta.annotations);
            self.tool_events(delta.tool_calls, &mut events);
        }
        Ok(events)
    }

    fn on_eof(&mut self) -> Option<Usage> {
        self.usage()
    }

    fn on_stop_reason(&self) -> StopReason {
        if self.stop == StopReason::Stop && self.has_started_tools() {
            StopReason::ToolUse
        } else {
            self.stop
        }
    }

    fn flush(&mut self) -> Vec<StreamEvent> {
        let mut events = Vec::new();
        self.end_pending_tools(&mut events);
        self.flush_citations(&mut events);
        events
    }
}
