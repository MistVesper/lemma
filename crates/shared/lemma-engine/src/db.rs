//! SQLite pools migrated to the workspace schema, with foreign keys enforced (the sqlx default).

use std::path::Path;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

/// Opens the database at `path` in WAL mode, creating it when missing.
pub async fn open(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new().filename(path).create_if_missing(true);
    let options = options.journal_mode(SqliteJournalMode::Wal).synchronous(SqliteSynchronous::Normal);
    migrated(SqlitePoolOptions::new(), options).await
}

/// One connection: every connection to `:memory:` opens its own database.
pub async fn in_memory() -> Result<SqlitePool, sqlx::Error> {
    migrated(SqlitePoolOptions::new().max_connections(1), SqliteConnectOptions::new().in_memory(true)).await
}

async fn migrated(pool: SqlitePoolOptions, options: SqliteConnectOptions) -> Result<SqlitePool, sqlx::Error> {
    let pool = pool.connect_with(options).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}
