use lemma_core::{
    BoxEventStream, ModelError, StopReason, StreamEvent, ThinkingReplay, ToolCall, ToolCallReplay,
    Usage,
};
use uuid::Uuid;

use crate::adapter::error;
use crate::adapter::http_transport::{self, ByteStream};
use crate::adapter::sse::{self, SseParser};

use super::chunk::{self, Chunk, Part, UsageMeta};
use super::grounding::GroundingCollector;

pub(super) struct Parser {
    step: u32,
    usage: Option<UsageMeta>,
    stop: StopReason,
    next_call: u32,
    called_tool: bool,
    grounding: GroundingCollector,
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
        }
    }

    pub(super) async fn parse_json(
        bytes: ByteStream,
        step: u32,
    ) -> Result<BoxEventStream, ModelError> {
        let raw = http_transport::collect_bytes(bytes).await?;
        let first_byte = raw
            .iter()
            .copied()
            .find(|b| !b.is_ascii_whitespace())
            .unwrap_or_default();
        let chunks: Vec<Chunk> = if first_byte == b'[' {
            serde_json::from_slice(&raw)
                .map_err(|e| error::protocol(format!("bad gemini json: {e}")))?
        } else {
            let single: Chunk = serde_json::from_slice(&raw)
                .map_err(|e| error::protocol(format!("bad gemini json: {e}")))?;
            vec![single]
        };
        let mut parser = Self::new(step);
        let mut events = Vec::new();
        for chunk in chunks {
            events.extend(parser.parse_chunk(chunk)?);
        }
        let usage = parser.on_eof();
        let stop_reason = parser.on_stop_reason();
        events.extend(parser.flush());
        events.push(StreamEvent::Done { stop_reason, usage });
        Ok(sse::stream_assembled(events))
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
        if let Some(err) = chunk.error {
            return Err(error::protocol(format!("gemini error: {}", err.message)));
        }
        if let Some(u) = chunk.usage {
            self.usage = Some(u);
        }
        let mut finish = None;
        let mut parts = Vec::new();
        if let Some(cand) = chunk.candidates.into_iter().next() {
            finish = cand.finish_reason;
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
        if let Some(reason) = finish.as_deref() {
            self.grounding.flush(&mut events);
            self.stop = if self.called_tool {
                StopReason::ToolUse
            } else {
                chunk::map_finish_reason(reason)
            };
        }
        Ok(events)
    }
}

impl SseParser for Parser {
    fn parse_line(&mut self, data: &str) -> Result<Vec<StreamEvent>, ModelError> {
        let chunk: Chunk =
            serde_json::from_str(data).map_err(|e| error::protocol(format!("bad chunk: {e}")))?;
        self.parse_chunk(chunk)
    }

    fn on_eof(&mut self) -> Option<Usage> {
        self.usage.take().map(Into::into)
    }

    fn flush(&mut self) -> Vec<StreamEvent> {
        let mut events = Vec::new();
        self.grounding.flush(&mut events);
        events
    }

    fn on_stop_reason(&self) -> StopReason {
        if self.called_tool {
            StopReason::ToolUse
        } else {
            self.stop
        }
    }
}
