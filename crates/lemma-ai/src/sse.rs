use futures::stream;
use lemma_core::{StopReason, Usage};
use lemma_http::{ByteStream, SseFrames};

use crate::error;
use crate::event_stream::BoxEventStream;
use crate::model_error::ModelError;
use crate::stream_event::StreamEvent;

/// Parses a provider's SSE `data:` payloads into canonical events.
pub(crate) trait SseParser: Send + 'static {
    fn parse_line(&mut self, data: &str) -> Result<Vec<StreamEvent>, ModelError>;
    /// Flushes pending state when the stream reaches EOF directly;
    /// extracts token usage from APIs providing usage metrics on the last chunk.
    fn on_eof(&mut self) -> Option<Usage>;
    /// Events emitted at stream closure, ahead of the `Done` a terminal event without one
    /// earns, or ahead of the failure a stream without a terminal event ends with. May change
    /// the stop reason, so the stream layer reads `on_stop_reason` afterwards.
    ///
    /// # Errors
    /// Fails when a stream that carried its terminal event left content the format does not
    /// allow.
    fn flush(&mut self) -> Result<Vec<StreamEvent>, ModelError>;
    /// Stop reason reported for the `Done` the stream layer emits at EOF; APIs with a
    /// terminal event of their own leave the default.
    fn on_stop_reason(&self) -> StopReason {
        StopReason::Stop
    }
    /// Whether the stream carried an event the API format defines; a stream that carried
    /// none ends as an endpoint mismatch.
    fn saw_event(&self) -> bool;
    /// Whether the API format's terminal event arrived; a stream that ended without it ends
    /// as an interrupted reply.
    fn saw_terminal(&self) -> bool;
    /// The terminal event a stream of this format ends with, named in the failure of a stream
    /// that ended without it.
    fn terminal_event(&self) -> &'static str;
}

/// How the stream ended: still reading, after its `Done`, or after the failure that replaces it.
enum Tail {
    Read,
    Finished,
    Failed(ModelError),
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
            Tail::Read,
        ),
        |(mut frames, mut parser, mut pending, mut tail)| async move {
            loop {
                if let Some(event) = pending.next() {
                    return Ok(Some((event, (frames, parser, pending, tail))));
                }
                match tail {
                    Tail::Finished => return Ok(None),
                    Tail::Failed(error) => return Err(error),
                    Tail::Read => {}
                }
                let events = match frames.next_frame().await? {
                    Some(data) => {
                        let trimmed = data.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let events = parser.parse_line(trimmed)?;
                        if events
                            .iter()
                            .any(|event| matches!(event, StreamEvent::Done { .. }))
                        {
                            tail = Tail::Finished;
                        }
                        events
                    }
                    None => {
                        let usage = parser.on_eof();
                        let mut events = parser.flush()?;
                        tail = if parser.saw_terminal() {
                            let stop_reason = parser.on_stop_reason();
                            events.push(StreamEvent::Done { stop_reason, usage });
                            Tail::Finished
                        } else if parser.saw_event() {
                            Tail::Failed(error::interrupted(format!(
                                "stream ended before {}",
                                parser.terminal_event()
                            )))
                        } else {
                            Tail::Failed(error::endpoint_mismatch(
                                "stream carried no event of the API format".to_owned(),
                            ))
                        };
                        events
                    }
                };
                pending = events.into_iter();
            }
        },
    );
    Box::pin(s)
}

pub(crate) fn stream_events(events: Vec<StreamEvent>) -> BoxEventStream {
    Box::pin(stream::iter(events.into_iter().map(Ok)))
}
