use serde::{Deserialize, Serialize};

use crate::input_rejection::InputRejection;

/// Whether the session takes a regeneration, another leaf, or a rewind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum EditAvailability {
    /// The session is loaded and idle, and this client controls it.
    Available,
    /// The session refuses them for this reason.
    Blocked(InputRejection),
}
