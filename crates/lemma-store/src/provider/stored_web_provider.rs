use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::provider::web_provider_kind::WebProviderKind;

/// One web provider as kept in `providers.json`; `api_key` is plaintext.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct StoredWebProvider {
    pub(crate) id: Uuid,
    pub(crate) kind: WebProviderKind,
    pub(crate) api_key: String,
    pub(crate) enabled: bool,
    pub(crate) search_rank: i32,
    pub(crate) fetch_rank: i32,
}
