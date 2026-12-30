use std::collections::VecDeque;
use std::str;

use tokio::io::{AsyncRead, AsyncReadExt};

const READ_BUF_BYTES: usize = 64 * 1024;
const KEPT_BYTES: usize = 32 * 1024;

#[derive(Debug, Default)]
pub(crate) struct OutputCapture {
    head: Vec<u8>,
    tail: VecDeque<u8>,
    omitted: usize,
}

impl OutputCapture {
    pub(crate) async fn read_into<R: AsyncRead + Unpin>(
        &mut self,
        mut stream: Option<R>,
        on_output: &(dyn Fn(&str) + Send + Sync),
    ) {
        let Some(mut reader) = stream.take() else {
            return;
        };
        let mut buf = vec![0_u8; READ_BUF_BYTES + 4];
        let mut pending_len = 0_usize;
        while let Ok(read @ 1..) = reader.read(&mut buf[pending_len..]).await {
            self.push(&buf[pending_len..pending_len + read]);
            let total = pending_len + read;
            match str::from_utf8(&buf[..total]) {
                Ok(valid) => {
                    on_output(valid);
                    pending_len = 0;
                }
                Err(err) if err.error_len().is_none() => {
                    let split = err.valid_up_to();
                    if split > 0
                        && let Ok(valid) = str::from_utf8(&buf[..split])
                    {
                        on_output(valid);
                    }
                    buf.copy_within(split..total, 0);
                    pending_len = total - split;
                }
                Err(_) => {
                    let incomplete = trailing_incomplete_utf8(&buf[..total]);
                    let emit_end = total - incomplete;
                    on_output(&String::from_utf8_lossy(&buf[..emit_end]));
                    buf.copy_within(emit_end..total, 0);
                    pending_len = incomplete;
                }
            }
        }
        if pending_len > 0 {
            on_output(&String::from_utf8_lossy(&buf[..pending_len]));
        }
    }

    fn push(&mut self, bytes: &[u8]) {
        let head_room = KEPT_BYTES - self.head.len();
        let (head, rest) = bytes.split_at(head_room.min(bytes.len()));
        self.head.extend_from_slice(head);
        self.tail.extend(rest);
        let excess = self.tail.len().saturating_sub(KEPT_BYTES);
        self.tail.drain(..excess);
        self.omitted += excess;
    }

    pub(crate) fn into_text(mut self) -> String {
        if self.omitted == 0 {
            self.head.extend(self.tail);
            return String::from_utf8_lossy(&self.head).into_owned();
        }
        let trim_head = trailing_incomplete_utf8(&self.head);
        if trim_head > 0 {
            self.head.truncate(self.head.len() - trim_head);
            self.omitted += trim_head;
        }
        let tail_vec = Vec::from(self.tail);
        let trim_tail = leading_orphaned_utf8(&tail_vec);
        self.omitted += trim_tail;
        let head = String::from_utf8_lossy(&self.head);
        let tail = String::from_utf8_lossy(&tail_vec[trim_tail..]);
        format!("{head}\n[{} bytes omitted]\n{tail}", self.omitted)
    }
}

fn trailing_incomplete_utf8(bytes: &[u8]) -> usize {
    let max_lookback = bytes.len().min(3);
    for len in 1..=max_lookback {
        let idx = bytes.len() - len;
        if (bytes[idx] & 0xc0) != 0x80 {
            return match str::from_utf8(&bytes[idx..]) {
                Err(err) if err.error_len().is_none() => len,
                _ => 0,
            };
        }
    }
    0
}

fn leading_orphaned_utf8(bytes: &[u8]) -> usize {
    let count = bytes
        .iter()
        .take(3)
        .take_while(|&&b| (b & 0xc0) == 0x80)
        .count();
    if count == 0 {
        return 0;
    }
    let after = &bytes[count..];
    if after.is_empty() || (after[0] & 0xc0) != 0x80 {
        count
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::pin::Pin;
    use std::sync::{Mutex, PoisonError};
    use std::task::{Context, Poll};

    use tokio::io::ReadBuf;

    use super::*;

    struct ChunkedReader {
        chunks: VecDeque<Vec<u8>>,
    }

    impl AsyncRead for ChunkedReader {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            if let Some(mut front) = self.chunks.pop_front() {
                let take = front.len().min(buf.remaining());
                buf.put_slice(&front[..take]);
                if take < front.len() {
                    front.drain(..take);
                    self.chunks.push_front(front);
                }
            }
            Poll::Ready(Ok(()))
        }
    }

    #[test]
    fn output_within_both_ends_is_kept_whole_even_when_utf8_straddles_kept_boundary() {
        let mut capture = OutputCapture::default();
        capture.push(&[b'a'; KEPT_BYTES - 1]);
        capture.push("中🦀tail".as_bytes());

        let text = capture.into_text();

        assert!(text.ends_with("a中🦀tail"), "straddled UTF-8 preserved");
        assert!(!text.contains('\u{FFFD}'), "no replacement character");
        assert!(!text.contains("omitted"), "no marker");
    }

    #[test]
    fn output_past_both_ends_aligns_utf8_char_boundaries_and_counts_omitted_bytes() {
        let mut capture = OutputCapture::default();
        let prefix = vec![b'a'; KEPT_BYTES - 2];
        capture.push(&prefix);
        capture.push("中文".as_bytes());
        capture.push(&[b'x'; 100]);
        capture.push("🦀".as_bytes());
        let suffix = vec![b'b'; KEPT_BYTES - 2];
        capture.push(&suffix);

        let text = capture.into_text();

        assert!(!text.contains('\u{FFFD}'), "no broken UTF-8 at boundaries");
        let total = prefix.len() + "中文".len() + 100 + "🦀".len() + suffix.len();
        let expected_omitted = total - (KEPT_BYTES - 2) - (KEPT_BYTES - 2);
        assert!(
            text.contains(&format!("[{expected_omitted} bytes omitted]")),
            "exact omitted count in {text}"
        );
    }

    #[tokio::test]
    async fn streaming_read_stitches_multibyte_utf8_split_across_single_byte_reads() {
        let original = "你好，世界！🦀 Rust 流式输出";
        let chunks = original.as_bytes().iter().map(|&b| vec![b]).collect();
        let reader = ChunkedReader { chunks };
        let emitted = Mutex::new(String::new());
        let mut capture = OutputCapture::default();

        capture
            .read_into(Some(reader), &|piece| {
                emitted
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push_str(piece);
            })
            .await;

        let streamed = emitted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        assert_eq!(streamed, original, "live chunks stitched without U+FFFD");
        assert_eq!(capture.into_text(), original, "final text matches");
    }

    #[tokio::test]
    async fn read_into_handles_none_invalid_utf8_trailing_bytes_and_large_chunks() {
        let emitted = Mutex::new(String::new());
        let record = |piece: &str| {
            emitted
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push_str(piece);
        };
        let mut none_cap = OutputCapture::default();
        none_cap.read_into::<ChunkedReader>(None, &record).await;
        assert!(none_cap.into_text().is_empty());

        let mut chunks = VecDeque::new();
        chunks.push_back(vec![b'o', b'k', 0xe4, 0xb8]);
        chunks.push_back(vec![0xad, 0xff, 0xe4]);
        chunks.push_back(vec![0xb8, 0xad, 0xe2]);
        chunks.push_back(vec![b'a'; READ_BUF_BYTES + 16]);
        chunks.push_back(vec![0xe4]);
        let reader = ChunkedReader { chunks };
        let mut capture = OutputCapture::default();
        capture.read_into(Some(reader), &record).await;

        let streamed = emitted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        assert!(streamed.starts_with("ok中\u{FFFD}"), "{streamed}");
        assert!(
            streamed.ends_with('\u{FFFD}'),
            "eof incomplete utf8 flushed"
        );
        assert_eq!(trailing_incomplete_utf8(&[0x80, 0x80, 0x80]), 0);
        assert_eq!(leading_orphaned_utf8(b"abc"), 0);
        assert_eq!(leading_orphaned_utf8(&[0x80, 0x80, 0x80, 0x80]), 0);

        let mut ascii_cap = OutputCapture::default();
        ascii_cap.push(&[b'a'; KEPT_BYTES * 2 + 16]);
        let text = ascii_cap.into_text();
        assert!(text.contains("[16 bytes omitted]"), "{text}");
    }
}
