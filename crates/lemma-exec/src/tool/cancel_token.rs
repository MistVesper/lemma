use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio_util::sync::CancellationToken;

/// Shared cancellation of one turn or engine lifetime; clones observe the same state.
///
/// A [`CancellationToken`] plus the immediate mode that engine shutdown sets so
/// process trees skip graceful signal waits.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    token: CancellationToken,
    immediate: Arc<AtomicBool>,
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
        self.token.cancel();
    }

    /// Cancels immediately for engine shutdown so process trees skip graceful signal waits.
    pub fn cancel_immediate(&self) {
        self.immediate.store(true, Ordering::Release);
        self.token.cancel();
    }

    /// Whether [`cancel`](Self::cancel) or [`cancel_immediate`](Self::cancel_immediate) has been called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// Whether cancellation was requested as an immediate shutdown.
    #[must_use]
    pub fn is_immediate(&self) -> bool {
        self.immediate.load(Ordering::Acquire)
    }

    /// Completes once the token is cancelled.
    pub async fn cancelled(&self) {
        self.token.cancelled().await;
    }
}
