use std::fmt::{self, Debug};

use chrono::Utc;
use sqlx::SqlitePool;
use sqlx::types::Json;
use uuid::Uuid;

use crate::model::{ApiFormat, Connector};
use crate::provider::{
    CreateCustomInput, ProviderError, ProviderModel, ProviderSource, ProviderView, UpdateCustomInput, crypto, preset,
};

/// The `providers` and `web_providers` tables. API keys are sealed under a key derived from the
/// secret key; the connector binds providers to adapters and lists their models.
pub struct ProviderService<C> {
    pub(super) db: SqlitePool,
    key: [u8; 32],
    pub(super) connector: C,
}

#[derive(sqlx::FromRow)]
pub(super) struct ProviderRow {
    pub(super) id: Uuid,
    pub(super) api_format: ApiFormat,
    pub(super) source: ProviderSource,
    pub(super) identifier: String,
    pub(super) name: String,
    pub(super) base_url: String,
    pub(super) api_key: String,
    pub(super) api_path: String,
    pub(super) models_path: String,
    #[sqlx(json)]
    pub(super) models: Vec<ProviderModel>,
    pub(super) enabled: bool,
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
    pub fn new(db: SqlitePool, secret_key: &str, connector: C) -> Self {
        Self { db, key: crypto::derive_key(secret_key), connector }
    }

    /// Predefined providers first, then custom providers in creation order.
    pub async fn list(&self) -> Result<Vec<ProviderView>, ProviderError> {
        self.insert_missing_predefined().await?;
        let query = sqlx::query_as("SELECT * FROM providers ORDER BY created_at ASC, id ASC");
        let rows: Vec<ProviderRow> = query.fetch_all(&self.db).await?;
        let mut views = Vec::new();
        for row in rows {
            match row.source {
                ProviderSource::Custom => views.push(self.view(row)?),
                ProviderSource::Predefined => {
                    if let Some(preset) = preset::find(&row.identifier) {
                        views.push(preset.view(self.view(row)?));
                    }
                }
            }
        }
        views.sort_by_key(|view| view.source);
        Ok(views)
    }

    pub async fn create_custom(&self, input: CreateCustomInput) -> Result<ProviderView, ProviderError> {
        let identifier = input.identifier.trim();
        let name = Some(input.name.trim()).filter(|name| !name.is_empty()).unwrap_or(identifier);
        if identifier.is_empty() || !identifier.chars().all(|c| matches!(c, ' '..='~')) {
            return Err(ProviderError::IdentifierInvalid);
        }
        let base_url = valid_base_url(&input.base_url)?;
        let sealed = self.seal_key(&input.api_key)?;
        let view = ProviderView {
            id: Uuid::new_v4(),
            source: ProviderSource::Custom,
            identifier: identifier.to_owned(),
            name: name.to_owned(),
            api_format: input.api_format,
            api_formats: Vec::new(),
            base_url: base_url.to_owned(),
            api_path: input.api_path.trim().to_owned(),
            models_path: input.models_path.trim().to_owned(),
            models: input.models,
            api_key: input.api_key,
            enabled: true,
        };
        let inserted = sqlx::query(
            "INSERT INTO providers (id, api_format, source, identifier, name, base_url, api_key, api_path, models_path,
             models, enabled, created_at) VALUES (?, ?, 'custom', ?, ?, ?, ?, ?, ?, ?, 1, ?)",
        )
        .bind(view.id)
        .bind(view.api_format)
        .bind(&view.identifier)
        .bind(&view.name)
        .bind(&view.base_url)
        .bind(sealed)
        .bind(&view.api_path)
        .bind(&view.models_path)
        .bind(Json(&view.models))
        .bind(Utc::now())
        .execute(&self.db)
        .await;
        match inserted {
            Err(e) if e.as_database_error().is_some_and(|e| e.is_unique_violation()) => {
                Err(ProviderError::IdentifierTaken)
            }
            Err(e) => Err(e.into()),
            Ok(_) => Ok(view),
        }
    }

    /// The identifier and API format never change.
    pub async fn update_custom(&self, id: Uuid, input: UpdateCustomInput) -> Result<ProviderView, ProviderError> {
        let name = input.name.as_deref().map(str::trim);
        let base_url = input.base_url.as_deref().map(valid_base_url).transpose()?;
        let api_key = input.api_key.as_deref().map(|key| self.seal_key(key)).transpose()?;
        let row = sqlx::query_as(
            "UPDATE providers
             SET name = CASE ? WHEN '' THEN identifier ELSE COALESCE(?, name) END,
                 base_url = COALESCE(?, base_url),
                 api_key = COALESCE(?, api_key),
                 api_path = COALESCE(?, api_path),
                 models_path = COALESCE(?, models_path),
                 models = COALESCE(?, models),
                 enabled = COALESCE(?, enabled)
             WHERE id = ? AND source = 'custom'
             RETURNING *",
        )
        .bind(name)
        .bind(name)
        .bind(base_url)
        .bind(api_key)
        .bind(input.api_path.as_deref().map(str::trim))
        .bind(input.models_path.as_deref().map(str::trim))
        .bind(input.models.map(Json))
        .bind(input.enabled)
        .bind(id)
        .fetch_optional(&self.db)
        .await?;
        self.view(row.ok_or(ProviderError::NotFound)?)
    }

    pub async fn delete_custom(&self, id: Uuid) -> Result<(), ProviderError> {
        let query = sqlx::query("DELETE FROM providers WHERE id = ? AND source = 'custom'");
        let deleted = query.bind(id).execute(&self.db).await?;
        if deleted.rows_affected() == 0 { Err(ProviderError::NotFound) } else { Ok(()) }
    }

    pub(super) async fn find_row(&self, id: Uuid) -> Result<ProviderRow, ProviderError> {
        let query = sqlx::query_as("SELECT * FROM providers WHERE id = ?");
        query.bind(id).fetch_optional(&self.db).await?.ok_or(ProviderError::NotFound)
    }

    /// The stored fields of a row with its key opened.
    pub(super) fn view(&self, row: ProviderRow) -> Result<ProviderView, ProviderError> {
        Ok(ProviderView {
            id: row.id,
            source: row.source,
            api_key: self.open_key(&row.api_key)?,
            identifier: row.identifier,
            name: row.name,
            api_format: row.api_format,
            api_formats: Vec::new(),
            base_url: row.base_url,
            api_path: row.api_path,
            models_path: row.models_path,
            models: row.models,
            enabled: row.enabled,
        })
    }

    /// The sealed key and enabled flag an update writes; clearing the key disables the provider.
    pub(super) fn credentials(
        &self,
        api_key: Option<&str>,
        enabled: Option<bool>,
    ) -> Result<(Option<String>, Option<bool>), ProviderError> {
        let enabled = if api_key == Some("") { Some(false) } else { enabled };
        Ok((api_key.map(|key| self.seal_key(key)).transpose()?, enabled))
    }

    /// An empty key stays empty instead of being sealed.
    fn seal_key(&self, plain: &str) -> Result<String, ProviderError> {
        if plain.is_empty() { Ok(String::new()) } else { crypto::seal(&self.key, plain).map_err(ProviderError::Crypto) }
    }

    pub(super) fn open_key(&self, stored: &str) -> Result<String, ProviderError> {
        if stored.is_empty() {
            Ok(String::new())
        } else {
            crypto::open(&self.key, stored).map_err(ProviderError::Crypto)
        }
    }
}

/// Trims the URL and its trailing slashes; it must be `http://` or `https://` followed by an address
/// without whitespace.
fn valid_base_url(raw: &str) -> Result<&str, ProviderError> {
    let base_url = raw.trim().trim_end_matches('/');
    if base_url.is_empty() {
        return Err(ProviderError::FieldsRequired);
    }
    let address = base_url.strip_prefix("https://").or_else(|| base_url.strip_prefix("http://"));
    if !address.is_some_and(|address| !address.is_empty() && !address.contains(char::is_whitespace)) {
        return Err(ProviderError::BaseUrlInvalid);
    }
    Ok(base_url)
}
