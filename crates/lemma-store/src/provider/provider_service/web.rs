use std::collections::HashSet;

use uuid::Uuid;

use lemma_core::Connector;

use crate::provider::provider_error::ProviderError;
use crate::provider::stored_web_provider::StoredWebProvider;
use crate::provider::web_provider_kind::{WebProviderKind, WebSearchKind};

use super::providers::ProviderService;
use super::web_provider::{
    UpdateWebInput, WebBackend, WebFunction, WebProviderView, WebSearchBackend,
};

impl<C: Connector> ProviderService<C> {
    /// Lists every configured web provider ordered by [`WebProviderKind`].
    ///
    /// # Errors
    ///
    /// [`ProviderError::KeyUnreadable`] when opening a stored key fails.
    pub async fn list_web(&self) -> Result<Vec<WebProviderView>, ProviderError> {
        let mut stored = self.stored_web().await;
        stored.sort_by_key(|web| web.kind);
        stored.iter().map(|web| self.web_view(web)).collect()
    }

    /// Atomically updates a web provider's API key or enabled flag.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when the provider is absent,
    /// [`ProviderError::KeyRequired`] when enabling a non-native provider
    /// without a key, [`ProviderError::Seal`] when sealing a key fails,
    /// [`ProviderError::KeyUnreadable`] when opening a stored key fails, and
    /// [`ProviderError::Store`] when `providers.json` cannot be written.
    pub async fn update_web(
        &self,
        id: Uuid,
        input: UpdateWebInput,
    ) -> Result<WebProviderView, ProviderError> {
        let updated = self
            .settings
            .update(|settings| {
                let web = settings
                    .web_providers
                    .iter_mut()
                    .find(|web| web.id == id)
                    .ok_or(ProviderError::NotFound)?;
                let clearing_key = input.api_key.as_deref() == Some("");
                let has_key = input
                    .api_key
                    .as_ref()
                    .map_or(!web.api_key.is_empty(), |key| !key.is_empty());
                let enabled = !clearing_key && input.enabled.unwrap_or(web.enabled);
                if web.kind != WebProviderKind::Native && enabled && !has_key {
                    return Err(ProviderError::KeyRequired);
                }
                if let Some(key) = input.api_key.as_deref() {
                    web.api_key = self.seal_key(key)?;
                }
                web.enabled = enabled;
                Ok(web.clone())
            })
            .await?;
        self.web_view(&updated)
    }

    /// Replaces the complete fallback order for a web function.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when the ids are not exactly the
    /// providers supporting the function, [`ProviderError::KeyUnreadable`] when
    /// opening a stored key fails, and [`ProviderError::Store`] when
    /// `providers.json` cannot be written.
    pub async fn set_web_order(
        &self,
        function: WebFunction,
        ids: &[Uuid],
    ) -> Result<Vec<WebProviderView>, ProviderError> {
        self.settings
            .update(|settings| {
                let expected: HashSet<_> = settings
                    .web_providers
                    .iter()
                    .filter(|web| web.kind.supports(function))
                    .map(|web| web.id)
                    .collect();
                let supplied: HashSet<_> = ids.iter().copied().collect();
                if supplied.len() != ids.len() || supplied != expected {
                    return Err(ProviderError::NotFound);
                }
                for web in &mut settings.web_providers {
                    let Some((rank, _)) = (0..).zip(ids).find(|&(_, id)| *id == web.id) else {
                        continue;
                    };
                    match function {
                        WebFunction::Search => web.search_rank = rank,
                        WebFunction::Fetch => web.fetch_rank = rank,
                    }
                }
                Ok(())
            })
            .await?;
        self.list_web().await
    }

    /// Resolves enabled web search backends in fallback order, excluding
    /// keyless accounts and native fetch.
    ///
    /// # Errors
    ///
    /// [`ProviderError::KeyUnreadable`] when a stored key cannot be opened.
    pub async fn web_search_backends(&self) -> Result<Vec<WebSearchBackend>, ProviderError> {
        let mut stored = self.stored_web().await;
        stored.sort_by_key(|web| (web.search_rank, web.kind));
        let mut backends = Vec::new();
        for web in stored {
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
                api_key: self.open_web_key(&web)?,
            });
        }
        Ok(backends)
    }

    /// Resolves enabled web fetch backends in fallback order, excluding
    /// keyless accounts.
    ///
    /// # Errors
    ///
    /// [`ProviderError::KeyUnreadable`] when a stored key cannot be opened.
    pub async fn web_fetch_backends(&self) -> Result<Vec<WebBackend>, ProviderError> {
        let mut stored = self.stored_web().await;
        stored.sort_by_key(|web| (web.fetch_rank, web.kind));
        let mut backends = Vec::new();
        for web in stored {
            if !web.enabled || (web.kind != WebProviderKind::Native && web.api_key.is_empty()) {
                continue;
            }
            backends.push(WebBackend {
                kind: web.kind,
                base_url: web.kind.base_url().to_owned(),
                api_key: self.open_web_key(&web)?,
            });
        }
        Ok(backends)
    }

    async fn stored_web(&self) -> Vec<StoredWebProvider> {
        self.settings
            .read(|settings| settings.web_providers.clone())
            .await
    }

    fn web_view(&self, web: &StoredWebProvider) -> Result<WebProviderView, ProviderError> {
        Ok(WebProviderView {
            id: web.id,
            kind: web.kind,
            name: web.kind.name().to_owned(),
            enabled: web.enabled,
            api_key: self.open_web_key(web)?,
            search_rank: web.search_rank,
            fetch_rank: web.fetch_rank,
        })
    }

    fn open_web_key(&self, web: &StoredWebProvider) -> Result<String, ProviderError> {
        if web.kind == WebProviderKind::Native {
            Ok(String::new())
        } else {
            self.open_key(&web.api_key)
        }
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
        api_key: String::new(),
        enabled,
        search_rank: rank,
        fetch_rank: rank,
    })
}
