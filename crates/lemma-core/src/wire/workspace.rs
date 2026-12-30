use serde::{Deserialize, Serialize};

/// A named directory in the engine's data directory that sessions can be bound to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Workspace {
    /// Name to display, unique among workspaces.
    pub name: String,
    /// Absolute path to bind sessions to.
    pub path: String,
}

/// A workspace to create.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateWorkspaceRequest {
    /// Name of up to 255 UTF-8 bytes that every supported system accepts as a directory name.
    pub name: String,
}

/// A workspace to delete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DeleteWorkspaceRequest {
    /// Name of the workspace.
    pub name: String,
}
