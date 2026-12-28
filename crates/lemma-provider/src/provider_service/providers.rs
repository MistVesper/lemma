use std::fmt::{self, Debug};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use lemma_ai::LlmClient;
use lemma_fs::JsonFile;
use lemma_http::HttpTransport;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::auth_store::{self, AuthStore};
use crate::model_registry::ModelRegistry;
use crate::provider_error::ProviderError;
use crate::provider_file::ProviderFile;
use crate::stored_provider::{ProviderSource, StoredFormat, StoredProvider};
use crate::{preset, provider_model};

use super::create_input::CreateProviderInput;
use super::input_rules::{valid_base_url, valid_identifier};
use super::provider_view::ProviderView;

/// Provider domain service over `providers.json`, which holds the settings of the model and web
/// providers, and `auth.db`, which holds their API keys. An update that fails to write either
/// file leaves memory unchanged and rolls the key in `auth.db` back.
pub struct ProviderService {
    pub(super) settings: JsonFile<ProviderFile>,
    /// Locked by every read and update of `settings`, so that both files change as one.
    pub(super) credentials: Arc<Mutex<AuthStore>>,
    pub(super) client: LlmClient,
    pub(super) registry_transport: HttpTransport,
    pub(super) model_registry: Mutex<Option<(Instant, Arc<ModelRegistry>)>>,
}

impl Debug for ProviderService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderService").finish_non_exhaustive()
    }
}

impl ProviderService {
    /// Opens `providers.json` and `auth.db` in `data_dir`; a missing `providers.json` holds no
    /// providers, and a missing `auth.db` holds no API keys and is created with the first one.
    /// Model calls go through `client`, and downloads of the model registry through
    /// `registry_transport`.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Store`] naming the file that cannot be read or
    /// parsed; its content is left as it was.
    pub fn open(
        data_dir: &Path,
        client: LlmClient,
        registry_transport: HttpTransport,
    ) -> Result<Self, ProviderError> {
        Ok(Self {
            settings: JsonFile::open(data_dir.join("providers.json"))?,
            credentials: Arc::new(Mutex::new(AuthStore::open(data_dir.join("auth.db"))?)),
            client,
            registry_transport,
            model_registry: Mutex::new(None),
        })
    }

    /// Lists predefined providers in catalog order, followed by custom providers in creation order.
    pub async fn list(&self) -> Vec<ProviderView> {
        let credentials = self.credentials.lock().await;
        let mut views: Vec<_> = self.settings.peek(|settings| {
            let stored = settings.providers.iter();
            stored
                .filter_map(|provider| {
                    let id = auth_store::provider_credential_id(provider.id);
                    view(provider, credentials.secret(&id))
                })
                .collect()
        });
        drop(credentials);
        views.sort_by_key(|view| match view.source {
            ProviderSource::Predefined => (0, preset::catalog_index(&view.identifier).unwrap_or(0)),
            ProviderSource::Custom => (1, 0),
        });
        views
    }

    /// Validates and stores a new custom provider; a blank name stores the identifier.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Invalid`] listing every rule the input broke,
    /// [`ProviderError::ModelParamsInvalid`] for a parameter no client can produce,
    /// [`ProviderError::IdentifierTaken`] when the custom identifier is taken, and
    /// [`ProviderError::Store`] when `providers.json` or `auth.db` cannot be written.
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
            source: ProviderSource::Custom,
            identifier: identifier.to_owned(),
            name: name.to_owned(),
            enabled: true,
            active: StoredFormat {
                api_format: input.api_format,
                base_url: base_url.to_owned(),
                api_path: input.api_path.trim().to_owned(),
                models_path: input.models_path.trim().to_owned(),
                models: validated.models,
            },
            inactive: Vec::new(),
        };
        let mut transaction = self.begin().await;
        let providers = &mut transaction.file.providers;
        if providers.iter().any(|other| {
            other.source == ProviderSource::Custom && other.identifier == provider.identifier
        }) {
            return Err(ProviderError::IdentifierTaken);
        }
        let created = view(&provider, input.api_key.clone()).ok_or(ProviderError::NotFound)?;
        let credential_id = auth_store::provider_credential_id(provider.id);
        providers.push(provider);
        transaction.set_secret(credential_id, input.api_key);
        transaction.commit().await?;
        Ok(created)
    }

    /// Deletes a custom provider and its API key.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such custom provider exists and
    /// [`ProviderError::Store`] when `providers.json` or `auth.db` cannot be written.
    pub async fn delete(&self, id: Uuid) -> Result<(), ProviderError> {
        let mut transaction = self.begin().await;
        let providers = &mut transaction.file.providers;
        let index = providers
            .iter()
            .position(|provider| provider.id == id && provider.source == ProviderSource::Custom)
            .ok_or(ProviderError::NotFound)?;
        providers.remove(index);
        transaction.set_secret(auth_store::provider_credential_id(id), String::new());
        transaction.commit().await
    }
}

pub(super) fn view(provider: &StoredProvider, api_key: String) -> Option<ProviderView> {
    let active = &provider.active;
    let (formats, preset_modified) = match provider.source {
        ProviderSource::Custom => (vec![active.api_format], false),
        ProviderSource::Predefined => {
            let preset = preset::find(&provider.identifier)?;
            let formats = preset.formats().map(|format| format.api_format).collect();
            (formats, preset.is_modified(provider))
        }
    };
    Some(ProviderView {
        id: provider.id,
        source: provider.source,
        identifier: provider.identifier.clone(),
        name: provider.name.clone(),
        formats,
        api_format: active.api_format,
        base_url: active.base_url.clone(),
        api_path: active.api_path.clone(),
        models_path: active.models_path.clone(),
        api_key,
        models: active.models.clone(),
        enabled: provider.enabled,
        preset_modified,
    })
}
