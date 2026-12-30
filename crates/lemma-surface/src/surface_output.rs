use serde::{Deserialize, Serialize};

use crate::input_rejection::InputRejection;
use crate::step_detail::DetailPatch;
use crate::surface_effect::SurfaceEffect;
use crate::surface_status::SurfaceStatus;
use crate::turn_view::TurnView;

/// What one input changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SurfaceOutput {
    /// Change of the turn list; absent when every turn looks the same as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<TurnUpdate>,
    /// Everything shown around the turns.
    pub status: SurfaceStatus,
    /// Change of the inspected step; absent when it is unchanged or none is inspected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<DetailPatch>,
    /// Why the session did not take the input; absent when it did. The effects already tell the
    /// user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected: Option<InputRejection>,
    /// What the client does next, in order.
    pub effects: Vec<SurfaceEffect>,
}

/// A change of the turn list: the first `keep` turns stay, and `tail` replaces the rest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct TurnUpdate {
    /// Number of leading turns that are unchanged.
    pub keep: i32,
    /// Turns after them.
    pub tail: Vec<TurnView>,
}
