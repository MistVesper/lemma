use serde::{Deserialize, Serialize};

/// What the commands that tools run find in their environment besides that of the host.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Environment {
    /// Directories searched for executables before those in `PATH`, in search order.
    pub extra_path: Vec<String>,
    /// Variables that are set, replacing those of the host.
    pub variables: Vec<EnvVar>,
}

/// One variable of an [`Environment`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct EnvVar {
    /// Name of ASCII letters, digits, and underscores that does not start with a digit.
    pub key: String,
    /// Plaintext value, kept as entered.
    pub value: String,
}

/// The whole new [`Environment`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpdateEnvironmentRequest {
    /// Directories searched for executables before those in `PATH`, in search order.
    pub extra_path: Vec<String>,
    /// Variables to set, with unique names.
    pub variables: Vec<EnvVar>,
}
