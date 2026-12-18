use std::fmt::{self, Debug};

use chrono::Utc;
use sqlx::types::Json;
use sqlx::{SqliteExecutor, SqlitePool};
use uuid::Uuid;

use lemma_core::{ApiFormat, Connector};

use crate::crypto;
use crate::db::DbPool;
use crate::provider::preset;
use crate::provider::provider_error::ProviderError;
use crate::provider::provider_model;
use crate::provider::provider_row::{self, ProviderRow, ProviderSource, ProviderTuple};

use super::create_input::CreateProviderInput;
use super::provider_view::ProviderView;

/// Provider domain service over a SQLite pool holding the `providers` and
/// `web_providers` tables.
pub struct ProviderService<C> {
    pub(super) db: SqlitePool,
    key: [u8; 32],
    pub(super) connector: C,
}

impl<C: Debug> Debug for ProviderService<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderService")
            .field("db", &self.db)
            .field("connector", &self.connector)
            .finish_non_exhaustive()
    }
}

impl<C: Connector> ProviderService<C> {
    /// Creates the service over a SQLite pool.
    #[must_use]
    pub fn new(db: DbPool, secret_key: &str, connector: C) -> Self {
        Self {
            db: db.0,
            key: crypto::derive_key(secret_key),
            connector,
        }
    }

    pub(super) fn seal_key(&self, plain: &str) -> Result<String, ProviderError> {
        if plain.is_empty() {
            return Ok(String::new());
        }
        crypto::seal(&self.key, plain).map_err(ProviderError::Crypto)
    }

    pub(super) fn open_key(&self, stored: &str) -> Result<String, ProviderError> {
        if stored.is_empty() {
            return Ok(String::new());
        }
        crypto::open(&self.key, stored).map_err(ProviderError::Crypto)
    }

    pub(super) fn view(&self, row: &ProviderRow) -> Result<Option<ProviderView>, ProviderError> {
        let (vendor, preset_modified) = match row.source {
            ProviderSource::Custom => (String::new(), false),
            ProviderSource::Predefined => {
                let Some(preset) = preset::find(&row.identifier) else {
                    return Ok(None);
                };
                (preset.vendor.to_owned(), preset.is_modified(row))
            }
        };
        Ok(Some(ProviderView {
            id: row.id,
            source: row.source,
            vendor,
            identifier: row.identifier.clone(),
            name: row.name.clone(),
            api_format: row.api_format,
            base_url: row.base_url.clone(),
            api_path: row.api_path.clone(),
            models_path: row.models_path.clone(),
            api_key: self.open_key(&row.api_key)?,
            models: row.models.clone(),
            enabled: row.enabled,
            preset_modified,
        }))
    }

    /// Lists predefined providers in catalog order, followed by custom providers in creation order.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Crypto`] when opening a stored key fails and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn list(&self) -> Result<Vec<ProviderView>, ProviderError> {
        let tuples = sqlx::query_as::<_, ProviderTuple>(
            "SELECT id, api_format, source, identifier, name, base_url,
                    api_key, api_path, models_path, models, enabled
             FROM providers
             ORDER BY created_at ASC, id ASC",
        )
        .fetch_all(&self.db)
        .await?;
        let rows: Vec<ProviderRow> = tuples
            .into_iter()
            .map(provider_row::from_tuple)
            .collect::<Result<_, _>>()?;
        let mut views: Vec<_> = rows
            .iter()
            .filter_map(|row| self.view(row).transpose())
            .collect::<Result<_, _>>()?;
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
    /// [`ProviderError::IdentifierInvalid`] for a non-ASCII or empty identifier,
    /// [`ProviderError::FieldsRequired`] for an empty base URL or blank model ID,
    /// [`ProviderError::BaseUrlInvalid`] for a non-HTTP(S) base URL,
    /// [`ProviderError::ModelParamsInvalid`] when a model parameter is invalid,
    /// [`ProviderError::IdentifierTaken`] when the custom identifier is taken,
    /// [`ProviderError::Crypto`] when sealing fails, and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn create(&self, input: CreateProviderInput) -> Result<ProviderView, ProviderError> {
        let identifier = input.identifier.trim();
        let name = input.name.trim();
        let name = if name.is_empty() { identifier } else { name };
        if identifier.is_empty() || !identifier.chars().all(|c| matches!(c, ' '..='~')) {
            return Err(ProviderError::IdentifierInvalid);
        }
        let base_url = valid_base_url(&input.base_url)?;
        let models = provider_model::validate_models(input.models, input.api_format)?;
        let sealed = self.seal_key(&input.api_key)?;
        let id = Uuid::new_v4();
        let api_path = input.api_path.trim().to_owned();
        let models_path = input.models_path.trim().to_owned();
        sqlx::query(
            "INSERT INTO providers (
                 id, api_format, source, identifier, name, base_url,
                 api_key, api_path, models_path, models, enabled, created_at
             )
             VALUES (?, ?, 'custom', ?, ?, ?, ?, ?, ?, ?, 1, ?)",
        )
        .bind(id)
        .bind(input.api_format.as_str())
        .bind(identifier)
        .bind(name)
        .bind(base_url)
        .bind(&sealed)
        .bind(&api_path)
        .bind(&models_path)
        .bind(Json(&models))
        .bind(Utc::now())
        .execute(&self.db)
        .await
        .map_err(|e| {
            if e.as_database_error()
                .is_some_and(|db_err| db_err.is_unique_violation())
            {
                ProviderError::IdentifierTaken
            } else {
                e.into()
            }
        })?;
        Ok(ProviderView {
            id,
            source: ProviderSource::Custom,
            vendor: String::new(),
            identifier: identifier.to_owned(),
            name: name.to_owned(),
            api_format: input.api_format,
            base_url: base_url.to_owned(),
            api_path,
            models_path,
            api_key: input.api_key,
            models,
            enabled: true,
            preset_modified: false,
        })
    }

    /// Deletes a custom provider.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such custom provider exists and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn delete(&self, id: Uuid) -> Result<(), ProviderError> {
        let deleted = sqlx::query("DELETE FROM providers WHERE id = ? AND source = 'custom'")
            .bind(id)
            .execute(&self.db)
            .await?;
        if deleted.rows_affected() == 0 {
            return Err(ProviderError::NotFound);
        }
        Ok(())
    }

    /// Returns the API format a stored provider was created with.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such provider exists and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn api_format(&self, id: Uuid) -> Result<ApiFormat, ProviderError> {
        Ok(self.find_row(id).await?.api_format)
    }

    pub(super) async fn find_row(&self, id: Uuid) -> Result<ProviderRow, ProviderError> {
        Self::find_row_with(&self.db, id).await
    }

    pub(super) async fn find_row_with<'exec, E: SqliteExecutor<'exec>>(
        executor: E,
        id: Uuid,
    ) -> Result<ProviderRow, ProviderError> {
        sqlx::query_as::<_, ProviderTuple>(
            "SELECT id, api_format, source, identifier, name, base_url,
                    api_key, api_path, models_path, models, enabled
             FROM providers
             WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(executor)
        .await?
        .map(provider_row::from_tuple)
        .transpose()?
        .ok_or(ProviderError::NotFound)
    }
}

pub(super) fn valid_base_url(raw: &str) -> Result<&str, ProviderError> {
    let base_url = raw.trim().trim_end_matches('/');
    if base_url.is_empty() {
        return Err(ProviderError::FieldsRequired);
    }
    let is_http = base_url
        .strip_prefix("https://")
        .or_else(|| base_url.strip_prefix("http://"))
        .is_some_and(|address| !address.is_empty() && !address.contains(char::is_whitespace));
    if !is_http {
        return Err(ProviderError::BaseUrlInvalid);
    }
    Ok(base_url)
}
