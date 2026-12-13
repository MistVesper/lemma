use lemma_core::ModelError;
use lemma_core::{StopReason, StreamEvent, ThinkingReplay, ToolCall, ToolCallReplay, Usage};

use crate::adapter::error;
use crate::adapter::sse::SseParser;

use super::chunk::{self, Chunk, Part, UsageMeta};
use super::grounding::GroundingCollector;

pub(super) struct Parser {
    pub(super) usage: Option<UsageMeta>,
    pub(super) stop: StopReason,
    pub(super) next_call: u64,
    pub(super) called_tool: bool,
    pub(super) grounding: GroundingCollector,
}

impl Parser {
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
            let id = call.id.filter(|s| !s.is_empty()).unwrap_or_else(|| {
                let next = format!("call_{}", self.next_call);
                self.next_call += 1;
                next
            });
            let replay = part
                .thought_signature
                .filter(|s| !s.is_empty())
                .map(|thought_signature| ToolCallReplay::Gemini { thought_signature });
            events.push(StreamEvent::ToolCallStart {
                id: id.clone(),
                name: call.name.clone(),
            });
            events.push(StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id,
                    name: call.name,
                    arguments: call.args,
                    replay,
                },
            });
            return;
        }
        if let Some(text) = part.text.filter(|t| !t.is_empty()) {
            events.push(StreamEvent::TextDelta { delta: text });
        }
    }
}

impl SseParser for Parser {
    fn parse_line(&mut self, data: &str) -> Result<Vec<StreamEvent>, ModelError> {
        let chunk: Chunk =
            serde_json::from_str(data).map_err(|e| error::protocol(format!("bad chunk: {e}")))?;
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

    fn on_eof(&mut self) -> Option<Usage> {
        self.usage.take().map(Into::into)
    }

    fn flush(&mut self) -> Vec<StreamEvent> {
        let mut events = Vec::new();
        self.grounding.flush(&mut events);
        events
    }

    fn on_stop_reason(&self) -> StopReason {
        self.stop
    }
}
