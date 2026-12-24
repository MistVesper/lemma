use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::session::session_error::SessionError;

use super::sessions::SessionService;

/// Content of `drafts.json`: the unsent composer texts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Drafts {
    new_session: String,
    sessions: BTreeMap<Uuid, String>,
}

impl SessionService {
    /// Reads the unsent composer text of `session_id`, or of the session not
    /// created yet when `session_id` is `None`; empty when none is stored.
    pub async fn draft(&self, session_id: Option<Uuid>) -> String {
        self.drafts
            .read(|drafts| match session_id {
                Some(id) => drafts.sessions.get(&id).cloned().unwrap_or_default(),
                None => drafts.new_session.clone(),
            })
            .await
    }

    /// The stored draft of every session that has one, without waiting for a draft
    /// still being written.
    #[must_use]
    pub fn session_drafts(&self) -> BTreeMap<Uuid, String> {
        self.drafts.peek(|drafts| drafts.sessions.clone())
    }

    /// Stores `text` as the draft of `session_id`, or of the session not
    /// created yet when `session_id` is `None`, deleting the draft when `text`
    /// is empty. An unchanged draft is not written again.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when storing non-empty text for an absent
    /// session, and [`SessionError::Store`] when writing `drafts.json` fails.
    pub async fn set_draft(
        &self,
        session_id: Option<Uuid>,
        text: &str,
    ) -> Result<(), SessionError> {
        if self.draft(session_id).await == text {
            return Ok(());
        }
        self.drafts
            .update(|drafts| {
                match session_id {
                    None => text.clone_into(&mut drafts.new_session),
                    Some(id) if text.is_empty() => {
                        drafts.sessions.remove(&id);
                    }
                    Some(id) => {
                        self.find(id).ok_or(SessionError::NotFound)?;
                        drafts.sessions.insert(id, text.to_owned());
                    }
                }
                Ok(())
            })
            .await
    }
}
