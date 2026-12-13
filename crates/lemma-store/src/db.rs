//! SQLite connection pools migrated to the workspace schema.

use std::path::Path;

use sqlx::SqlitePool;
use sqlx::migrate::MigrateError;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use thiserror::Error;

/// Cloneable handle to a migrated SQLite connection pool.
#[derive(Debug, Clone)]
pub struct DbPool(pub(crate) SqlitePool);

impl DbPool {
    /// Closes all connections in the pool.
    pub async fn close(&self) {
        self.0.close().await;
    }

    /// Returns the underlying SQLite connection pool.
    #[must_use]
    pub fn pool(&self) -> &SqlitePool {
        &self.0
    }
}

/// Failures opening or migrating the SQLite database.
#[derive(Debug, Error)]
pub enum DbOpenError {
    /// Opening or creating the database file failed.
    #[error("{0}")]
    Database(sqlx::Error),
    /// Applying a schema migration failed.
    #[error("{0}")]
    Migration(Box<MigrateError>),
}

impl From<sqlx::Error> for DbOpenError {
    #[doc(hidden)]
    fn from(err: sqlx::Error) -> Self {
        match err {
            sqlx::Error::Migrate(m) => Self::Migration(m),
            other => Self::Database(other),
        }
    }
}

/// Opens the SQLite database at `path` in WAL mode with foreign keys enabled
/// and applies pending schema migrations.
///
/// # Errors
///
/// [`DbOpenError`] when opening, creating, or migrating the database fails.
pub async fn open(path: &Path) -> Result<DbPool, DbOpenError> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new().connect_with(options).await?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|m| DbOpenError::Migration(Box::new(m)))?;
    Ok(DbPool(pool))
}

/// Opens a freshly migrated single-connection in-memory SQLite pool with
/// foreign keys enabled.
///
/// # Errors
///
/// [`DbOpenError`] when opening or migrating the database fails.
pub async fn in_memory() -> Result<DbPool, DbOpenError> {
    let options = SqliteConnectOptions::new()
        .in_memory(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|m| DbOpenError::Migration(Box::new(m)))?;
    Ok(DbPool(pool))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::error::Error;
    use std::fs;
    use std::path::PathBuf;
    use std::process;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use sqlx::SqlitePool;
    use sqlx::sqlite::SqliteConnectOptions;

    static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Result<Self, Box<dyn Error>> {
            let index = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
            let dir = env::temp_dir().join(format!("lemma-db-test-{}-{index}", process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir)?;
            Ok(Self(dir))
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    async fn assert_foreign_keys_enforced(pool: &SqlitePool) -> Result<(), Box<dyn Error>> {
        let enabled: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
            .fetch_one(pool)
            .await?;
        assert_eq!(enabled, 1, "foreign_keys pragma is enabled");
        Ok(())
    }

    async fn assert_session_index_schema(pool: &SqlitePool) -> Result<(), Box<dyn Error>> {
        let columns: Vec<(String, String)> = sqlx::query_as(
            "SELECT name, type FROM pragma_table_info('session_index') ORDER BY cid",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(
            columns,
            vec![
                ("id".to_owned(), "BLOB".to_owned()),
                ("title".to_owned(), "TEXT".to_owned()),
                ("leaf_id".to_owned(), "BLOB".to_owned()),
                ("directory".to_owned(), "TEXT".to_owned()),
                ("created_at".to_owned(), "TEXT".to_owned()),
                ("updated_at".to_owned(), "TEXT".to_owned()),
                ("file_size".to_owned(), "INTEGER".to_owned()),
                ("mtime_ns".to_owned(), "INTEGER".to_owned()),
            ],
            "session_index columns match schema"
        );

        let updated_index: Option<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = 'session_index' AND name = 'idx_session_index_updated_at'",
        )
        .fetch_optional(pool)
        .await?;
        assert_eq!(
            updated_index.as_deref(),
            Some("idx_session_index_updated_at"),
            "session_index(updated_at) index exists"
        );

        let legacy_tables: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('sessions', 'messages')",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(
            legacy_tables, 0,
            "legacy sessions and messages tables are absent"
        );
        Ok(())
    }

    #[tokio::test]
    async fn in_memory_migrates_schema_and_enforces_foreign_keys() -> Result<(), Box<dyn Error>> {
        let pool = in_memory().await?;
        assert_foreign_keys_enforced(&pool.0).await?;
        assert_session_index_schema(&pool.0).await?;
        pool.close().await;
        Ok(())
    }

    #[tokio::test]
    async fn open_creates_migrates_and_enforces_foreign_keys() -> Result<(), Box<dyn Error>> {
        let dir = TempDir::new()?;
        let path = dir.0.join("lemma.db");
        let pool = open(&path).await?;
        assert!(path.is_file(), "database file was created");
        assert_foreign_keys_enforced(&pool.0).await?;
        assert_session_index_schema(&pool.0).await?;
        pool.close().await;
        Ok(())
    }

    #[tokio::test]
    async fn open_fails_when_path_is_a_directory() -> Result<(), Box<dyn Error>> {
        let dir = TempDir::new()?;
        let result = open(&dir.0).await;
        assert!(result.is_err(), "directory path cannot be opened as SQLite");
        Ok(())
    }

    #[tokio::test]
    async fn open_fails_when_migration_checksum_mismatches() -> Result<(), Box<dyn Error>> {
        let dir = TempDir::new()?;
        let path = dir.0.join("lemma.db");
        open(&path).await?.close().await;

        let raw = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&path)).await?;
        sqlx::query("UPDATE _sqlx_migrations SET checksum = X'00'")
            .execute(&raw)
            .await?;
        raw.close().await;

        let Err(err) = open(&path).await else {
            return Err("corrupted migration checksum must fail".into());
        };
        assert!(
            matches!(err, DbOpenError::Migration(_)),
            "expected sqlx::Error::Migrate, got {err:?}"
        );
        Ok(())
    }
}
