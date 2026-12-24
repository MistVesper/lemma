use std::collections::HashMap;

use futures::future::{self, AbortHandle, Abortable, Aborted, BoxFuture};
use futures::stream::FuturesUnordered;
use futures::{FutureExt, StreamExt};
use lemma_core::Failure;
use lemma_core::wire::{ClientFrame, Reply, ServerFrame};
use lemma_exec::tool::CancelToken;
use thiserror::Error;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::agent::ConnectionId;
use crate::engine::Engine;
use crate::watch::Watch;

/// Runs the calls and watches of one client side by side in one task, and frees the sessions
/// the client controls when dropped.
pub(crate) struct FrameMultiplexer {
    engine: Engine,
    connection: ConnectionId,
    frames: UnboundedSender<ServerFrame>,
    /// Calls and watches whose last frame has not been sent, by the id the client chose.
    active: HashMap<i64, Operation>,
    /// Resolves to the last frame of each operation.
    running: FuturesUnordered<Abortable<BoxFuture<'static, LastFrame>>>,
}

struct Operation {
    abort: AbortHandle,
    /// Batches the client has asked for; `None` for a call.
    pulls: Option<UnboundedSender<()>>,
}

struct LastFrame {
    id: i64,
    frame: ServerFrame,
}

#[derive(Debug, Error)]
enum ProtocolViolation {
    #[error("malformed frame: {0}")]
    Malformed(#[from] serde_json::Error),
    #[error("frame with a false `pull` or `cancel`")]
    FalseFlag,
    #[error("id {0} is still in use")]
    IdInUse(i64),
}

impl FrameMultiplexer {
    pub(crate) fn new(engine: Engine, frames: UnboundedSender<ServerFrame>) -> Self {
        Self {
            connection: engine.connect(),
            engine,
            frames,
            active: HashMap::new(),
            running: FuturesUnordered::new(),
        }
    }

    /// Handles `lines` until they or the engine end, `closing` is cancelled, or one of them
    /// breaks the protocol. Returning drops whatever still runs.
    pub(crate) async fn run(mut self, mut lines: UnboundedReceiver<String>, closing: CancelToken) {
        let shutdown = self.engine.shutdown_token();
        loop {
            tokio::select! {
                biased;
                () = shutdown.cancelled() => return,
                () = closing.cancelled() => return,
                Some(ended) = self.running.next() => self.finish(ended),
                line = lines.recv() => {
                    let Some(line) = line else { return };
                    if let Err(violation) = self.handle(&line) {
                        tracing::warn!(%violation, "client connection closed");
                        return;
                    }
                }
            }
        }
    }

    fn handle(&mut self, line: &str) -> Result<(), ProtocolViolation> {
        match serde_json::from_str(line)? {
            ClientFrame::Call { id, request } => {
                self.require_unused(id)?;
                let answer = self.engine.call_as(self.connection, request);
                self.start(id, None, answer.map(move |answer| answered(id, answer)));
            }
            ClientFrame::Watch { id, request } => {
                self.require_unused(id)?;
                match self.engine.watch_as(self.connection, request) {
                    Ok(watch) => self.start_watch(id, watch),
                    Err(error) => self.send(ServerFrame::Error { id, error }),
                }
            }
            ClientFrame::Pull { id, pull: true } => {
                let operation = self.active.get(&id);
                if let Some(pulls) = operation.and_then(|operation| operation.pulls.as_ref()) {
                    let _ = pulls.send(());
                }
            }
            ClientFrame::Cancel { id, cancel: true } => {
                if let Some(operation) = self.active.remove(&id) {
                    operation.abort.abort();
                }
            }
            ClientFrame::Pull { pull: false, .. } | ClientFrame::Cancel { cancel: false, .. } => {
                return Err(ProtocolViolation::FalseFlag);
            }
        }
        Ok(())
    }

    fn require_unused(&self, id: i64) -> Result<(), ProtocolViolation> {
        if self.active.contains_key(&id) {
            return Err(ProtocolViolation::IdInUse(id));
        }
        Ok(())
    }

    /// Starts delivering `watch`, whose request counts as its first pull.
    fn start_watch(&mut self, id: i64, watch: Watch) {
        let (pulls, pulled) = mpsc::unbounded_channel();
        let _ = pulls.send(());
        let delivery = deliver(id, watch, pulled, self.frames.clone());
        self.start(id, Some(pulls), delivery);
    }

    fn start(
        &mut self,
        id: i64,
        pulls: Option<UnboundedSender<()>>,
        last_frame: impl Future<Output = ServerFrame> + Send + 'static,
    ) {
        let last_frame = last_frame.map(move |frame| LastFrame { id, frame });
        let (last_frame, abort) = future::abortable(last_frame.boxed());
        self.running.push(last_frame);
        self.active.insert(id, Operation { abort, pulls });
    }

    /// Frees the id before the client can learn that it may use it again.
    fn finish(&mut self, ended: Result<LastFrame, Aborted>) {
        if let Ok(LastFrame { id, frame }) = ended {
            self.active.remove(&id);
            self.send(frame);
        }
    }

    fn send(&self, frame: ServerFrame) {
        let _ = self.frames.send(frame);
    }
}

impl Drop for FrameMultiplexer {
    fn drop(&mut self) {
        self.engine.disconnect(self.connection);
    }
}

fn answered(id: i64, answer: Result<Reply, Failure>) -> ServerFrame {
    match answer {
        Ok(reply) => ServerFrame::Result {
            id,
            result: Box::new(reply),
        },
        Err(error) => ServerFrame::Error { id, error },
    }
}

/// Asks `watch` for one batch per pull, so that its events merge while the client is busy.
async fn deliver(
    id: i64,
    watch: Watch,
    mut pulled: UnboundedReceiver<()>,
    frames: UnboundedSender<ServerFrame>,
) -> ServerFrame {
    while pulled.recv().await.is_some()
        && let Some(batch) = watch.next().await
    {
        let _ = frames.send(ServerFrame::Batch { id, batch });
    }
    ServerFrame::End { id, end: true }
}
