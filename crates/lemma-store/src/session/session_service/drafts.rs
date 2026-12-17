use uuid::Uuid;

use crate::session::session_error::SessionError;

use super::sessions::SessionService;

impl SessionService {
    /// Reads the unsent composer text of `session_id`, or of the session not
    /// created yet when `session_id` is `None`; empty when none is stored.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the database fails.
    pub async fn draft(&self, session_id: Option<Uuid>) -> Result<String, SessionError> {
        let query = match session_id {
            Some(id) => {
                sqlx::query_scalar("SELECT text FROM session_drafts WHERE session_id = ?").bind(id)
            }
            None => sqlx::query_scalar("SELECT text FROM new_session_draft"),
        };
        let text: Option<String> = query.fetch_optional(&self.db).await?;
        Ok(text.unwrap_or_default())
    }

    /// Stores `text` as the draft of `session_id`, or of the session not
    /// created yet when `session_id` is `None`, deleting the draft when `text`
    /// is empty. Deleting a session deletes its draft.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when storing non-empty text for an absent
    /// session, and [`SessionError::Store`] when the database fails.
    pub async fn set_draft(
        &self,
        session_id: Option<Uuid>,
        text: &str,
    ) -> Result<(), SessionError> {
        if text.is_empty() {
            let query = match session_id {
                Some(id) => sqlx::query("DELETE FROM session_drafts WHERE session_id = ?").bind(id),
                None => sqlx::query("DELETE FROM new_session_draft"),
            };
            query.execute(&self.db).await?;
            return Ok(());
        }
        let Some(id) = session_id else {
            sqlx::query(
                "INSERT INTO new_session_draft (id, text) VALUES (1, ?)
                 ON CONFLICT (id) DO UPDATE SET text = excluded.text",
            )
            .bind(text)
            .execute(&self.db)
            .await?;
            return Ok(());
        };
        let stored = sqlx::query(
            "INSERT INTO session_drafts (session_id, text)
             SELECT id, ? FROM session_index WHERE id = ?
             ON CONFLICT (session_id) DO UPDATE SET text = excluded.text",
        )
        .bind(text)
        .bind(id)
        .execute(&self.db)
        .await?;
        if stored.rows_affected() == 0 {
            return Err(SessionError::NotFound);
        }
        Ok(())
    }
}
