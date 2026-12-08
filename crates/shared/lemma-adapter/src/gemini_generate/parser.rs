use lemma_core::{StopReason, StreamEvent, ThinkingReplay, ToolCall, ToolCallReplay, Usage};
use lemma_model::ModelError;

use crate::error;
use crate::sse::SseParser;

use super::chunk::{self, Chunk, Part, UsageMeta};

pub(super) struct Parser {
    pub(super) usage: Option<UsageMeta>,
    pub(super) stop: StopReason,
    pub(super) next_call: u64,
    pub(super) called_tool: bool,
}

impl Parser {
    fn part_events(&mut self, part: Part, events: &mut Vec<StreamEvent>) {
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
            let id = format!("call_{}", self.next_call);
            self.next_call += 1;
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
        if let Some(u) = chunk.usage {
            self.usage = Some(u);
        }
        let candidate = chunk.candidates.into_iter().next();
        let finish = candidate
            .as_ref()
            .and_then(|c| c.finish_reason.as_deref())
            .map(str::to_string);
        let parts = candidate
            .and_then(|c| c.content)
            .map_or_default(|c| c.parts);
        let mut events = Vec::new();
        for part in parts {
            self.part_events(part, &mut events);
        }
        if let Some(reason) = finish.as_deref() {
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

    fn on_stop_reason(&self) -> StopReason {
        self.stop
    }
}
