use lemma_core::wire::EnvVar;
use serde::{Deserialize, Serialize};

/// The content of `environment.json`, normalized and valid.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct StoredEnvironment {
    /// Id of the chosen shell; `None` picks the preferred one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) shell: Option<String>,
    pub(crate) extra_path: Vec<String>,
    pub(crate) variables: Vec<EnvVar>,
}
