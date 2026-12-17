use futures::stream;
use lemma_core::{BoxEventStream, ModelError, StopReason, StreamEvent, Usage};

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

pub(crate) fn events_from_sse(bytes: ByteStream, parser: impl SseParser) -> BoxEventStream {
    events_from_boxed_sse(bytes, Box::new(parser))
}

fn events_from_boxed_sse(bytes: ByteStream, parser: Box<dyn SseParser>) -> BoxEventStream {
    let s = stream::try_unfold(
        (
            SseFrames::new(bytes),
            parser,
            Vec::<StreamEvent>::new().into_iter(),
            false,
        ),
        |(mut frames, mut parser, mut pending, mut done)| async move {
            loop {
                if let Some(event) = pending.next() {
                    return Ok(Some((event, (frames, parser, pending, done))));
                }
                if done {
                    return Ok(None);
                }
                let events = match frames.next_frame().await? {
                    Some(data) => {
                        let trimmed = data.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        parser.parse_line(trimmed)?
                    }
                    None => {
                        let usage = parser.on_eof();
                        let stop_reason = parser.on_stop_reason();
                        let mut events = parser.flush();
                        events.push(StreamEvent::Done { stop_reason, usage });
                        events
                    }
                };
                done = events
                    .iter()
                    .any(|event| matches!(event, StreamEvent::Done { .. }));
                pending = events.into_iter();
            }
        },
    );
    Box::pin(s)
}

pub(crate) fn stream_events(events: Vec<StreamEvent>) -> BoxEventStream {
    Box::pin(stream::iter(events.into_iter().map(Ok)))
}
