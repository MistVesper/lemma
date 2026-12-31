use serde::{Deserialize, Serialize};

use crate::model_param::ParamSurface;
use crate::param_state::ParamState;

/// A request parameter mounted on a model, paired with its state in a session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ParamControl {
    /// Canonical parameter key.
    pub name: String,
    /// Where and how clients show the parameter.
    pub meta: ParamControlMeta,
    /// Bounds, default, and state of the parameter's kind.
    #[serde(flatten)]
    pub variant: ParamControlVariant,
}

/// Presentation of a [`ParamControl`] from the parameter catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ParamControlMeta {
    /// Where clients show the parameter.
    pub surface: ParamSurface,
    /// Request field path shown in tooltips.
    pub wire: String,
    /// Group shown together; empty when the parameter stands alone.
    pub group: String,
}

/// Kind of a [`ParamControl`]; each `state` has the [`ParamState`] variant of the same name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ParamControlVariant {
    /// Boolean switch.
    Bool {
        /// Default value the model declares.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default_value: Option<bool>,
        /// Session state.
        #[cfg_attr(
            feature = "ts",
            ts(type = "{ kind: \"bool\", on: boolean, value: boolean }")
        )]
        state: ParamState,
    },
    /// Discrete string choice.
    Choice {
        /// Allowed wire values.
        values: Vec<String>,
        /// Default value the model declares.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default_value: Option<String>,
        /// Session state.
        #[cfg_attr(
            feature = "ts",
            ts(type = "{ kind: \"choice\", on: boolean, value: string }")
        )]
        state: ParamState,
    },
    /// Integer interval.
    Int {
        /// Inclusive lower bound, when bounded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<i64>,
        /// Inclusive upper bound, when bounded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<i64>,
        /// Step of the control.
        step: f64,
        /// Default value the model declares.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default_value: Option<i64>,
        /// Session state.
        #[cfg_attr(
            feature = "ts",
            ts(type = "{ kind: \"int\", on: boolean, value: number }")
        )]
        state: ParamState,
    },
    /// Floating-point interval.
    Float {
        /// Inclusive lower bound.
        min: f64,
        /// Inclusive upper bound.
        max: f64,
        /// Step of the control.
        step: f64,
        /// Default value the model declares.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default_value: Option<f64>,
        /// Session state.
        #[cfg_attr(
            feature = "ts",
            ts(type = "{ kind: \"float\", on: boolean, value: number }")
        )]
        state: ParamState,
    },
    /// Bounded string list.
    List {
        /// Maximum number of items.
        max_items: i32,
        /// Session state.
        #[cfg_attr(
            feature = "ts",
            ts(type = "{ kind: \"list\", on: boolean, value: Array<string> }")
        )]
        state: ParamState,
    },
}

impl ParamControl {
    /// Session state of the parameter.
    #[must_use]
    pub fn state(&self) -> &ParamState {
        match &self.variant {
            ParamControlVariant::Bool { state, .. }
            | ParamControlVariant::Choice { state, .. }
            | ParamControlVariant::Int { state, .. }
            | ParamControlVariant::Float { state, .. }
            | ParamControlVariant::List { state, .. } => state,
        }
    }
}

#[cfg(all(test, feature = "ts"))]
mod tests {
    use std::error::Error;

    use ts_rs::{Config, ExportError, TS};

    use crate::param_state::ParamState;

    use super::ParamControl;

    /// The TypeScript module of `T` without comments and layout.
    fn exported<T: TS + 'static>() -> Result<String, ExportError> {
        let module = T::export_to_string(&Config::new().with_large_int("number"))?;
        let code: String = module
            .split("/**")
            .map(|part| part.split_once("*/").map_or(part, |(_, code)| code))
            .collect();
        let words: Vec<_> = code.split_whitespace().collect();
        Ok(words
            .join(" ")
            .replace("\"kind\"", "kind")
            .replace(", }", " }"))
    }

    #[test]
    fn a_control_narrows_its_state_to_the_stored_state_of_its_kind() -> Result<(), Box<dyn Error>> {
        let state = exported::<ParamState>()?;
        let control = exported::<ParamControl>()?;

        let (_, states) = state
            .split_once("export type ParamState = ")
            .ok_or("no ParamState type")?;
        let kinds: Vec<_> = states.trim_end_matches(';').split(" | ").collect();
        assert_eq!(
            kinds,
            [
                r#"{ kind: "bool", on: boolean, value: boolean }"#,
                r#"{ kind: "choice", on: boolean, value: string }"#,
                r#"{ kind: "int", on: boolean, value: number }"#,
                r#"{ kind: "float", on: boolean, value: number }"#,
                r#"{ kind: "list", on: boolean, value: Array<string> }"#,
            ]
        );
        for kind in kinds {
            assert!(
                control.contains(&format!("state: {kind}")),
                "{kind}: {control}"
            );
        }
        for field in [
            "name: string, meta: ParamControlMeta",
            "min?: number, max?: number, step: number, defaultValue?: number",
            "maxItems: number",
        ] {
            assert!(control.contains(field), "{field}: {control}");
        }
        Ok(())
    }
}
