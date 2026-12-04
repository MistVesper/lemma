use std::collections::VecDeque;
use std::mem;

use futures::{StreamExt, stream};
use serde_json::Value;

use crate::adapter::http_transport::ByteStream;
use crate::model::{BoxEventStream, ModelError, StreamEvent, ToolCall};

/// A parser output: a stream event or a signature fragment of the current thinking block.
pub(crate) enum SseEvent {
    Stream(StreamEvent),
    ThinkingSignature(String),
}

impl From<StreamEvent> for SseEvent {
    fn from(event: StreamEvent) -> Self {
        Self::Stream(event)
    }
}

/// Parses one vendor's SSE `data:` payloads.
pub(crate) trait SseParser: Send {
    fn parse_line(&mut self, data: &str) -> Result<Vec<SseEvent>, ModelError>;

    /// Events for a body that closed without a terminal event, ending with `Done`.
    fn finish(&mut self) -> Vec<SseEvent>;
}

pub(crate) fn tool_end(id: String, name: String, arguments: Value) -> SseEvent {
    StreamEvent::ToolCallEnd { call: ToolCall { id, name, arguments, started_at: None, finished_at: None } }.into()
}

/// Raw tool arguments parsed as JSON, or kept as a string when they do not parse.
pub(crate) fn arguments(raw: String) -> Value {
    serde_json::from_str(&raw).unwrap_or(Value::String(raw))
}

/// Turns an upstream byte stream into canonical events, reading only `data:` lines.
///
/// Beyond the parser's events, the stream owns the block lifecycle: a delta opens its block when
/// none is open, an open block closes before another kind starts, and any open block closes ahead
/// of `Done`. A parser's `ThinkingEnd` is replaced by one carrying the signature fragments
/// collected for the block. `Done` is emitted exactly once, at the terminal event or at EOF.
pub(crate) fn events_from_sse(bytes: ByteStream, parser: Box<dyn SseParser>) -> BoxEventStream {
    let state = State {
        bytes,
        buf: Vec::new(),
        parser,
        pending: VecDeque::new(),
        text_open: false,
        thinking_open: false,
        signature: String::new(),
        done: false,
    };
    Box::pin(stream::try_unfold(state, |mut state| async move {
        loop {
            if let Some(event) = state.pending.pop_front() {
                return Ok(Some((event, state)));
            }
            if state.done {
                return Ok(None);
            }
            let events = match state.next_line().await? {
                Some(line) => match line.strip_prefix("data:") {
                    Some(data) => state.parser.parse_line(data.trim())?,
                    None => continue,
                },
                None => state.parser.finish(),
            };
            state.wrap(events);
        }
    }))
}

struct State {
    bytes: ByteStream,
    buf: Vec<u8>,
    parser: Box<dyn SseParser>,
    pending: VecDeque<StreamEvent>,
    text_open: bool,
    thinking_open: bool,
    signature: String,
    done: bool,
}

impl State {
    async fn next_line(&mut self) -> Result<Option<String>, ModelError> {
        loop {
            if let Some(pos) = self.buf.iter().position(|b| *b == b'\n') {
                let line = String::from_utf8_lossy(&self.buf[..pos]).into_owned();
                self.buf.drain(..=pos);
                return Ok(Some(line));
            }
            match self.bytes.next().await {
                Some(chunk) => self.buf.extend_from_slice(&chunk?),
                None if self.buf.is_empty() => return Ok(None),
                None => {
                    let line = String::from_utf8_lossy(&self.buf).trim().to_owned();
                    self.buf.clear();
                    return Ok(Some(line));
                }
            }
        }
    }

    fn wrap(&mut self, events: Vec<SseEvent>) {
        for event in events {
            let event = match event {
                SseEvent::ThinkingSignature(signature) => {
                    self.signature.push_str(&signature);
                    continue;
                }
                SseEvent::Stream(event) => event,
            };
            match &event {
                StreamEvent::TextStart => {
                    self.close_thinking();
                    self.signature.clear();
                    self.text_open = true;
                }
                StreamEvent::TextEnd => self.text_open = false,
                StreamEvent::TextDelta { .. } if !self.text_open => {
                    self.close_thinking();
                    self.signature.clear();
                    self.text_open = true;
                    self.pending.push_back(StreamEvent::TextStart);
                }
                StreamEvent::ThinkingStart => {
                    self.close_text();
                    self.thinking_open = true;
                    self.signature.clear();
                }
                StreamEvent::ThinkingEnd { .. } => {
                    self.close_thinking();
                    continue;
                }
                StreamEvent::ThinkingDelta { .. } if !self.thinking_open => {
                    self.close_text();
                    self.thinking_open = true;
                    self.pending.push_back(StreamEvent::ThinkingStart);
                }
                StreamEvent::ToolCallStart { .. } | StreamEvent::Done { .. } => {
                    self.close_text();
                    self.close_thinking();
                    self.signature.clear();
                    self.done |= matches!(event, StreamEvent::Done { .. });
                }
                _ => {}
            }
            self.pending.push_back(event);
        }
    }

    fn close_text(&mut self) {
        if mem::take(&mut self.text_open) {
            self.pending.push_back(StreamEvent::TextEnd);
        }
    }

    fn close_thinking(&mut self) {
        if mem::take(&mut self.thinking_open) {
            let signature = (!self.signature.is_empty()).then(|| mem::take(&mut self.signature));
            self.pending.push_back(StreamEvent::ThinkingEnd { signature });
        }
    }
}
