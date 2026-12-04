use std::collections::VecDeque;

use tokio::io::{AsyncRead, AsyncReadExt};

const KEPT_BYTES: usize = 16 * 1024;

/// The first and last `KEPT_BYTES` of a stream, counting what lies between.
#[derive(Debug, Default)]
pub(crate) struct OutputCapture {
    head: Vec<u8>,
    tail: VecDeque<u8>,
    omitted: usize,
}

impl OutputCapture {
    pub(crate) async fn read<R: AsyncRead + Unpin>(mut stream: Option<R>) -> Self {
        let mut capture = Self::default();
        let mut buf = [0_u8; 8192];
        while let Some(stream) = stream.as_mut()
            && let Ok(read @ 1..) = stream.read(&mut buf).await
        {
            capture.push(&buf[..read]);
        }
        capture
    }

    fn push(&mut self, bytes: &[u8]) {
        let (head, rest) = bytes.split_at((KEPT_BYTES - self.head.len()).min(bytes.len()));
        self.head.extend_from_slice(head);
        self.tail.extend(rest);
        let excess = self.tail.len().saturating_sub(KEPT_BYTES);
        self.tail.drain(..excess);
        self.omitted += excess;
    }

    pub(crate) fn into_text(self) -> String {
        let head = String::from_utf8_lossy(&self.head);
        let tail = Vec::from(self.tail);
        let tail = String::from_utf8_lossy(&tail);
        if self.omitted == 0 {
            format!("{head}{tail}")
        } else {
            format!("{head}\n[{} bytes omitted]\n{tail}", self.omitted)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_keeps_both_ends_and_counts_what_it_omits() {
        let mut whole = OutputCapture::default();
        whole.push(&[b'a'; KEPT_BYTES]);
        whole.push(&[b'b'; KEPT_BYTES]);
        let mut cut = OutputCapture::default();
        cut.push(&[b'a'; KEPT_BYTES + 10]);
        cut.push(&[b'b'; KEPT_BYTES]);
        cut.push(b"end");

        assert_eq!(whole.into_text(), format!("{}{}", "a".repeat(KEPT_BYTES), "b".repeat(KEPT_BYTES)), "kept whole");
        let tail = format!("{}end", "b".repeat(KEPT_BYTES - 3));
        assert_eq!(cut.into_text(), format!("{}\n[13 bytes omitted]\n{tail}", "a".repeat(KEPT_BYTES)), "kept ends");
    }
}
