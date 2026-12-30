use std::fmt::{self, Debug};
use std::future;
use std::sync::{Mutex, PoisonError};
use std::task::{Context, Poll};

use futures::stream::BoxStream;
use futures::{Stream, StreamExt};
use lemma_core::wire::WatchFrame;

/// A running watch, which merges what happens until its next batch of type `T` is asked for.
///
/// Dropping it ends the watch and releases its session.
pub struct Watch<T = WatchFrame>(Mutex<Option<BoxStream<'static, T>>>);

impl<T: 'static> Watch<T> {
    pub(crate) fn new(frames: impl Stream<Item = T> + Send + 'static) -> Self {
        Self(Mutex::new(Some(frames.boxed())))
    }

    /// The same watch with every batch passed through `wrap`.
    pub(crate) fn map<U>(self, wrap: impl FnMut(T) -> U + Send + 'static) -> Watch<U> {
        let running = self.0.into_inner().unwrap_or_else(PoisonError::into_inner);
        Watch(Mutex::new(running.map(|frames| frames.map(wrap).boxed())))
    }

    /// Waits for the next batch; `None` once the watch has nothing left to deliver or lost
    /// its engine to shutdown.
    ///
    /// Ask for one batch at a time. Dropping the returned future loses no events.
    pub async fn next(&self) -> Option<T> {
        future::poll_fn(|cx| self.poll_next(cx)).await
    }

    fn poll_next(&self, cx: &mut Context<'_>) -> Poll<Option<T>> {
        let mut running = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(frames) = running.as_mut() else {
            return Poll::Ready(None);
        };
        let polled = frames.poll_next_unpin(cx);
        if let Poll::Ready(None) = polled {
            *running = None;
        }
        polled
    }
}

impl<T> Debug for Watch<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Watch").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use futures::{StreamExt, stream};
    use lemma_core::wire::{SessionListFrame, WatchFrame};

    use super::Watch;

    #[tokio::test]
    async fn dropping_a_watch_releases_the_watched_source() {
        let source = Arc::new(());
        let held = Arc::clone(&source);
        let frames = stream::pending::<WatchFrame>().inspect(move |_| {
            let _ = &held;
        });
        let watch = Watch::new(frames);
        assert!(futures::poll!(Box::pin(watch.next())).is_pending());
        assert_eq!(Arc::strong_count(&source), 2, "the watch holds its source");

        drop(watch);

        assert_eq!(Arc::strong_count(&source), 1);
    }

    #[tokio::test]
    async fn an_ended_watch_stays_ended() {
        let batch = WatchFrame::WatchSessions(SessionListFrame {
            reset: true,
            sessions: Vec::new(),
            deleted: Vec::new(),
        });
        let watch = Watch::new(stream::iter([batch.clone()]));

        assert_eq!(watch.next().await, Some(batch));
        assert_eq!(watch.next().await, None);
        assert_eq!(watch.next().await, None);
    }
}
