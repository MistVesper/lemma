use std::collections::BTreeMap;
use std::fmt::{self, Debug};
use std::path::Path;
use std::sync::Arc;

use lemma_ai::LlmClient;
use lemma_core::{ModelChoice, format_endpoint_id, parse_endpoint_id};
use lemma_fs::JsonFile;
use lemma_http::HttpTransport;
use tokio::sync::Mutex;

use crate::auth_store::{self, AuthStore};
use crate::model_catalog::ModelCatalog;
use crate::provider_error::ProviderError;
use crate::provider_file::ProviderFile;
use crate::stored_provider::{StoredEndpoint, StoredProvider};
use crate::{preset, provider_model};

use super::create_input::CreateProviderInput;
use super::input_rules::{valid_base_url, valid_provider_id};
use super::provider_view::ProviderView;

/// Provider domain service over `providers.json`, which holds the settings of the model and web
/// providers, and `auth.db`, which holds their API keys. An update that fails to write either
/// file leaves memory unchanged and rolls the keys in `auth.db` back.
pub struct ProviderService {
    pub(super) settings: JsonFile<ProviderFile>,
    /// Locked by every read and update of `settings`, so that both files change as one.
    pub(super) credentials: Arc<Mutex<AuthStore>>,
    pub(super) client: LlmClient,
    pub(super) model_catalog: ModelCatalog,
}

impl Debug for ProviderService {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderService").finish_non_exhaustive()
    }
}

impl ProviderService {
    /// Opens `providers.json` and `auth.db` in `data_dir`. A missing file is created by the first
    /// update that needs it; until then built-in providers have their preset settings and no API
    /// keys.
    /// Model calls go through `client`. Downloads of the model registry go through
    /// `registry_transport` and start only with [`Self::start_catalog_refresh`]; until then new
    /// models get the metadata bundled with this build or cached in
    /// `cache/model_registry.json`, whichever is newer.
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
            model_catalog: ModelCatalog::new(data_dir, registry_transport),
        })
    }

    /// Starts refreshing the model catalog from models.dev in the background, now, two hours
    /// after each success, and ten minutes after each failure, until [`Self::close`] or the
    /// service is dropped. Starting again, or after [`Self::close`], does nothing.
    pub async fn start_catalog_refresh(&self) {
        self.model_catalog.start_refresh().await;
    }

    /// Cancels the background refresh of the model catalog, with a download in progress, without
    /// waiting for it to end; [`Self::close`] waits. The refresh cannot be started again.
    pub fn cancel_catalog_refresh(&self) {
        self.model_catalog.cancel_refresh();
    }

    /// Ends the background refresh of the model catalog: cancels a download in progress and waits
    /// for a cache write that has started. Every other method keeps working, and closing again is
    /// harmless.
    pub async fn close(&self) {
        self.model_catalog.close().await;
    }

    /// Lists built-in providers in catalog order, followed by custom providers in creation order.
    pub async fn list(&self) -> Vec<ProviderView> {
        self.list_with_default().await.0
    }

    /// Lists built-in providers in catalog order, followed by custom providers in creation order,
    /// together with the stored default model from the same snapshot.
    pub async fn list_with_default(&self) -> (Vec<ProviderView>, Option<ModelChoice>) {
        let credentials = self.credentials.lock().await;
        self.settings.peek(|file| {
            let builtin = preset::catalog()
                .iter()
                .map(|preset| ProviderView::builtin(preset, file, &credentials));
            let custom = file
                .providers
                .iter()
                .filter(|stored| preset::find(&stored.id).is_none())
                .map(|stored| ProviderView::custom(stored.clone(), &credentials));
            (builtin.chain(custom).collect(), file.default_model.clone())
        })
    }

    /// Stores `model` as the default for new sessions, or clears it when `None`.
    ///
    /// # Errors
    ///
    /// [`ProviderError::ModelRequired`] when `endpoint_id` or `model` is blank,
    /// [`ProviderError::NotFound`] when no such endpoint exists,
    /// [`ProviderError::ModelNotFound`] when the endpoint is disabled or does not offer an enabled
    /// model with that id, and [`ProviderError::Store`] when `providers.json` cannot be written.
    pub async fn set_default_model(&self, model: Option<ModelChoice>) -> Result<(), ProviderError> {
        let Some(choice) = model else {
            let mut transaction = self.begin().await;
            if transaction.file.default_model.is_none() {
                return Ok(());
            }
            transaction.file.default_model = None;
            return transaction.commit().await;
        };
        if choice.endpoint_id.trim().is_empty() || choice.model.trim().is_empty() {
            return Err(ProviderError::ModelRequired);
        }
        let (provider_id, api_format) =
            parse_endpoint_id(&choice.endpoint_id).ok_or(ProviderError::NotFound)?;
        let mut transaction = self.begin().await;
        let endpoint = transaction
            .file
            .endpoint(provider_id, api_format)
            .ok_or(ProviderError::NotFound)?;
        if !endpoint.enabled
            || !endpoint
                .models
                .iter()
                .any(|entry| entry.enabled && entry.id == choice.model)
        {
            return Err(ProviderError::ModelNotFound);
        }
        if transaction.file.default_model.as_ref() == Some(&choice) {
            return Ok(());
        }
        transaction.file.default_model = Some(choice);
        transaction.commit().await
    }

    /// Validates and stores a new custom provider with one enabled endpoint; a blank name stores
    /// the id.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Invalid`] listing every rule the input broke,
    /// [`ProviderError::ModelParamsInvalid`] for a capability or parameter no client can produce,
    /// [`ProviderError::IdentifierTaken`] when a built-in or custom provider has the id, and
    /// [`ProviderError::Store`] when `providers.json` or `auth.db` cannot be written.
    pub async fn create(&self, input: CreateProviderInput) -> Result<ProviderView, ProviderError> {
        let mut violations = Vec::new();
        if let Err(violation) = valid_provider_id(&input.id) {
            violations.push(violation);
        }
        let base_url = valid_base_url(&input.base_url).unwrap_or_else(|violation| {
            violations.push(violation);
            ""
        });
        let validated = provider_model::validate_models(input.models, input.api_format)?;
        violations.extend(validated.violations);
        if !violations.is_empty() {
            return Err(ProviderError::Invalid(violations));
        }
        let id = input.id;
        let endpoint = StoredEndpoint {
            enabled: true,
            base_url: base_url.to_owned(),
            api_path: input.api_path.trim().to_owned(),
            models: validated.models,
        };
        let mut transaction = self.begin().await;
        if preset::find(&id).is_some() || transaction.file.provider(&id).is_some() {
            return Err(ProviderError::IdentifierTaken);
        }
        transaction.file.providers.push(StoredProvider {
            id: id.clone(),
            name: name_or(&input.name, &id),
            endpoints: BTreeMap::from([(input.api_format, endpoint)]),
        });
        let endpoint_id = format_endpoint_id(&id, input.api_format);
        transaction.set_secret(
            auth_store::endpoint_credential_id(&endpoint_id),
            input.api_key,
        );
        transaction.commit_view(&id).await
    }

    /// Renames a provider; a blank name restores the preset name of a built-in provider, or the id
    /// of a custom one.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such provider exists and [`ProviderError::Store`] when
    /// `providers.json` cannot be written.
    pub async fn update_provider(
        &self,
        id: &str,
        name: &str,
    ) -> Result<ProviderView, ProviderError> {
        let fallback = preset::find(id).map_or(id, |preset| preset.name);
        let mut transaction = self.begin().await;
        transaction.file.provider_mut(id)?.name = name_or(name, fallback);
        transaction.commit_view(id).await
    }

    /// Restores a built-in provider to its preset: removes its entry from `providers.json` and the
    /// API keys of all its endpoints from `auth.db`.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such built-in provider exists and
    /// [`ProviderError::Store`] when `providers.json` or `auth.db` cannot be written.
    pub async fn reset(&self, id: &str) -> Result<ProviderView, ProviderError> {
        let preset = preset::find(id).ok_or(ProviderError::NotFound)?;
        let mut transaction = self.begin().await;
        let current = ProviderView::builtin(preset, &transaction.file, &transaction.credentials);
        if !current.resettable {
            return Ok(current);
        }
        transaction.file.providers.retain(|stored| stored.id != id);
        transaction.remove_endpoint_secrets(id);
        transaction.commit_view(id).await
    }

    /// Deletes a custom provider and the API keys of all its endpoints.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such custom provider exists and
    /// [`ProviderError::Store`] when `providers.json` or `auth.db` cannot be written.
    pub async fn delete(&self, id: &str) -> Result<(), ProviderError> {
        let mut transaction = self.begin().await;
        transaction.file.custom_mut(id)?;
        transaction.file.providers.retain(|stored| stored.id != id);
        transaction.remove_endpoint_secrets(id);
        transaction.commit().await
    }
}

fn name_or(name: &str, fallback: &str) -> String {
    let name = name.trim();
    if name.is_empty() { fallback } else { name }.to_owned()
}
