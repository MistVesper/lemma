//! File-backed and in-memory pools run every migration and enforce foreign keys.

use std::error::Error;
use std::fs;

use lemma_engine::db;

use crate::common::DataDir;

#[tokio::test]
async fn pools_migrate_and_enforce_foreign_keys() -> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    let path = dir.0.join("lemma.db");

    for pool in [db::in_memory().await?, db::open(&path).await?] {
        let orphan = sqlx::query(
            "INSERT INTO messages (id, session_id, body, status, created_at, updated_at)
             VALUES (X'01', X'02', '{}', 'done', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
        )
        .execute(&pool)
        .await;
        let latest_index = "SELECT name FROM sqlite_master WHERE name = 'idx_messages_session_id_parent_id'";
        let index: Option<String> = sqlx::query_scalar(latest_index).fetch_optional(&pool).await?;
        pool.close().await;

        assert!(orphan.is_err(), "foreign keys reject an orphan message");
        assert!(index.is_some(), "the latest migration ran");
    }
    assert!(path.is_file(), "the database file was created");
    Ok(())
}
