use lemma_core::wire::EnvVar;
use serde::{Deserialize, Serialize};

/// The content of `environment.json`, normalized and valid.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct StoredEnvironment {
    pub(super) extra_path: Vec<String>,
    pub(super) variables: Vec<EnvVar>,
}
