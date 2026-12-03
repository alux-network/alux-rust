# aluxdb-migration-sqlite

Interprets `aluxdb-migration` in SQLite. `SqliteMigrator` declares migrations over a context that holds a `SqliteStore` (`BorrowMut<SqliteStore>`) and keeps the completion ledger (`app_migrations`). It applies each migration in its own immediate fallible transaction (`StoreTransactionAlg`, interpreted by `aluxdb-query-sqlite`'s `sqlite_transaction`): it rechecks the ledger under the write lock, observes a baseline's evidence before running anything, runs or adopts the migration, and records completion before committing. A returned error or an unwind rolls the step back. Steps run on the context's connection only and must not commit on their own; the migrator refuses to run inside an outer transaction.

`ensure_sqlite_schema` and `sqlite_tables` are what an application's context uses to interpret `ProvisionAlg`: the first creates missing ALUX schema objects without touching existing ones, the second lists the application tables for baseline evidence.
