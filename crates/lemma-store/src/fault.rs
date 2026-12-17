//! Database faults that tests of crates built on the store inject through the
//! `test-util` feature, keeping table names and SQL inside the store.

use crate::db::DbPool;

/// A store table a test removes so every query on it fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    /// Provider configurations.
    Providers,
    /// Web search and fetch backend configurations.
    WebProviders,
    /// The session index rebuilt from `.jsonl` logs.
    SessionIndex,
}

/// Drops `table`.
///
/// # Errors
///
/// The `sqlx` error when the statement fails.
pub async fn drop_table(db: &DbPool, table: Table) -> Result<(), sqlx::Error> {
    let statement = match table {
        Table::Providers => "DROP TABLE providers",
        Table::WebProviders => "DROP TABLE web_providers",
        Table::SessionIndex => "DROP TABLE session_index",
    };
    sqlx::query(statement).execute(db.pool()).await?;
    Ok(())
}

/// Makes every session index update fail until [`allow_session_index_updates`].
///
/// # Errors
///
/// The `sqlx` error when the statement fails.
pub async fn refuse_session_index_updates(db: &DbPool) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(
        "CREATE TRIGGER refuse_index_write BEFORE UPDATE ON session_index
         BEGIN
             SELECT RAISE(ABORT, 'index write refused');
         END;",
    )
    .execute(db.pool())
    .await?;
    Ok(())
}

/// Lifts [`refuse_session_index_updates`].
///
/// # Errors
///
/// The `sqlx` error when the statement fails.
pub async fn allow_session_index_updates(db: &DbPool) -> Result<(), sqlx::Error> {
    sqlx::query("DROP TRIGGER refuse_index_write")
        .execute(db.pool())
        .await?;
    Ok(())
}

/// Overwrites the checksum of every applied migration, so the next
/// [`db::open`](crate::db::open) of the same file fails migration.
///
/// # Errors
///
/// The `sqlx` error when the statement fails.
pub async fn corrupt_migration_checksums(db: &DbPool) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE _sqlx_migrations SET checksum = X'00'")
        .execute(db.pool())
        .await?;
    Ok(())
}
