use serde::{Deserialize, Serialize};

use crate::model_param::ParamValue;

/// A session's switch and value for one request parameter, in the JSON form web clients keep
/// in `localStorage`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ParamState {
    /// State of a boolean parameter.
    Bool {
        /// Whether turns send the parameter.
        on: bool,
        /// Value to send.
        value: bool,
    },
    /// State of a parameter with discrete string choices.
    Choice {
        /// Whether turns send the parameter.
        on: bool,
        /// Chosen wire value.
        value: String,
    },
    /// State of an integer parameter.
    Int {
        /// Whether turns send the parameter.
        on: bool,
        /// Value to send.
        value: i64,
    },
    /// State of a floating-point parameter.
    Float {
        /// Whether turns send the parameter.
        on: bool,
        /// Value to send.
        value: f64,
    },
    /// State of a string list parameter.
    List {
        /// Whether turns send the parameter.
        on: bool,
        /// Items to send.
        value: Vec<String>,
    },
}

impl ParamState {
    pub(crate) fn is_on(&self) -> bool {
        match self {
            Self::Bool { on, .. }
            | Self::Choice { on, .. }
            | Self::Int { on, .. }
            | Self::Float { on, .. }
            | Self::List { on, .. } => *on,
        }
    }

    pub(crate) fn to_param_value(&self) -> ParamValue {
        match self {
            Self::Bool { value, .. } => ParamValue::Bool(*value),
            Self::Choice { value, .. } => ParamValue::Str(value.clone()),
            Self::Int { value, .. } => ParamValue::Int(*value),
            Self::Float { value, .. } => ParamValue::Float(*value),
            Self::List { value, .. } => ParamValue::Strings(value.clone()),
        }
    }
}
