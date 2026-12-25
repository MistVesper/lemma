use std::pin::Pin;

use bytes::Bytes;
use futures::{Stream, StreamExt};
use lemma_core::Failure;

/// Raw response body as a zero-copy byte stream.
pub type ByteStream = Pin<Box<dyn Stream<Item = Result<Bytes, Failure>> + Send>>;

/// Reads `stream` to its end.
///
/// # Errors
///
/// The [`Failure`] that ended `stream`.
pub async fn collect_bytes(mut stream: ByteStream) -> Result<Vec<u8>, Failure> {
    let mut out = Vec::new();
    while let Some(chunk) = stream.next().await {
        out.extend_from_slice(&chunk?);
    }
    Ok(out)
}
