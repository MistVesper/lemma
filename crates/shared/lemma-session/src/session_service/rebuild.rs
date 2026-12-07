use std::collections::HashMap;
use std::io;

use tokio::fs;
use uuid::Uuid;

use crate::session::Session;
use crate::session_entry;
use crate::session_error::SessionError;
use crate::tree;

use super::sessions::{SessionService, insert_session_row};

impl SessionService {
    /// Rebuilds `session_index` from the `*.jsonl` session logs on disk,
    /// preserving valid active `leaf_id`s and removing stale index rows.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when reading `sessions/`, parsing a session log,
    /// or updating `session_index` fails.
    pub async fn rebuild_index(&self) -> Result<(), SessionError> {
        let existing: HashMap<Uuid, Option<Uuid>> =
            sqlx::query_as::<_, (Uuid, Option<Uuid>)>("SELECT id, leaf_id FROM session_index")
                .fetch_all(&self.db)
                .await?
                .into_iter()
                .collect();

        let mut read_dir = match fs::read_dir(&self.sessions_dir).await {
            Ok(dir) => dir,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                sqlx::query("DELETE FROM session_index")
                    .execute(&self.db)
                    .await?;
                return Ok(());
            }
            Err(e) => return Err(SessionError::from(e)),
        };

        let mut rebuilt = Vec::new();
        while let Some(entry) = read_dir.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("jsonl") {
                continue;
            }
            let raw = fs::read_to_string(&path).await?;
            let parsed = session_entry::parse_session_log(&raw)?;
            let preserved_leaf = match existing.get(&parsed.id).copied().flatten() {
                Some(id) if tree::is_valid_turn_boundary(id, &parsed.messages).is_ok() => Some(id),
                _ => parsed.messages.last().map(|m| m.id),
            };
            rebuilt.push(Session {
                id: parsed.id,
                title: parsed.title,
                leaf_id: preserved_leaf,
                directory: parsed.directory,
                created_at: parsed.created_at,
                updated_at: parsed.updated_at,
            });
        }

        let mut tx = self.db.begin().await?;
        sqlx::query("DELETE FROM session_index")
            .execute(&mut *tx)
            .await?;
        for session in &rebuilt {
            insert_session_row(&mut *tx, session).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
