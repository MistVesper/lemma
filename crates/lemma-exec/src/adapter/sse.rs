use std::mem;
use std::pin::Pin;

use futures::{Stream, StreamExt, stream};
use lemma_core::{BoxEventStream, ModelError, StopReason, StreamEvent, ThinkingReplay, Usage};
use serde::de::IgnoredAny;

use crate::adapter::http_transport::ByteStream;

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

type SseDataFrames = Pin<Box<dyn Stream<Item = Result<String, ModelError>> + Send>>;

fn sse_data_frames(bytes: ByteStream) -> SseDataFrames {
    Box::pin(stream::try_unfold(
        (bytes, Vec::<u8>::new(), 0_usize, String::new(), false),
        |(mut bytes, mut buf, mut cursor, mut data_buf, mut eof)| async move {
            loop {
                if let Some(rel) = memchr::memchr(b'\n', &buf[cursor..]) {
                    let line_end = cursor + rel;
                    let raw = &buf[cursor..line_end];
                    let trimmed_raw = raw.strip_suffix(b"\r").unwrap_or(raw);
                    let line = String::from_utf8_lossy(trimmed_raw).into_owned();
                    cursor = line_end + 1;
                    if cursor >= 8192 && cursor * 2 >= buf.len() {
                        buf.drain(..cursor);
                        cursor = 0;
                    }
                    if line.is_empty() {
                        if !data_buf.is_empty() {
                            let frame = mem::take(&mut data_buf);
                            return Ok(Some((frame, (bytes, buf, cursor, data_buf, eof))));
                        }
                        continue;
                    }
                    let Some(rest) = line.strip_prefix("data:") else {
                        continue;
                    };
                    let payload = rest.strip_prefix(' ').unwrap_or(rest);
                    if data_buf.is_empty() {
                        data_buf.push_str(payload);
                    } else if is_complete_payload(&data_buf) {
                        let completed = mem::replace(&mut data_buf, payload.to_owned());
                        return Ok(Some((completed, (bytes, buf, cursor, data_buf, eof))));
                    } else {
                        data_buf.push('\n');
                        data_buf.push_str(payload);
                    }
                    continue;
                }
                if cursor > 0 {
                    buf.drain(..cursor);
                    cursor = 0;
                }
                if eof {
                    if !data_buf.is_empty() {
                        let frame = mem::take(&mut data_buf);
                        return Ok(Some((frame, (bytes, buf, cursor, data_buf, eof))));
                    }
                    return Ok(None);
                }
                match bytes.next().await {
                    Some(Ok(chunk)) => buf.extend_from_slice(&chunk),
                    Some(Err(err)) => return Err(err),
                    None => {
                        eof = true;
                        if !buf.is_empty() {
                            buf.push(b'\n');
                        }
                    }
                }
            }
        },
    ))
}

fn is_complete_payload(data: &str) -> bool {
    let trimmed = data.trim();
    trimmed == "[DONE]" || serde_json::from_str::<IgnoredAny>(trimmed).is_ok()
}

pub(crate) fn events_from_sse(bytes: ByteStream, parser: impl SseParser) -> BoxEventStream {
    events_from_boxed_sse(bytes, Box::new(parser))
}

fn events_from_boxed_sse(bytes: ByteStream, parser: Box<dyn SseParser>) -> BoxEventStream {
    let frames = sse_data_frames(bytes);
    let s = stream::try_unfold(
        (
            frames,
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
                match frames.next().await {
                    Some(Ok(data)) => {
                        let trimmed = data.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let raw_events = parser.parse_line(trimmed)?;
                        let mut wrapped = Vec::with_capacity(raw_events.len() + 2);
                        assembler.push_all(raw_events, &mut wrapped);
                        pending = wrapped.into_iter();
                    }
                    Some(Err(err)) => return Err(err),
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
