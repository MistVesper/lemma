use std::collections::HashSet;

use chrono::Utc;
use uuid::Uuid;

use crate::model::Connector;
use crate::provider::{
    ProviderError, ProviderService, UpdateWebInput, WebBackend, WebFunction, WebProviderKind, WebProviderView,
};

#[derive(sqlx::FromRow)]
struct WebRow {
    id: Uuid,
    kind: WebProviderKind,
    api_key: String,
    enabled: bool,
    search_rank: i32,
    fetch_rank: i32,
}

impl WebRow {
    fn rank(&self, function: WebFunction) -> (i32, WebProviderKind) {
        match function {
            WebFunction::Search => (self.search_rank, self.kind),
            WebFunction::Fetch => (self.fetch_rank, self.kind),
        }
    }
}

impl<C: Connector> ProviderService<C> {
    pub async fn list_web(&self) -> Result<Vec<WebProviderView>, ProviderError> {
        let mut rows = self.web_rows().await?;
        rows.sort_by_key(|row| row.kind);
        rows.iter().map(|row| self.web_view(row)).collect()
    }

    /// Clearing the key disables the provider, and enabling it with its saved key requires the key at
    /// write time, both in the same statement. Native needs no key.
    pub async fn update_web(&self, id: Uuid, input: UpdateWebInput) -> Result<WebProviderView, ProviderError> {
        let query = sqlx::query_as("SELECT * FROM web_providers WHERE id = ?");
        let row: WebRow = query.bind(id).fetch_optional(&self.db).await?.ok_or(ProviderError::NotFound)?;
        let needs_key = row.kind != WebProviderKind::Native;
        let has_key = input.api_key.as_ref().map_or(!row.api_key.is_empty(), |key| !key.is_empty());
        let enabled = input.api_key.as_deref() != Some("") && input.enabled.unwrap_or(row.enabled);
        if needs_key && enabled && !has_key {
            return Err(ProviderError::KeyRequired);
        }
        if input.api_key.is_none() && input.enabled.is_none() {
            return self.web_view(&row);
        }
        let enabling_saved_key = needs_key && input.enabled == Some(true) && input.api_key.is_none();
        let (api_key, enabled) = self.credentials(input.api_key.as_deref(), input.enabled)?;
        let updated: Option<WebRow> = sqlx::query_as(
            "UPDATE web_providers SET api_key = COALESCE(?, api_key), enabled = COALESCE(?, enabled)
             WHERE id = ? AND (NOT ? OR api_key != '') RETURNING *",
        )
        .bind(api_key)
        .bind(enabled)
        .bind(id)
        .bind(enabling_saved_key)
        .fetch_optional(&self.db)
        .await?;
        let missing = if enabling_saved_key { ProviderError::KeyRequired } else { ProviderError::NotFound };
        self.web_view(&updated.ok_or(missing)?)
    }

    /// `ids` must name each provider supporting `function` exactly once.
    pub async fn set_web_order(
        &self,
        function: WebFunction,
        ids: &[Uuid],
    ) -> Result<Vec<WebProviderView>, ProviderError> {
        let rows = self.web_rows().await?;
        let expected: HashSet<Uuid> = rows.iter().filter(|row| row.kind.supports(function)).map(|row| row.id).collect();
        let supplied: HashSet<Uuid> = ids.iter().copied().collect();
        if supplied.len() != ids.len() || supplied != expected {
            return Err(ProviderError::NotFound);
        }
        let sql = match function {
            WebFunction::Search => "UPDATE web_providers SET search_rank = ? WHERE id = ?",
            WebFunction::Fetch => "UPDATE web_providers SET fetch_rank = ? WHERE id = ?",
        };
        let mut tx = self.db.begin().await?;
        for (rank, id) in ids.iter().enumerate() {
            sqlx::query(sql).bind(rank as i32).bind(id).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        self.list_web().await
    }

    /// Enabled backends for `function` in fallback order; every backend but native needs a key.
    pub async fn web_backends(&self, function: WebFunction) -> Result<Vec<WebBackend>, ProviderError> {
        let mut rows = self.web_rows().await?;
        rows.sort_by_key(|row| row.rank(function));
        let mut backends = Vec::new();
        let keyed = |row: &WebRow| row.kind == WebProviderKind::Native || !row.api_key.is_empty();
        for row in rows.iter().filter(|row| row.kind.supports(function) && row.enabled && keyed(row)) {
            let base_url = row.kind.base_url().to_owned();
            backends.push(WebBackend { kind: row.kind, base_url, api_key: self.web_key(row)? });
        }
        Ok(backends)
    }

    /// Every row, after inserting the missing built-in ones: native enabled first, the others disabled.
    async fn web_rows(&self) -> Result<Vec<WebRow>, ProviderError> {
        let now = Utc::now();
        for (kind, enabled, rank) in [
            (WebProviderKind::Native, true, 0),
            (WebProviderKind::Exa, false, 1),
            (WebProviderKind::DeepSeek, false, 2),
        ] {
            sqlx::query(
                "INSERT INTO web_providers (id, kind, api_key, enabled, search_rank, fetch_rank, created_at)
                 VALUES (?, ?, '', ?, ?, ?, ?) ON CONFLICT (kind) DO NOTHING",
            )
            .bind(Uuid::new_v4())
            .bind(kind)
            .bind(enabled)
            .bind(rank)
            .bind(rank)
            .bind(now)
            .execute(&self.db)
            .await?;
        }
        Ok(sqlx::query_as("SELECT * FROM web_providers").fetch_all(&self.db).await?)
    }

    fn web_view(&self, row: &WebRow) -> Result<WebProviderView, ProviderError> {
        Ok(WebProviderView {
            id: row.id,
            kind: row.kind,
            name: row.kind.name().to_owned(),
            enabled: row.enabled,
            api_key: self.web_key(row)?,
            search_rank: row.search_rank,
            fetch_rank: row.fetch_rank,
        })
    }

    /// Native never surfaces a key.
    fn web_key(&self, row: &WebRow) -> Result<String, ProviderError> {
        if row.kind == WebProviderKind::Native { Ok(String::new()) } else { self.open_key(&row.api_key) }
    }
}
