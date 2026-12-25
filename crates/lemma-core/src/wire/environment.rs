use serde::{Deserialize, Serialize};

/// The shell that runs the commands of tools, and what they find in their environment besides
/// that of the host.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Environment {
    /// Chosen shell; absent when the engine picks the first of `available_shells`, also because
    /// the chosen one is no longer installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<String>,
    /// Id of the shell that runs commands.
    pub resolved_shell: String,
    /// Shells installed on the engine's host, the preferred one first.
    pub available_shells: Vec<ShellOption>,
    /// Directories searched for executables before those in `PATH`, in search order.
    pub extra_path: Vec<String>,
    /// Variables that are set, replacing those of the host.
    pub variables: Vec<EnvVar>,
}

/// One installed shell of an [`Environment`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ShellOption {
    /// Identifier such as `pwsh` or `bash`.
    pub id: String,
    /// Name to display.
    pub label: String,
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

/// The whole new settings of the [`Environment`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpdateEnvironmentRequest {
    /// Id of an installed shell; absent or blank lets the engine pick one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<String>,
    /// Directories searched for executables before those in `PATH`, in search order.
    pub extra_path: Vec<String>,
    /// Variables to set, with unique names.
    pub variables: Vec<EnvVar>,
}
