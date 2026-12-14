use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use tokio::sync::Notify;

const RUNNING: u8 = 0;
const CANCELLED: u8 = 1;
const IMMEDIATE: u8 = 2;

/// Shared cancellation flag of one turn or engine lifetime; clones observe the same flag.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<Inner>);

#[derive(Debug, Default)]
struct Inner {
    state: AtomicU8,
    notify: Notify,
}

impl CancelToken {
    /// Creates a token that is not cancelled.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Cancels the turn; later and pending [`cancelled`](Self::cancelled)
    /// calls complete.
    pub fn cancel(&self) {
        let _ =
            self.0
                .state
                .compare_exchange(RUNNING, CANCELLED, Ordering::AcqRel, Ordering::Acquire);
        self.0.notify.notify_waiters();
    }

    /// Cancels immediately for engine shutdown so process trees skip graceful signal waits.
    pub fn cancel_immediate(&self) {
        self.0.state.store(IMMEDIATE, Ordering::Release);
        self.0.notify.notify_waiters();
    }

    /// Whether [`cancel`](Self::cancel) or [`cancel_immediate`](Self::cancel_immediate) has been called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.state.load(Ordering::Acquire) != RUNNING
    }

    /// Whether cancellation was requested as an immediate shutdown.
    #[must_use]
    pub fn is_immediate(&self) -> bool {
        self.0.state.load(Ordering::Acquire) == IMMEDIATE
    }

    /// Completes once the token is cancelled.
    pub async fn cancelled(&self) {
        let notified = self.0.notify.notified();
        if !self.is_cancelled() {
            notified.await;
        }
    }
}
