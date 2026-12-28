use std::io;

use lemma_fs::JsonFile;
use tokio::sync::OwnedMutexGuard;
use tokio::task;

use crate::auth_store::{AuthStore, SecretChange};
use crate::provider_error::ProviderError;
use crate::provider_file::ProviderFile;

use super::providers::ProviderService;

/// One update of `providers.json` and at most one key of `auth.db`. It excludes every other
/// update and read until it ends, and changes nothing unless committed.
pub(super) struct Transaction {
    /// The content `providers.json` gets.
    pub(super) file: ProviderFile,
    pub(super) credentials: OwnedMutexGuard<AuthStore>,
    settings: JsonFile<ProviderFile>,
    change: Option<SecretChange>,
}

impl ProviderService {
    pub(super) async fn begin(&self) -> Transaction {
        let credentials = self.credentials.clone().lock_owned().await;
        Transaction {
            file: self.settings.peek(ProviderFile::clone),
            credentials,
            settings: self.settings.clone(),
            change: None,
        }
    }
}

impl Transaction {
    /// Stores `secret` under `id` on commit; an empty one removes the key.
    pub(super) fn set_secret(&mut self, id: String, secret: String) {
        self.change = self.credentials.change(id, secret);
    }

    /// Writes `auth.db`, then `providers.json`, then changes memory. A commit that has started
    /// completes even when the returned future is dropped.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Store`] when a file cannot be written. Memory is unchanged, and the key
    /// written to `auth.db` is rolled back.
    pub(super) async fn commit(self) -> Result<(), ProviderError> {
        let written = task::spawn(self.write()).await.map_err(io::Error::from)?;
        Ok(written?)
    }

    async fn write(self) -> io::Result<()> {
        let Self {
            file,
            mut credentials,
            settings,
            change,
        } = self;
        if let Some(change) = &change {
            credentials.write(change).await?;
        }
        let replaced = settings
            .update(|current| {
                *current = file;
                Ok::<_, io::Error>(())
            })
            .await;
        let Some(change) = change else {
            return replaced;
        };
        if let Err(cause) = replaced {
            return Err(credentials.roll_back(&change, cause).await);
        }
        credentials.apply(change);
        Ok(())
    }
}
