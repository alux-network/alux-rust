// A database context with one table of items and a probe ledger, for the migrator's tests.

use alux_shape::ShapeExt as _;
use aluxdb_migration::MigrationProbeAlg;
use aluxdb_query::{Column, ColumnShapeExt as _, FilterAlg, QueryExt as _, StoreAlg, Table, Text};
use aluxdb_query::{HasStoreAlg, StoreTransactionAlg};
use aluxdb_query_sqlite::sqlite_transaction;
use aluxdb_query_sqlite::{SqlShapes, SqliteStore};
use aluxdb_query_value::Row;
use anyhow::{Result, bail};
use rusqlite::Connection;
use std::marker::PhantomData;
use std::path::Path;

pub const ITEMS: Table = Table { name: &["migration_items"] };
const VALUE: Column<Text> = Column { name: &["value"], sort: PhantomData };

/// Holds the connection the tests migrate.
pub struct TestContext(pub SqliteStore);

impl TestContext {
    pub fn in_memory() -> Result<Self> {
        Ok(Self(SqliteStore::new(Connection::open_in_memory()?)))
    }

    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self(SqliteStore::new(Connection::open(path)?)))
    }

    pub fn items(&self) -> usize {
        if self.0.table_columns(ITEMS.name[0]).is_empty() {
            return 0;
        }
        self.0.count(ITEMS, self.0.filter_all())
    }

    #[expect(clippy::unnecessary_wraps, reason = "a migration step returns a result")]
    pub fn schema(&mut self) -> Result<()> {
        self.0.create_table(
            &SqlShapes.named_product(ITEMS.name, vec![SqlShapes.key_field(&["id"]), SqlShapes.column_field(VALUE)]),
        );
        Ok(())
    }

    #[expect(clippy::unnecessary_wraps, reason = "a migration step returns a result")]
    pub fn seed(&mut self) -> Result<()> {
        let row = self.0.put(Row::new(), VALUE, &"seed".to_owned());
        self.0.store_insert(ITEMS, row);
        Ok(())
    }
}

impl TestContext {
    /// Seeds through a nested ALUX atomic operation, which joins the migration's transaction.
    pub fn seed_nested(&mut self) {
        self.0.store_atomically(|store| {
            let row = store.put(Row::new(), VALUE, &"nested".to_owned());
            store.store_insert(ITEMS, row);
        });
    }
}

impl HasStoreAlg for TestContext {
    type Store = SqliteStore;

    fn store(&self) -> &SqliteStore {
        &self.0
    }

    fn store_mut(&mut self) -> &mut SqliteStore {
        &mut self.0
    }
}

impl StoreTransactionAlg for TestContext {
    fn store_transaction<Answer, Failure>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<Answer, Failure>,
    ) -> Result<Answer, Failure> {
        sqlite_transaction(self, operation)
    }
}

impl MigrationProbeAlg for TestContext {
    type Error = anyhow::Error;

    fn probe_run(&mut self) -> Result<()> {
        self.schema()?;
        self.seed()
    }

    fn probe_fail(&mut self) -> Result<()> {
        self.probe_run()?;
        bail!("probe failed")
    }

    fn probe_runs(&self) -> usize {
        self.items()
    }
}
