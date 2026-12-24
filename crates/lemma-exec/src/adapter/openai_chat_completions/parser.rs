use std::collections::BTreeMap;

use lemma_core::{ApiFormat, BoxEventStream, ModelError, StopReason, StreamEvent, ToolCall, Usage};

use crate::adapter::error;
use crate::adapter::http_transport::{self, ByteStream};
use crate::adapter::sse::{self, SseParser};
use crate::adapter::web_search_tracker::WebSearchTracker;

use super::stream_chunk::{
    self, RawAnnotation, RawGlmWebSearch, RawToolCall, RawUsage, StreamChunk,
};

const MAX_TOOL_CALLS_PER_STEP: usize = 128;

pub(super) struct Parser {
    usage: Option<RawUsage>,
    stop: StopReason,
    tools: BTreeMap<u32, ToolAcc>,
    citations: WebSearchTracker,
    saw_event: bool,
    saw_terminal: bool,
}

impl Default for Parser {
    fn default() -> Self {
        Self {
            usage: None,
            stop: StopReason::Stop,
            tools: BTreeMap::new(),
            citations: WebSearchTracker::default(),
            saw_event: false,
            saw_terminal: false,
        }
    }
}

#[derive(Default)]
struct ToolAcc {
    id: String,
    name: String,
    args: String,
    started: bool,
    ended: bool,
}

impl Parser {
    pub(super) async fn parse_json(bytes: ByteStream) -> Result<BoxEventStream, ModelError> {
        let raw = http_transport::collect_bytes(bytes).await?;
        let mut chunk: StreamChunk = serde_json::from_slice(&raw)
            .map_err(|e| error::endpoint_mismatch(format!("bad completion json: {e}")))?;
        if chunk.error.is_some() {
            return Err(error::classify_bytes(
                ApiFormat::OpenAiChatCompletions,
                &raw,
            ));
        }
        if chunk.choices.is_empty() {
            return Err(error::endpoint_mismatch(
                "bad completion json: missing choices".to_owned(),
            ));
        }
        for choice in &mut chunk.choices {
            if let Some(delta) = &mut choice.delta {
                for (pos, call) in delta.tool_calls.iter_mut().enumerate() {
                    call.index
                        .get_or_insert(u32::try_from(pos).unwrap_or(u32::MAX));
                }
            }
        }
        let mut parser = Self::default();
        let mut events = parser.parse_chunk(chunk, true)?;
        let usage = parser.on_eof();
        let stop_reason = parser.on_stop_reason();
        events.extend(parser.flush());
        events.push(StreamEvent::Done { stop_reason, usage });
        Ok(sse::stream_events(events))
    }

    fn usage(&mut self) -> Option<Usage> {
        self.usage.take().map(|u| Usage {
            input: u.prompt_tokens,
            output: u.completion_tokens,
        })
    }

    fn end_tool(acc: &mut ToolAcc) -> StreamEvent {
        acc.ended = true;
        StreamEvent::ToolCallEnd {
            call: ToolCall::from_raw_arguments(acc.id.clone(), acc.name.clone(), &acc.args, None),
        }
    }

    fn end_pending_tools(&mut self, events: &mut Vec<StreamEvent>) {
        for acc in self.tools.values_mut() {
            if acc.started && !acc.ended {
                events.push(Self::end_tool(acc));
            }
        }
    }

    fn has_started_tools(&self) -> bool {
        self.tools.values().any(|acc| acc.started)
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
            self.citations
                .push_source(raw_url, raw_title, String::new());
        }
    }

    fn record_glm_search(&mut self, items: Vec<RawGlmWebSearch>) {
        for item in items {
            let snippet = item.content.unwrap_or_default();
            self.citations.push_source(item.link, item.title, snippet);
        }
    }

    fn tool_events(
        &mut self,
        calls: Vec<RawToolCall>,
        complete: bool,
        events: &mut Vec<StreamEvent>,
    ) -> Result<(), ModelError> {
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
            if !self.tools.contains_key(&index) && self.tools.len() >= MAX_TOOL_CALLS_PER_STEP {
                return Err(error::internal(format!(
                    "tool calls exceed {MAX_TOOL_CALLS_PER_STEP} per step"
                )));
            }
            let acc = self.tools.entry(index).or_default();
            if let Some(id) = call.id {
                acc.id = id;
            }
            let fragment = match call.function {
                Some(f) => {
                    if let Some(name) = f.name {
                        acc.name = name;
                    }
                    f.arguments.filter(|a| !a.is_empty())
                }
                None => None,
            };
            if !acc.started && !acc.id.is_empty() && !acc.name.is_empty() {
                acc.started = true;
                events.push(StreamEvent::ToolCallStart {
                    id: acc.id.clone(),
                    name: acc.name.clone(),
                });
            }
            if let Some(fragment) = fragment {
                acc.args.push_str(&fragment);
                if acc.started {
                    events.push(StreamEvent::ToolCallDelta { delta: fragment });
                }
            }
            if complete && acc.started && !acc.ended {
                events.push(Self::end_tool(acc));
            }
        }
        Ok(())
    }

    fn parse_chunk(
        &mut self,
        chunk: StreamChunk,
        complete_tools: bool,
    ) -> Result<Vec<StreamEvent>, ModelError> {
        let mut events = Vec::new();
        if let Some(usage) = chunk.usage {
            self.usage = Some(usage);
        }
        self.record_glm_search(chunk.web_search);
        let choice = chunk.choices.into_iter().next();
        let finish_reason = choice
            .as_ref()
            .and_then(|c| c.finish_reason.as_deref())
            .map(str::to_owned);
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
            self.tool_events(delta.tool_calls, complete_tools, &mut events)?;
        }
        if let Some(reason) = finish_reason.as_deref() {
            self.saw_terminal = true;
            self.stop = stream_chunk::map_finish_reason(reason);
            if reason == "tool_calls" {
                self.end_pending_tools(&mut events);
            }
        }
        Ok(events)
    }
}

impl SseParser for Parser {
    fn parse_line(&mut self, data: &str) -> Result<Vec<StreamEvent>, ModelError> {
        if data == "[DONE]" {
            self.saw_event = true;
            self.saw_terminal = true;
            let mut events = Vec::new();
            if self.stop == StopReason::Stop && self.has_started_tools() {
                self.stop = StopReason::ToolUse;
            }
            self.end_pending_tools(&mut events);
            self.citations.flush_synthetic("web_search_0", &mut events);
            events.push(StreamEvent::Done {
                stop_reason: self.stop,
                usage: self.usage(),
            });
            return Ok(events);
        }
        let chunk: StreamChunk = serde_json::from_str(data)
            .map_err(|e| error::endpoint_mismatch(format!("bad chunk: {e}")))?;
        if chunk.error.is_some() {
            return Err(error::classify(
                ApiFormat::OpenAiChatCompletions,
                None,
                data,
            ));
        }
        self.saw_event |=
            !chunk.choices.is_empty() || chunk.usage.is_some() || !chunk.web_search.is_empty();
        self.parse_chunk(chunk, false)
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
        self.citations.flush_synthetic("web_search_0", &mut events);
        events
    }

    fn saw_event(&self) -> bool {
        self.saw_event
    }

    fn saw_terminal(&self) -> bool {
        self.saw_terminal
    }

    fn terminal_event(&self) -> &'static str {
        "[DONE] or a finish_reason"
    }
}
