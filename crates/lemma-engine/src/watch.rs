use std::fmt::{self, Debug};
use std::future;
use std::mem;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use futures::stream::BoxStream;
use futures::{Stream, StreamExt};
use lemma_core::wire::WatchFrame;

/// A running watch, which merges what happens until its next batch is asked for.
///
/// Dropping it ends the watch, as [`Self::cancel`] does.
pub struct Watch(Mutex<WatchState>);

#[derive(Default)]
struct WatchState {
    /// `None` once the watch has ended.
    frames: Option<BoxStream<'static, WatchFrame>>,
    /// The [`Watch::next`] that found no batch ready.
    waiting: Option<Waker>,
}

impl Watch {
    pub(crate) fn new(frames: impl Stream<Item = WatchFrame> + Send + 'static) -> Self {
        Self(Mutex::new(WatchState {
            frames: Some(frames.boxed()),
            waiting: None,
        }))
    }

    /// Waits for the next batch; `None` once the watch has nothing left to deliver, was
    /// cancelled, or lost its engine to shutdown.
    ///
    /// Ask for one batch at a time. Dropping the returned future loses no events.
    pub async fn next(&self) -> Option<WatchFrame> {
        future::poll_fn(|cx| self.state().poll_next(cx)).await
    }

    /// Ends the watch and releases its session before returning, and wakes a [`Self::next`]
    /// in progress.
    pub fn cancel(&self) {
        let WatchState { frames, waiting } = mem::take(&mut *self.state());
        drop(frames);
        if let Some(waiting) = waiting {
            waiting.wake();
        }
    }

    fn state(&self) -> MutexGuard<'_, WatchState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Debug for Watch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Watch").finish_non_exhaustive()
    }
}

impl WatchState {
    fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Option<WatchFrame>> {
        let Some(frames) = &mut self.frames else {
            return Poll::Ready(None);
        };
        let polled = frames.poll_next_unpin(cx);
        match &polled {
            Poll::Ready(Some(_)) => {}
            Poll::Ready(None) => self.frames = None,
            Poll::Pending => self.waiting = Some(cx.waker().clone()),
        }
        polled
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use futures::{StreamExt, stream};
    use lemma_core::wire::WatchFrame;
    use tokio::task;

    use super::Watch;

    #[tokio::test]
    async fn cancelling_releases_the_watched_source_and_ends_a_waiting_next()
    -> Result<(), task::JoinError> {
        let source = Arc::new(());
        let held = Arc::clone(&source);
        let frames = stream::pending::<WatchFrame>().inspect(move |_| {
            let _ = &held;
        });
        let watch = Arc::new(Watch::new(frames));
        let waiting = task::spawn({
            let watch = Arc::clone(&watch);
            async move { watch.next().await }
        });
        task::yield_now().await;
        assert_eq!(Arc::strong_count(&source), 2, "the watch holds its source");

        watch.cancel();

        assert_eq!(Arc::strong_count(&source), 1, "released before returning");
        assert_eq!(waiting.await?, None);
        assert_eq!(watch.next().await, None, "a cancelled watch stays ended");
        Ok(())
    }

    #[tokio::test]
    async fn an_ended_watch_stays_ended() {
        let batch = WatchFrame::WatchSessionStatuses(Vec::new());
        let watch = Watch::new(stream::iter([batch.clone()]));

        assert_eq!(watch.next().await, Some(batch));
        assert_eq!(watch.next().await, None);
        assert_eq!(watch.next().await, None);
    }
}
