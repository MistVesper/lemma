use serde::{Deserialize, Serialize};

use crate::web_provider_kind::WebProviderKind;

/// One web provider whose settings were changed, as kept in `providers.json`; its API key is kept
/// in `auth.db`.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct StoredWebProvider {
    pub(crate) kind: WebProviderKind,
    pub(crate) enabled: bool,
    pub(crate) search_rank: i32,
    pub(crate) fetch_rank: i32,
}

impl StoredWebProvider {
    /// The settings of `kind` until they are changed: only the keyless native fetch is enabled,
    /// and both fallback orders follow [`WebProviderKind::ALL`].
    pub(crate) fn preset(kind: WebProviderKind) -> Self {
        let (enabled, rank) = match kind {
            WebProviderKind::Native => (true, 0),
            WebProviderKind::Exa => (false, 1),
            WebProviderKind::DeepSeek => (false, 2),
        };
        Self {
            kind,
            enabled,
            search_rank: rank,
            fetch_rank: rank,
        }
    }
}
