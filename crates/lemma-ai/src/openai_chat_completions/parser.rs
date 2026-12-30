use lemma_core::{ApiFormat, StopReason, Usage};
use lemma_http::ByteStream;

use crate::error;
use crate::event_stream::BoxEventStream;
use crate::model_error::ModelError;
use crate::sse::{self, SseParser};
use crate::stream_event::StreamEvent;
use crate::web_search_tracker::WebSearchTracker;

use super::stream_chunk::{self, RawAnnotation, RawGlmWebSearch, RawUsage, StreamChunk};
use super::tool_slots::ToolSlots;

pub(super) struct Parser {
    usage: Option<RawUsage>,
    stop: StopReason,
    tools: ToolSlots,
    citations: WebSearchTracker,
    saw_event: bool,
    saw_terminal: bool,
}

impl Parser {
    pub(super) fn new(step: u32) -> Self {
        Self {
            usage: None,
            stop: StopReason::Stop,
            tools: ToolSlots::new(step),
            citations: WebSearchTracker::default(),
            saw_event: false,
            saw_terminal: false,
        }
    }

    pub(super) async fn parse_json(
        bytes: ByteStream,
        step: u32,
    ) -> Result<BoxEventStream, ModelError> {
        let raw = lemma_http::collect_bytes(bytes).await?;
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
                    let pos = u32::try_from(pos).map_err(|_| {
                        error::endpoint_mismatch("tool call index overflows u32".to_owned())
                    })?;
                    call.index.get_or_insert(pos);
                }
            }
        }
        let mut parser = Self::new(step);
        let mut events = parser.parse_chunk(chunk, true)?;
        parser.saw_terminal = true;
        events.extend(parser.flush()?);
        let usage = parser.on_eof();
        let stop_reason = parser.on_stop_reason();
        events.push(StreamEvent::Done { stop_reason, usage });
        Ok(sse::stream_events(events))
    }

    fn usage(&mut self) -> Option<Usage> {
        self.usage.take().map(Usage::from)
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

    fn parse_chunk(
        &mut self,
        chunk: StreamChunk,
        complete_tools: bool,
    ) -> Result<Vec<StreamEvent>, ModelError> {
        let mut events = Vec::new();
        self.record_glm_search(chunk.web_search);
        let (delta, finish_reason, choice_usage) = match chunk.choices.into_iter().next() {
            Some(choice) => (choice.delta, choice.finish_reason, choice.usage),
            None => (None, None, None),
        };
        if let Some(usage) = chunk.usage.or(choice_usage) {
            self.usage = Some(usage);
        }
        if let Some(delta) = delta {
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
            for call in delta.tool_calls {
                self.tools.push(call, complete_tools, &mut events)?;
            }
        }
        if let Some(reason) = finish_reason.as_deref() {
            self.saw_terminal = true;
            self.stop = stream_chunk::map_finish_reason(reason);
            if reason == "tool_calls" {
                self.tools.end_pending(&mut events)?;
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
            self.tools.end_pending(&mut events)?;
            self.citations.flush_synthetic("web_search_0", &mut events);
            events.push(StreamEvent::Done {
                stop_reason: self.on_stop_reason(),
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
        if self.stop == StopReason::Stop && self.tools.has_started() {
            StopReason::ToolUse
        } else {
            self.stop
        }
    }

    fn flush(&mut self) -> Result<Vec<StreamEvent>, ModelError> {
        let mut events = Vec::new();
        if self.saw_terminal {
            self.tools.end_pending(&mut events)?;
        } else {
            self.tools.end_started(&mut events);
        }
        self.citations.flush_synthetic("web_search_0", &mut events);
        Ok(events)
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
