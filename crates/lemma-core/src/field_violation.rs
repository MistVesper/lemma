use serde::{Deserialize, Serialize};

/// One request field that broke a rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FieldViolation {
    /// Field that broke the rule.
    pub field: Field,
    /// Rule the field broke.
    pub rule: FieldRule,
}

/// Request field named by a [`FieldViolation`]; `model_index` is the zero-based model row, and
/// `index` the zero-based row of the list that holds the field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum Field {
    /// Identifier of a custom provider.
    ProviderIdentifier,
    /// Base URL of a provider.
    ProviderBaseUrl,
    /// API format of a provider.
    ProviderApiFormat,
    /// Model ID of a model row.
    ModelId {
        /// Model row.
        model_index: i32,
    },
    /// Context window of a model row.
    ModelContextWindow {
        /// Model row.
        model_index: i32,
    },
    /// One parameter of a model row.
    ModelParam {
        /// Model row.
        model_index: i32,
        /// Parameter key such as `temperature`.
        param_key: String,
    },
    /// Title of a session.
    SessionTitle,
    /// Content of a message.
    MessageContent,
    /// Model chosen for a message or a connection check.
    Model,
    /// Name of a workspace.
    WorkspaceName,
    /// Shell that runs commands.
    EnvironmentShell,
    /// Directory added to `PATH`.
    EnvironmentPath {
        /// Row in the list of directories.
        index: i32,
    },
    /// Name of an environment variable.
    EnvironmentVariableKey {
        /// Row in the list of variables.
        index: i32,
    },
    /// Value of an environment variable.
    EnvironmentVariableValue {
        /// Row in the list of variables.
        index: i32,
    },
}

/// Rule named by a [`FieldViolation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FieldRule {
    /// The field is empty.
    Required,
    /// The field does not have the expected form.
    Malformed,
    /// The value lies outside its domain.
    OutOfRange,
    /// The value is already used, including a duplicate within the same request.
    Taken,
}

impl FieldViolation {
    /// Creates the violation of `rule` by `field`.
    #[must_use]
    pub fn new(field: Field, rule: FieldRule) -> Self {
        Self { field, rule }
    }
}
