use serde::{Deserialize, Serialize};

/// A model on the endpoint that serves it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelChoice {
    /// Endpoint id.
    pub endpoint_id: String,
    /// Model id on that endpoint.
    pub model: String,
}
