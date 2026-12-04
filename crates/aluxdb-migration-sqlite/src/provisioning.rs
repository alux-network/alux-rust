use aluxdb_query_sqlite::SqliteStore;
use aluxdb_schema_sqlite::SqliteObject;
use anyhow::Result;

/// Creates missing ALUX schema objects while preserving existing tables and rows.
/// Runs on the supplied connection, including any surrounding migration transaction.
///
/// # Errors
///
/// Returns SQLite's failure to inspect the catalog or run a statement.
pub fn ensure_sqlite_schema(store: &SqliteStore, objects: &[SqliteObject]) -> Result<()> {
    let connection = store.connection();
    for object in objects {
        let (exists, statement) = match object {
            SqliteObject::Table { name, create } => (
                connection.prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1")?.exists([name])?,
                create,
            ),
            SqliteObject::Index { name, create } => (
                connection.prepare("SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = ?1")?.exists([name])?,
                create,
            ),
            SqliteObject::Column { table, name, add } => {
                (connection.prepare("SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2")?.exists([table, name])?, add)
            }
        };
        if !exists {
            connection.execute_batch(statement)?;
        }
    }
    Ok(())
}

/// Lists the application tables the database holds, leaving out SQLite's own and the ledger.
///
/// # Errors
///
/// Returns SQLite's failure to read the catalog.
pub fn sqlite_tables(store: &SqliteStore) -> Result<Vec<String>> {
    let mut statement = store.connection().prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name != 'app_migrations' ORDER BY name",
    )?;
    let names = statement.query_map([], |row| row.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(names)
}
