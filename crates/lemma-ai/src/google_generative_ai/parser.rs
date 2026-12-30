use lemma_core::{ApiFormat, StopReason, ThinkingReplay, ToolCall, ToolCallReplay, Usage};
use lemma_http::ByteStream;
use uuid::Uuid;

use crate::error;
use crate::event_stream::BoxEventStream;
use crate::model_error::ModelError;
use crate::sse::{self, SseParser};
use crate::stream_event::StreamEvent;

use super::chunk::{self, Chunk, Part, UsageMeta};
use super::grounding::GroundingCollector;

pub(super) struct Parser {
    step: u32,
    usage: Option<UsageMeta>,
    stop: StopReason,
    next_call: u32,
    called_tool: bool,
    grounding: GroundingCollector,
    saw_event: bool,
    saw_terminal: bool,
}

impl Parser {
    pub(super) fn new(step: u32) -> Self {
        Self {
            step,
            usage: None,
            stop: StopReason::Stop,
            next_call: 0,
            called_tool: false,
            grounding: GroundingCollector::default(),
            saw_event: false,
            saw_terminal: false,
        }
    }

    pub(super) async fn parse_json(
        bytes: ByteStream,
        step: u32,
    ) -> Result<BoxEventStream, ModelError> {
        let raw = lemma_http::collect_bytes(bytes).await?;
        let first_byte = raw
            .iter()
            .copied()
            .find(|b| !b.is_ascii_whitespace())
            .unwrap_or_default();
        let bad_body =
            |e: serde_json::Error| error::endpoint_mismatch(format!("bad gemini json: {e}"));
        let chunks: Vec<Chunk> = if first_byte == b'[' {
            serde_json::from_slice(&raw).map_err(bad_body)?
        } else {
            vec![serde_json::from_slice(&raw).map_err(bad_body)?]
        };
        if chunks.iter().any(|chunk| chunk.error.is_some()) {
            return Err(error::classify_bytes(ApiFormat::GoogleGenerativeAi, &raw));
        }
        let mut parser = Self::new(step);
        let mut events = Vec::new();
        for chunk in chunks {
            events.extend(parser.parse_chunk(chunk)?);
        }
        if !parser.saw_event {
            return Err(error::endpoint_mismatch(
                "bad gemini json: missing candidates".to_owned(),
            ));
        }
        let usage = parser.on_eof();
        events.extend(parser.flush()?);
        let stop_reason = parser.on_stop_reason();
        events.push(StreamEvent::Done { stop_reason, usage });
        Ok(sse::stream_events(events))
    }

    fn next_synthetic_id(&mut self) -> String {
        let idx = self.next_call;
        self.next_call = self.next_call.saturating_add(1);
        let short = &Uuid::new_v4().simple().to_string()[..8];
        format!("call_{}_{}_{}", self.step, idx, short)
    }

    fn part_events(&mut self, part: Part, events: &mut Vec<StreamEvent>) {
        if let Some(server_call) = part.tool_call {
            self.grounding.record_server_call(server_call);
            return;
        }
        if part.thought {
            if let Some(text) = part.text.filter(|t| !t.is_empty()) {
                events.push(StreamEvent::ThinkingDelta { delta: text });
            }
            if let Some(thought_signature) = part.thought_signature.filter(|s| !s.is_empty()) {
                events.push(StreamEvent::ThinkingEnd {
                    replay: Some(ThinkingReplay::Gemini { thought_signature }),
                });
            }
            return;
        }
        if let Some(call) = part.function_call {
            self.called_tool = true;
            let id = call
                .id
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| self.next_synthetic_id());
            let replay = part
                .thought_signature
                .filter(|s| !s.is_empty())
                .map(|thought_signature| ToolCallReplay::Gemini { thought_signature });
            let parsed = ToolCall::from_value(id.clone(), call.name.clone(), call.args, replay);
            events.push(StreamEvent::ToolCallStart {
                id,
                name: call.name,
            });
            events.push(StreamEvent::ToolCallEnd { call: parsed });
            return;
        }
        if let Some(text) = part.text.filter(|t| !t.is_empty()) {
            events.push(StreamEvent::TextDelta { delta: text });
        }
    }

    fn parse_chunk(&mut self, chunk: Chunk) -> Result<Vec<StreamEvent>, ModelError> {
        self.saw_event |= !chunk.candidates.is_empty()
            || chunk.usage.is_some()
            || chunk.prompt_feedback.is_some();
        if let Some(u) = chunk.usage {
            self.usage = Some(u);
        }
        let blocked = chunk
            .prompt_feedback
            .and_then(|feedback| feedback.block_reason)
            .is_some();
        let mut finish = None;
        let mut finish_message = None;
        let mut parts = Vec::new();
        if let Some(cand) = chunk.candidates.into_iter().next() {
            finish = cand.finish_reason;
            finish_message = cand.finish_message;
            if let Some(grounding) = cand.grounding {
                self.grounding.record_grounding(grounding);
            }
            if let Some(url_ctx) = cand.url_context {
                self.grounding.record_url_context(url_ctx);
            }
            if let Some(content) = cand.content {
                parts = content.parts;
            }
        }
        let mut events = Vec::new();
        for part in parts {
            self.part_events(part, &mut events);
        }
        if blocked {
            self.saw_terminal = true;
            self.grounding.flush(&mut events);
            self.stop = StopReason::ContentFilter;
        } else if let Some(reason) = finish.as_deref() {
            let stop = chunk::map_finish_reason(reason).ok_or_else(|| {
                let message = finish_message.map_or_else(String::new, |text| format!(": {text}"));
                error::interrupted(format!("gemini gave the reply up with {reason}{message}"))
            })?;
            self.saw_terminal = true;
            self.grounding.flush(&mut events);
            self.stop = if self.called_tool {
                StopReason::ToolUse
            } else {
                stop
            };
        }
        Ok(events)
    }
}

impl SseParser for Parser {
    fn parse_line(&mut self, data: &str) -> Result<Vec<StreamEvent>, ModelError> {
        let chunk: Chunk = serde_json::from_str(data)
            .map_err(|e| error::endpoint_mismatch(format!("bad chunk: {e}")))?;
        if chunk.error.is_some() {
            return Err(error::classify(ApiFormat::GoogleGenerativeAi, None, data));
        }
        self.parse_chunk(chunk)
    }

    fn on_eof(&mut self) -> Option<Usage> {
        self.usage.take().map(Into::into)
    }

    fn flush(&mut self) -> Result<Vec<StreamEvent>, ModelError> {
        let mut events = Vec::new();
        self.grounding.flush(&mut events);
        Ok(events)
    }

    fn on_stop_reason(&self) -> StopReason {
        if self.called_tool {
            StopReason::ToolUse
        } else {
            self.stop
        }
    }

    fn saw_event(&self) -> bool {
        self.saw_event
    }

    fn saw_terminal(&self) -> bool {
        self.saw_terminal
    }

    fn terminal_event(&self) -> &'static str {
        "a candidate finishReason"
    }
}
