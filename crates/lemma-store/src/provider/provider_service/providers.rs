use std::fmt::{self, Debug};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use tokio::sync::Mutex;
use uuid::Uuid;

use lemma_core::{Connector, ContextWindowRegistry};

use crate::crypto;
use crate::json_file::JsonFile;
use crate::provider::preset;
use crate::provider::provider_error::ProviderError;
use crate::provider::provider_file::ProviderFile;
use crate::provider::provider_model;
use crate::provider::stored_provider::{ProviderSource, StoredProvider};

use super::create_input::CreateProviderInput;
use super::input_rules::{valid_base_url, valid_identifier};
use super::provider_view::ProviderView;

/// Provider domain service over `providers.json`, which holds the model and web
/// providers.
pub struct ProviderService<C> {
    pub(super) settings: JsonFile<ProviderFile>,
    key: [u8; 32],
    pub(super) connector: C,
    pub(super) context_windows: Mutex<Option<(Instant, Arc<ContextWindowRegistry>)>>,
}

impl<C: Debug> Debug for ProviderService<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderService")
            .field("connector", &self.connector)
            .finish_non_exhaustive()
    }
}

impl<C: Connector> ProviderService<C> {
    /// Opens `providers.json` in `data_dir`; a missing file holds no providers.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Store`] naming the file when it cannot be read or
    /// parsed; the file is left as it was.
    pub fn open(data_dir: &Path, secret_key: &str, connector: C) -> Result<Self, ProviderError> {
        Ok(Self {
            settings: JsonFile::open(data_dir.join("providers.json"))?,
            key: crypto::derive_key(secret_key),
            connector,
            context_windows: Mutex::new(None),
        })
    }

    pub(super) fn seal_key(&self, plain: &str) -> Result<String, ProviderError> {
        if plain.is_empty() {
            return Ok(String::new());
        }
        crypto::seal(&self.key, plain).map_err(ProviderError::Seal)
    }

    pub(super) fn open_key(&self, stored: &str) -> Result<String, ProviderError> {
        if stored.is_empty() {
            return Ok(String::new());
        }
        crypto::open(&self.key, stored).map_err(ProviderError::KeyUnreadable)
    }

    pub(super) fn view(
        &self,
        provider: &StoredProvider,
    ) -> Result<Option<ProviderView>, ProviderError> {
        let (vendor, preset_modified) = match provider.source {
            ProviderSource::Custom => (String::new(), false),
            ProviderSource::Predefined => {
                let Some(preset) = preset::find(&provider.identifier) else {
                    return Ok(None);
                };
                (preset.vendor.to_owned(), preset.is_modified(provider))
            }
        };
        Ok(Some(ProviderView {
            id: provider.id,
            source: provider.source,
            vendor,
            identifier: provider.identifier.clone(),
            name: provider.name.clone(),
            api_format: provider.api_format,
            base_url: provider.base_url.clone(),
            api_path: provider.api_path.clone(),
            models_path: provider.models_path.clone(),
            api_key: self.open_key(&provider.api_key)?,
            models: provider.models.clone(),
            enabled: provider.enabled,
            preset_modified,
        }))
    }

    /// Lists predefined providers in catalog order, followed by custom providers in creation order.
    ///
    /// # Errors
    ///
    /// [`ProviderError::KeyUnreadable`] when opening a stored key fails.
    pub async fn list(&self) -> Result<Vec<ProviderView>, ProviderError> {
        let mut views: Vec<_> = self
            .settings
            .read(|settings| {
                settings
                    .providers
                    .iter()
                    .filter_map(|provider| self.view(provider).transpose())
                    .collect::<Result<_, _>>()
            })
            .await?;
        views.sort_by_key(|view| match view.source {
            ProviderSource::Predefined => (0, preset::catalog_index(&view.identifier).unwrap_or(0)),
            ProviderSource::Custom => (1, 0),
        });
        Ok(views)
    }

    /// Validates and stores a new custom provider; a blank name stores the identifier.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Invalid`] listing every rule the input broke,
    /// [`ProviderError::ModelParamsInvalid`] for a parameter no client can produce,
    /// [`ProviderError::IdentifierTaken`] when the custom identifier is taken,
    /// [`ProviderError::Seal`] when sealing fails, and
    /// [`ProviderError::Store`] when `providers.json` cannot be written.
    pub async fn create(&self, input: CreateProviderInput) -> Result<ProviderView, ProviderError> {
        let mut violations = Vec::new();
        let identifier = valid_identifier(&input.identifier).unwrap_or_else(|violation| {
            violations.push(violation);
            ""
        });
        let base_url = valid_base_url(&input.base_url).unwrap_or_else(|violation| {
            violations.push(violation);
            ""
        });
        let validated = provider_model::validate_models(input.models, input.api_format)?;
        violations.extend(validated.violations);
        if !violations.is_empty() {
            return Err(ProviderError::Invalid(violations));
        }
        let name = input.name.trim();
        let name = if name.is_empty() { identifier } else { name };
        let provider = StoredProvider {
            id: Uuid::new_v4(),
            api_format: input.api_format,
            source: ProviderSource::Custom,
            identifier: identifier.to_owned(),
            name: name.to_owned(),
            base_url: base_url.to_owned(),
            api_key: self.seal_key(&input.api_key)?,
            api_path: input.api_path.trim().to_owned(),
            models_path: input.models_path.trim().to_owned(),
            models: validated.models,
            enabled: true,
        };
        let created = self
            .settings
            .update(|settings| {
                if settings.providers.iter().any(|other| {
                    other.source == ProviderSource::Custom
                        && other.identifier == provider.identifier
                }) {
                    return Err(ProviderError::IdentifierTaken);
                }
                settings.providers.push(provider.clone());
                Ok(provider)
            })
            .await?;
        self.view(&created)?.ok_or(ProviderError::NotFound)
    }

    /// Deletes a custom provider.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such custom provider exists and
    /// [`ProviderError::Store`] when `providers.json` cannot be written.
    pub async fn delete(&self, id: Uuid) -> Result<(), ProviderError> {
        self.settings
            .update(|settings| {
                let index = settings
                    .providers
                    .iter()
                    .position(|provider| {
                        provider.id == id && provider.source == ProviderSource::Custom
                    })
                    .ok_or(ProviderError::NotFound)?;
                settings.providers.remove(index);
                Ok(())
            })
            .await
    }
}
