use lemma_core::wire::ServerFrame;
use lemma_workspace::CancelToken;
use tokio::sync::{Mutex, mpsc};
use tokio::task;

use crate::engine::Engine;
use crate::frame_multiplexer::FrameMultiplexer;

/// One web or desktop client that calls and watches an engine over lines of JSON, each a
/// [`ClientFrame`](lemma_core::wire::ClientFrame) or a [`ServerFrame`].
///
/// The host passes on every line the client sends and sends every line [`Self::next`] returns.
/// The connection ends when it is closed or dropped, when the engine shuts down, and when the
/// client breaks the protocol: with a line that is no frame, a `pull` or `cancel` of `false`,
/// or an id that is still in use. Its calls and watches end with it, and the sessions it
/// controls are free.
#[derive(Debug)]
pub struct ClientConnection {
    lines: mpsc::UnboundedSender<String>,
    frames: Mutex<mpsc::UnboundedReceiver<ServerFrame>>,
    closing: CancelToken,
}

impl ClientConnection {
    /// Connects a client to `engine`, on the Tokio runtime this is called in.
    ///
    /// # Panics
    ///
    /// Outside a Tokio runtime, such as in a synchronous Node-API function.
    #[must_use]
    pub fn open(engine: Engine) -> Self {
        let (lines, received) = mpsc::unbounded_channel();
        let (sender, frames) = mpsc::unbounded_channel();
        let closing = CancelToken::new();
        task::spawn(FrameMultiplexer::new(engine, sender).run(received, closing.clone()));
        Self {
            lines,
            frames: Mutex::new(frames),
            closing,
        }
    }

    /// Handles one line from the client; an ended connection ignores it.
    pub fn receive(&self, line: String) {
        let _ = self.lines.send(line);
    }

    /// Waits for the next line to send to the client; `None` once the connection has ended.
    /// Dropping the returned future loses no line.
    pub async fn next(&self) -> Option<String> {
        let frame = self.frames.lock().await.recv().await?;
        match serde_json::to_string(&frame) {
            Ok(line) => Some(line),
            Err(err) => {
                tracing::error!(error = %err, "failed to serialize server frame");
                self.close();
                None
            }
        }
    }

    /// Ends the connection with its calls and watches.
    pub fn close(&self) {
        self.closing.cancel();
    }
}
