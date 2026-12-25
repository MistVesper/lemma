use std::fmt::{self, Debug, Formatter};
use std::mem;

use futures::StreamExt;
use lemma_core::Failure;
use serde::de::IgnoredAny;

use crate::byte_stream::ByteStream;
use crate::failure;

/// Bytes one pending line plus the event payload may buffer before the stream fails; the
/// largest legitimate events, OpenAI Responses completions carrying base64 images, stay far
/// below it.
const MAX_EVENT_BYTES: usize = 64 << 20;

const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

/// Splits an SSE byte stream into `data` payloads per the WHATWG event-stream format: lines
/// end at CRLF, LF, or a lone CR, a leading UTF-8 BOM is dropped, and `data:` lines join with
/// `\n` until a blank line dispatches them.
pub struct SseFrames {
    bytes: ByteStream,
    buf: Vec<u8>,
    cursor: usize,
    data: Vec<u8>,
    data_lines: usize,
    skip_lf: bool,
    at_start: bool,
    eof: bool,
}

impl Debug for SseFrames {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("SseFrames").finish_non_exhaustive()
    }
}

impl SseFrames {
    /// Splits `bytes`, which must start at the beginning of the event stream.
    #[must_use]
    pub fn new(bytes: ByteStream) -> Self {
        Self {
            bytes,
            buf: Vec::new(),
            cursor: 0,
            data: Vec::new(),
            data_lines: 0,
            skip_lf: false,
            at_start: true,
            eof: false,
        }
    }

    /// Returns the next dispatched payload, or `None` once the stream ends; a payload left
    /// without its blank line at EOF is still dispatched.
    ///
    /// # Errors
    ///
    /// The [`Failure`] of the transport, or
    /// [`FailureReason::Internal`](lemma_core::FailureReason::Internal) when the pending line
    /// plus the event payload exceeds 64 MiB.
    pub async fn next_frame(&mut self) -> Result<Option<String>, Failure> {
        loop {
            while let Some((start, end)) = self.next_line() {
                if let Some(frame) = self.accept_line(start, end) {
                    return Ok(Some(frame));
                }
            }
            self.buf.drain(..self.cursor);
            self.cursor = 0;
            if self.eof {
                return Ok(self.dispatch());
            }
            if self.buf.len() + self.data.len() > MAX_EVENT_BYTES {
                return Err(failure::internal(format!(
                    "sse event exceeds {} MiB",
                    MAX_EVENT_BYTES >> 20
                )));
            }
            match self.bytes.next().await {
                Some(Ok(chunk)) => self.buf.extend_from_slice(&chunk),
                Some(Err(err)) => return Err(err),
                None => self.eof = true,
            }
        }
    }

    fn next_line(&mut self) -> Option<(usize, usize)> {
        if self.skip_lf && self.cursor < self.buf.len() {
            self.skip_lf = false;
            if self.buf[self.cursor] == b'\n' {
                self.cursor += 1;
            }
        }
        let start = self.cursor;
        let (end, next) = match memchr::memchr2(b'\n', b'\r', &self.buf[start..]) {
            Some(offset) => {
                self.skip_lf = self.buf[start + offset] == b'\r';
                (start + offset, start + offset + 1)
            }
            None if self.eof && start < self.buf.len() => (self.buf.len(), self.buf.len()),
            None => return None,
        };
        self.cursor = next;
        Some((start, end))
    }

    fn accept_line(&mut self, start: usize, end: usize) -> Option<String> {
        let mut line = &self.buf[start..end];
        if mem::take(&mut self.at_start) {
            line = line.strip_prefix(UTF8_BOM).unwrap_or(line);
        }
        if line.is_empty() {
            return self.dispatch();
        }
        let rest = line.strip_prefix(b"data:")?;
        let payload = rest.strip_prefix(b" ").unwrap_or(rest);
        let completed = if self.data_lines == 1 && is_complete_payload(&self.data) {
            self.data_lines = 0;
            Some(into_frame(mem::take(&mut self.data)))
        } else {
            None
        };
        if self.data_lines > 0 {
            self.data.push(b'\n');
        }
        self.data.extend_from_slice(payload);
        self.data_lines += 1;
        completed
    }

    fn dispatch(&mut self) -> Option<String> {
        self.data_lines = 0;
        if self.data.is_empty() {
            return None;
        }
        Some(into_frame(mem::take(&mut self.data)))
    }
}

/// Whether a lone buffered `data:` line already holds a whole payload, for servers that send
/// one `data:` line per event without the blank line between events.
fn is_complete_payload(data: &[u8]) -> bool {
    let trimmed = data.trim_ascii();
    trimmed == b"[DONE]" || serde_json::from_slice::<IgnoredAny>(trimmed).is_ok()
}

fn into_frame(data: Vec<u8>) -> String {
    String::from_utf8(data)
        .unwrap_or_else(|err| String::from_utf8_lossy(err.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use futures::stream;

    use super::*;

    async fn frames(chunks: Vec<Vec<u8>>) -> Result<Vec<String>, Failure> {
        let bytes: ByteStream = Box::pin(stream::iter(
            chunks.into_iter().map(|chunk| Ok(Bytes::from(chunk))),
        ));
        let mut frames = SseFrames::new(bytes);
        let mut out = Vec::new();
        while let Some(frame) = frames.next_frame().await? {
            out.push(frame);
        }
        Ok(out)
    }

    #[tokio::test]
    async fn lines_end_at_crlf_lf_or_a_lone_cr_after_a_leading_bom() -> Result<(), Failure> {
        let chunks = vec![
            b"\xEF\xBB\xBFdata: a\r".to_vec(),
            b"\ndata: b\r\rdata: c\n\n".to_vec(),
        ];

        assert_eq!(frames(chunks).await?, ["a\nb", "c"], "frames");
        Ok(())
    }

    #[tokio::test]
    async fn invalid_utf8_in_a_payload_becomes_replacement_characters() -> Result<(), Failure> {
        let chunks = vec![b"data: \xFFok\n\n".to_vec()];

        assert_eq!(frames(chunks).await?, ["\u{FFFD}ok"], "frames");
        Ok(())
    }

    #[tokio::test]
    async fn a_line_over_the_event_limit_fails_the_stream() {
        let mut line = b"data: ".to_vec();
        line.resize(MAX_EVENT_BYTES + 1, b'a');

        let result = frames(vec![line]).await;

        assert_eq!(
            result.err().map(|failure| failure.detail),
            Some("sse event exceeds 64 MiB".to_owned()),
            "error"
        );
    }
}
