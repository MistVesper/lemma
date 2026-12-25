use std::fmt::Debug;

use lemma_workspace::CancelToken;

use crate::web::web_search_backend::BoxWebFuture;

/// One provider capable of fetching a web page.
pub trait WebFetchBackend: Debug + Send + Sync {
    /// Returns the provider name included in normalized results.
    fn name(&self) -> &'static str;

    /// Fetches a URL and returns normalized result JSON, aborting when `cancel` fires.
    fn fetch<'exec>(&'exec self, url: String, cancel: &'exec CancelToken) -> BoxWebFuture<'exec>;
}
