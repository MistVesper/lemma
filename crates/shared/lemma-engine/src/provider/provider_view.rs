use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::ApiFormat;

/// Predefined providers list before custom ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type)]
#[sqlx(rename_all = "lowercase")]
pub enum ProviderSource {
    Predefined,
    Custom,
}

/// A provider with its plaintext API key, empty when unset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderView {
    pub id: Uuid,
    pub source: ProviderSource,
    pub identifier: String,
    pub name: String,
    /// The format of a custom provider, or the default format of a predefined one.
    pub api_format: ApiFormat,
    /// The formats a predefined provider serves; empty for a custom one.
    pub api_formats: Vec<ApiFormat>,
    pub base_url: String,
    pub api_path: String,
    pub models_path: String,
    pub models: Vec<ProviderModel>,
    pub api_key: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderModel {
    pub id: String,
    pub tool_calling: bool,
}

/// A blank name stores the identifier.
#[derive(Debug)]
pub struct CreateCustomInput {
    pub api_format: ApiFormat,
    pub identifier: String,
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub api_path: String,
    pub models_path: String,
    pub models: Vec<ProviderModel>,
}

/// `None` keeps a field; a blank name stores the identifier and an empty key clears the key.
#[derive(Debug, Default)]
pub struct UpdateCustomInput {
    pub name: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub api_path: Option<String>,
    pub models_path: Option<String>,
    pub enabled: Option<bool>,
    pub models: Option<Vec<ProviderModel>>,
}

/// `None` keeps a field; an empty key clears the key, which an enabled provider refuses.
#[derive(Debug, Default)]
pub struct UpdatePredefinedInput {
    pub api_key: Option<String>,
    pub enabled: Option<bool>,
    pub default_api_format: Option<ApiFormat>,
}
