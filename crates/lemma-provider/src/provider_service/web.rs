use std::collections::HashSet;

use uuid::Uuid;

use crate::auth_store::{self, AuthStore};
use crate::provider_error::ProviderError;
use crate::stored_web_provider::StoredWebProvider;
use crate::web_provider_kind::{WebProviderKind, WebSearchKind};

use super::providers::ProviderService;
use super::web_provider::{
    UpdateWebInput, WebBackend, WebFunction, WebProviderView, WebSearchBackend,
};

impl ProviderService {
    /// Lists every configured web provider ordered by [`WebProviderKind`].
    pub async fn list_web(&self) -> Vec<WebProviderView> {
        let mut views = self.web_views().await;
        views.sort_by_key(|web| web.kind);
        views
    }

    /// Atomically updates a web provider's API key or enabled flag.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when the provider is absent,
    /// [`ProviderError::KeyRequired`] when enabling a non-native provider
    /// without a key, and [`ProviderError::Store`] when `providers.json` or
    /// `auth.db` cannot be written.
    pub async fn update_web(
        &self,
        id: Uuid,
        input: UpdateWebInput,
    ) -> Result<WebProviderView, ProviderError> {
        let mut transaction = self.begin().await;
        let web = transaction
            .file
            .web_providers
            .iter_mut()
            .find(|web| web.id == id)
            .ok_or(ProviderError::NotFound)?;
        let clearing_key = input.api_key.as_deref() == Some("");
        let enabled = !clearing_key && input.enabled.unwrap_or(web.enabled);
        let api_key = match input.api_key {
            Some(key) if web.kind != WebProviderKind::Native => key,
            _ => web_key(&transaction.credentials, web.kind),
        };
        if web.kind != WebProviderKind::Native && enabled && api_key.is_empty() {
            return Err(ProviderError::KeyRequired);
        }
        web.enabled = enabled;
        let updated = web_view(web, api_key.clone());
        transaction.set_secret(auth_store::web_credential_id(updated.kind), api_key);
        transaction.commit().await?;
        Ok(updated)
    }

    /// Replaces the complete fallback order for a web function.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when the ids are not exactly the
    /// providers supporting the function and [`ProviderError::Store`] when
    /// `providers.json` cannot be written.
    pub async fn set_web_order(
        &self,
        function: WebFunction,
        ids: &[Uuid],
    ) -> Result<Vec<WebProviderView>, ProviderError> {
        let mut transaction = self.begin().await;
        let web_providers = &mut transaction.file.web_providers;
        let expected: HashSet<_> = web_providers
            .iter()
            .filter(|web| web.kind.supports(function))
            .map(|web| web.id)
            .collect();
        let supplied: HashSet<_> = ids.iter().copied().collect();
        if supplied.len() != ids.len() || supplied != expected {
            return Err(ProviderError::NotFound);
        }
        for web in web_providers {
            let Some((rank, _)) = (0..).zip(ids).find(|&(_, id)| *id == web.id) else {
                continue;
            };
            match function {
                WebFunction::Search => web.search_rank = rank,
                WebFunction::Fetch => web.fetch_rank = rank,
            }
        }
        transaction.commit().await?;
        Ok(self.list_web().await)
    }

    /// Resolves enabled web search backends in fallback order, excluding
    /// keyless accounts and native fetch.
    pub async fn web_search_backends(&self) -> Vec<WebSearchBackend> {
        let mut views = self.web_views().await;
        views.sort_by_key(|web| (web.search_rank, web.kind));
        let mut backends = Vec::new();
        for web in views {
            let kind = match web.kind {
                WebProviderKind::Native => continue,
                WebProviderKind::Exa => WebSearchKind::Exa,
                WebProviderKind::DeepSeek => WebSearchKind::DeepSeek,
            };
            if !web.enabled || web.api_key.is_empty() {
                continue;
            }
            backends.push(WebSearchBackend {
                kind,
                base_url: web.kind.base_url().to_owned(),
                api_key: web.api_key,
            });
        }
        backends
    }

    /// Resolves enabled web fetch backends in fallback order, excluding
    /// keyless accounts.
    pub async fn web_fetch_backends(&self) -> Vec<WebBackend> {
        let mut views = self.web_views().await;
        views.sort_by_key(|web| (web.fetch_rank, web.kind));
        let mut backends = Vec::new();
        for web in views {
            if !web.enabled || (web.kind != WebProviderKind::Native && web.api_key.is_empty()) {
                continue;
            }
            backends.push(WebBackend {
                kind: web.kind,
                base_url: web.kind.base_url().to_owned(),
                api_key: web.api_key,
            });
        }
        backends
    }

    async fn web_views(&self) -> Vec<WebProviderView> {
        let credentials = self.credentials.lock().await;
        self.settings.peek(|settings| {
            let stored = settings.web_providers.iter();
            stored
                .map(|web| web_view(web, web_key(&credentials, web.kind)))
                .collect()
        })
    }
}

fn web_view(web: &StoredWebProvider, api_key: String) -> WebProviderView {
    WebProviderView {
        id: web.id,
        kind: web.kind,
        name: web.kind.name().to_owned(),
        enabled: web.enabled,
        search_rank: web.search_rank,
        fetch_rank: web.fetch_rank,
        api_key,
    }
}

fn web_key(credentials: &AuthStore, kind: WebProviderKind) -> String {
    if kind == WebProviderKind::Native {
        String::new()
    } else {
        credentials.secret(&auth_store::web_credential_id(kind))
    }
}

pub(super) fn missing_web(stored: &[StoredWebProvider]) -> impl Iterator<Item = StoredWebProvider> {
    [
        (WebProviderKind::Native, true, 0),
        (WebProviderKind::Exa, false, 1),
        (WebProviderKind::DeepSeek, false, 2),
    ]
    .into_iter()
    .filter(|&(kind, ..)| stored.iter().all(|web| web.kind != kind))
    .map(|(kind, enabled, rank)| StoredWebProvider {
        id: Uuid::new_v4(),
        kind,
        enabled,
        search_rank: rank,
        fetch_rank: rank,
    })
}
