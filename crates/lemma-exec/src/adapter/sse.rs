use futures::stream;
use lemma_core::{BoxEventStream, ModelError, StopReason, StreamEvent, ThinkingReplay, Usage};

use crate::adapter::http_transport::ByteStream;
use crate::adapter::sse_frames::SseFrames;

/// Parses a provider's SSE `data:` payloads into canonical events.
pub(crate) trait SseParser: Send + 'static {
    fn parse_line(&mut self, data: &str) -> Result<Vec<StreamEvent>, ModelError>;
    /// Flushes pending state when the stream reaches EOF directly;
    /// extracts token usage from APIs providing usage metrics on the last chunk.
    fn on_eof(&mut self) -> Option<Usage>;
    /// Events emitted at stream closure, ahead of the synthesized `Done`.
    fn flush(&mut self) -> Vec<StreamEvent>;
    /// Stop reason reported for the EOF-synthesized `Done`; APIs with a
    /// terminal event leave the default.
    fn on_stop_reason(&self) -> StopReason {
        StopReason::Stop
    }
}

/// Normalizes text and thinking block start/end boundaries around raw adapter events.
#[derive(Default)]
pub(crate) struct BlockAssembler {
    text_open: bool,
    thinking_open: bool,
    pub(crate) done_seen: bool,
}

impl BlockAssembler {
    fn close_text(&mut self, out: &mut Vec<StreamEvent>) {
        if self.text_open {
            self.text_open = false;
            out.push(StreamEvent::TextEnd);
        }
    }

    fn close_thinking(&mut self, out: &mut Vec<StreamEvent>, replay: Option<ThinkingReplay>) {
        if self.thinking_open {
            self.thinking_open = false;
            out.push(StreamEvent::ThinkingEnd { replay });
        } else if replay.is_some() {
            self.close_text(out);
            out.push(StreamEvent::ThinkingStart);
            out.push(StreamEvent::ThinkingEnd { replay });
        }
    }

    fn open_text(&mut self, out: &mut Vec<StreamEvent>) {
        if !self.text_open {
            self.close_thinking(out, None);
            self.text_open = true;
            out.push(StreamEvent::TextStart);
        }
    }

    fn open_thinking(&mut self, out: &mut Vec<StreamEvent>) {
        if !self.thinking_open {
            self.close_text(out);
            self.thinking_open = true;
            out.push(StreamEvent::ThinkingStart);
        }
    }

    pub(crate) fn push_all(&mut self, events: Vec<StreamEvent>, out: &mut Vec<StreamEvent>) {
        for event in events {
            match event {
                StreamEvent::TextStart => self.open_text(out),
                StreamEvent::TextEnd => self.close_text(out),
                StreamEvent::TextDelta { .. } => {
                    self.open_text(out);
                    out.push(event);
                }
                StreamEvent::ThinkingStart => self.open_thinking(out),
                StreamEvent::ThinkingEnd { replay } => self.close_thinking(out, replay),
                StreamEvent::ThinkingDelta { .. } => {
                    self.open_thinking(out);
                    out.push(event);
                }
                StreamEvent::ToolCallStart { .. }
                | StreamEvent::WebSearchStart { .. }
                | StreamEvent::WebSearchEnd { .. } => {
                    self.close_text(out);
                    self.close_thinking(out, None);
                    out.push(event);
                }
                StreamEvent::Done { .. } => {
                    self.close_text(out);
                    self.close_thinking(out, None);
                    self.done_seen = true;
                    out.push(event);
                }
                StreamEvent::ToolCallDelta { .. } | StreamEvent::ToolCallEnd { .. } => {
                    out.push(event);
                }
            }
        }
    }
}

pub(crate) fn events_from_sse(bytes: ByteStream, parser: impl SseParser) -> BoxEventStream {
    events_from_boxed_sse(bytes, Box::new(parser))
}

fn events_from_boxed_sse(bytes: ByteStream, parser: Box<dyn SseParser>) -> BoxEventStream {
    let s = stream::try_unfold(
        (
            SseFrames::new(bytes),
            parser,
            BlockAssembler::default(),
            Vec::<StreamEvent>::new().into_iter(),
        ),
        |(mut frames, mut parser, mut assembler, mut pending)| async move {
            loop {
                if let Some(event) = pending.next() {
                    return Ok(Some((event, (frames, parser, assembler, pending))));
                }
                if assembler.done_seen {
                    return Ok(None);
                }
                match frames.next_frame().await? {
                    Some(data) => {
                        let trimmed = data.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let raw_events = parser.parse_line(trimmed)?;
                        let mut wrapped = Vec::with_capacity(raw_events.len() + 2);
                        assembler.push_all(raw_events, &mut wrapped);
                        pending = wrapped.into_iter();
                    }
                    None => {
                        let usage = parser.on_eof();
                        let stop_reason = parser.on_stop_reason();
                        let mut raw_events = parser.flush();
                        raw_events.push(StreamEvent::Done { stop_reason, usage });
                        let mut wrapped = Vec::with_capacity(raw_events.len() + 2);
                        assembler.push_all(raw_events, &mut wrapped);
                        pending = wrapped.into_iter();
                    }
                }
            }
        },
    );
    Box::pin(s)
}

pub(crate) fn stream_assembled(raw_events: Vec<StreamEvent>) -> BoxEventStream {
    let mut assembler = BlockAssembler::default();
    let mut out = Vec::with_capacity(raw_events.len() + 2);
    assembler.push_all(raw_events, &mut out);
    Box::pin(stream::iter(out.into_iter().map(Ok)))
}
