use crate::auth_store::{self, AuthStore};
use crate::provider_error::ProviderError;
use crate::provider_file::ProviderFile;
use crate::stored_web_provider::StoredWebProvider;
use crate::web_provider_kind::{WebProviderKind, WebSearchKind};

use super::providers::ProviderService;
use super::web_provider::{
    UpdateWebInput, WebBackend, WebFunction, WebProviderView, WebSearchBackend,
};

impl ProviderService {
    /// Lists every web provider ordered by [`WebProviderKind`].
    pub async fn list_web(&self) -> Vec<WebProviderView> {
        let credentials = self.credentials.lock().await;
        self.settings.peek(|file| web_views(file, &credentials))
    }

    /// Atomically updates a web provider's API key or enabled flag.
    ///
    /// # Errors
    ///
    /// [`ProviderError::KeyRequired`] when enabling a non-native provider
    /// without a key, and [`ProviderError::Store`] when `providers.json` or
    /// `auth.db` cannot be written.
    pub async fn update_web(
        &self,
        kind: WebProviderKind,
        input: UpdateWebInput,
    ) -> Result<WebProviderView, ProviderError> {
        let mut transaction = self.begin().await;
        let web = transaction.file.web_mut(kind);
        let clearing_key = input.api_key.as_deref() == Some("");
        let enabled = !clearing_key && input.enabled.unwrap_or(web.enabled);
        let api_key = match input.api_key {
            Some(key) if kind != WebProviderKind::Native => key,
            _ => web_key(&transaction.credentials, kind),
        };
        if kind != WebProviderKind::Native && enabled && api_key.is_empty() {
            return Err(ProviderError::KeyRequired);
        }
        web.enabled = enabled;
        let updated = web_view(web, api_key.clone());
        transaction.set_secret(auth_store::web_credential_id(kind), api_key);
        transaction.commit().await?;
        Ok(updated)
    }

    /// Replaces the complete fallback order for a web function.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when `kinds` are not exactly the
    /// providers supporting the function and [`ProviderError::Store`] when
    /// `providers.json` cannot be written.
    pub async fn set_web_order(
        &self,
        function: WebFunction,
        kinds: &[WebProviderKind],
    ) -> Result<Vec<WebProviderView>, ProviderError> {
        let mut supplied = kinds.to_vec();
        supplied.sort_unstable();
        let supported = WebProviderKind::ALL
            .into_iter()
            .filter(|kind| kind.supports(function));
        if !supported.eq(supplied) {
            return Err(ProviderError::NotFound);
        }
        let mut transaction = self.begin().await;
        for (&kind, rank) in kinds.iter().zip(0..) {
            let web = transaction.file.web_mut(kind);
            match function {
                WebFunction::Search => web.search_rank = rank,
                WebFunction::Fetch => web.fetch_rank = rank,
            }
        }
        let updated = web_views(&transaction.file, &transaction.credentials);
        transaction.commit().await?;
        Ok(updated)
    }

    /// Resolves enabled web search backends in fallback order, excluding
    /// keyless accounts and native fetch.
    pub async fn web_search_backends(&self) -> Vec<WebSearchBackend> {
        let mut views = self.list_web().await;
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
        let mut views = self.list_web().await;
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
}

fn web_views(file: &ProviderFile, credentials: &AuthStore) -> Vec<WebProviderView> {
    file.web_providers()
        .map(|web| web_view(&web, web_key(credentials, web.kind)))
        .collect()
}

fn web_view(web: &StoredWebProvider, api_key: String) -> WebProviderView {
    WebProviderView {
        id: web.kind.as_str().to_owned(),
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
