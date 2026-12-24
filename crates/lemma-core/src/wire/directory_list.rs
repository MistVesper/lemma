use serde::{Deserialize, Serialize};

/// A directory of the engine's host to list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ListDirectoriesRequest {
    /// Absolute path to list; absent lists the start place, which is the home directory or, on
    /// Windows, the home directory and the drives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// The directories a user can open from one place of the engine's host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ListDirectoriesReply {
    /// Path of the listed directory; absent for the list of drives and when the host lets no
    /// start place be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
    /// Path of the directory above `current`; absent at a file system root and when that
    /// directory cannot be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Directories in `current`, sorted by name regardless of case.
    pub entries: Vec<DirectoryEntry>,
}

/// One directory of a [`ListDirectoriesReply`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DirectoryEntry {
    /// Name to display.
    pub name: String,
    /// Absolute path.
    pub path: String,
}
