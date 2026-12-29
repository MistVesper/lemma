use std::io;

use lemma_core::{ApiFormat, format_endpoint_id};
use lemma_fs::JsonFile;
use tokio::sync::OwnedMutexGuard;
use tokio::task;

use crate::auth_store::{self, AuthStore, SecretChange};
use crate::provider_error::ProviderError;
use crate::provider_file::ProviderFile;

use super::provider_view::ProviderView;
use super::providers::ProviderService;

/// One update of `providers.json` and any number of keys of `auth.db`. It excludes every other
/// update and read until it ends, and changes nothing unless committed.
pub(super) struct Transaction {
    /// The content `providers.json` gets.
    pub(super) file: ProviderFile,
    pub(super) credentials: OwnedMutexGuard<AuthStore>,
    settings: JsonFile<ProviderFile>,
    changes: Vec<SecretChange>,
}

impl ProviderService {
    pub(super) async fn begin(&self) -> Transaction {
        let credentials = self.credentials.clone().lock_owned().await;
        Transaction {
            file: self.settings.peek(ProviderFile::clone),
            credentials,
            settings: self.settings.clone(),
            changes: Vec::new(),
        }
    }
}

impl Transaction {
    /// Stores `secret` under `id` on commit; an empty one removes the key.
    pub(super) fn set_secret(&mut self, id: String, secret: String) {
        self.changes.extend(self.credentials.change(id, secret));
    }

    /// Removes the keys of every endpoint `provider_id` can have on commit.
    pub(super) fn remove_endpoint_secrets(&mut self, provider_id: &str) {
        for api_format in ApiFormat::ALL {
            let endpoint_id = format_endpoint_id(provider_id, api_format);
            let credential_id = auth_store::endpoint_credential_id(&endpoint_id);
            self.set_secret(credential_id, String::new());
        }
    }

    /// Writes `auth.db`, then `providers.json`, then changes memory. A commit that has started
    /// completes even when the returned future is dropped.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Store`] when a file cannot be written. Memory is unchanged, and every key
    /// written to `auth.db` is rolled back.
    pub(super) async fn commit(self) -> Result<(), ProviderError> {
        self.finish().await?;
        Ok(())
    }

    /// Commits as [`Self::commit`] does and returns `provider_id` as it is stored then.
    ///
    /// # Errors
    ///
    /// Those of [`Self::commit`], and [`ProviderError::NotFound`] when no such provider is stored.
    pub(super) async fn commit_view(
        self,
        provider_id: &str,
    ) -> Result<ProviderView, ProviderError> {
        let settings = self.settings.clone();
        let credentials = self.finish().await?;
        settings
            .peek(|file| ProviderView::find(file, &credentials, provider_id))
            .ok_or(ProviderError::NotFound)
    }

    async fn finish(self) -> io::Result<OwnedMutexGuard<AuthStore>> {
        task::spawn(self.write()).await.map_err(io::Error::from)?
    }

    async fn write(self) -> io::Result<OwnedMutexGuard<AuthStore>> {
        let Self {
            file,
            mut credentials,
            settings,
            changes,
        } = self;
        credentials.write(&changes).await?;
        let replaced = settings
            .update(|current| {
                *current = file;
                Ok::<_, io::Error>(())
            })
            .await;
        if let Err(cause) = replaced {
            return Err(credentials.roll_back(&changes, cause).await);
        }
        credentials.apply(changes);
        Ok(credentials)
    }
}
