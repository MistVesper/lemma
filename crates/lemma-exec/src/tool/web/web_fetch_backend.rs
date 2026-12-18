use std::fmt::Debug;

use crate::tool::cancel_token::CancelToken;
use crate::tool::web::BoxWebFuture;

/// One provider capable of fetching a web page.
pub trait WebFetchBackend: Debug + Send + Sync {
    /// Returns the provider name included in normalized results.
    fn name(&self) -> &'static str;

    /// Fetches a URL and returns normalized result JSON, aborting when `cancel` fires.
    fn fetch<'exec>(&'exec self, url: String, cancel: &'exec CancelToken) -> BoxWebFuture<'exec>;
}
