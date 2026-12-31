use std::collections::BTreeMap;

use lemma_core::wire::SessionSettings;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::session_error::SessionError;

use super::sessions::SessionService;

/// Content of `session_settings.json`: per-session model choice and request settings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct StoredSessionSettings {
    #[serde(default)]
    new_session: SessionSettings,
    #[serde(default)]
    sessions: BTreeMap<Uuid, SessionSettings>,
}

impl SessionService {
    /// Reads the stored model choice and request settings of `session_id`, or of the session not
    /// created yet when `session_id` is `None`; empty settings when none are stored.
    pub async fn session_settings(&self, session_id: Option<Uuid>) -> SessionSettings {
        self.session_settings
            .read(|stored| match session_id {
                Some(id) => stored.sessions.get(&id).cloned().unwrap_or_default(),
                None => stored.new_session.clone(),
            })
            .await
    }

    /// Stores `settings` for `session_id`, or for the session not created yet when `session_id`
    /// is `None`, dropping a model choice with a blank endpoint or model id, pruning empty
    /// per-model maps, and removing empty session entries. Unchanged settings are not written
    /// again.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when storing non-empty settings for an absent session, and
    /// [`SessionError::Store`] when writing `session_settings.json` fails.
    pub async fn set_session_settings(
        &self,
        session_id: Option<Uuid>,
        settings: SessionSettings,
    ) -> Result<(), SessionError> {
        let normalized = normalize(settings);
        if self.session_settings(session_id).await == normalized {
            return Ok(());
        }
        self.session_settings
            .update(|stored| {
                match session_id {
                    None => stored.new_session = normalized.clone(),
                    Some(id) if is_empty(&normalized) => {
                        stored.sessions.remove(&id);
                    }
                    Some(id) => {
                        self.find(id).ok_or(SessionError::NotFound)?;
                        stored.sessions.insert(id, normalized.clone());
                    }
                }
                Ok(())
            })
            .await
    }

    /// Stores initial `settings` for newly created session `id` when non-empty.
    pub(super) async fn store_initial_settings(
        &self,
        id: Uuid,
        settings: SessionSettings,
    ) -> Result<(), SessionError> {
        let normalized = normalize(settings);
        if is_empty(&normalized) {
            return Ok(());
        }
        self.session_settings
            .update(|stored| {
                stored.sessions.insert(id, normalized.clone());
                Ok(())
            })
            .await
    }
}

fn normalize(mut settings: SessionSettings) -> SessionSettings {
    settings.model = settings
        .model
        .filter(|choice| !choice.endpoint_id.trim().is_empty() && !choice.model.trim().is_empty());
    settings.params.retain(|_, states| !states.is_empty());
    settings
}

fn is_empty(settings: &SessionSettings) -> bool {
    settings.model.is_none() && settings.web_search_mode.is_none() && settings.params.is_empty()
}
