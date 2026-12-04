use crate::{SqliteMigration, ensure_sqlite_schema};
use alux_shape::ShapeExt as _;
use aluxdb_migration::{
    BaselineState, HasMigrationContextAlg, MigrationAlg, MigrationOutcome, MigrationRefusal, MigrationSyntaxAlg,
};
use aluxdb_query::{Column, ColumnShapeExt as _, FilterAlg, QueryExt as _, StoreAlg, Table, Text};
use aluxdb_query::{HasStoreAlg, StoreTransactionAlg};
use aluxdb_query_sqlite::{SqlShapes, SqliteStore};
use aluxdb_query_value::Row;
use aluxdb_schema::{SchemaAlg, SchemaExt as _};
use aluxdb_schema_sqlite::SqliteObjects;
use anyhow::{Context as _, Result, ensure};
use std::marker::PhantomData;

pub(crate) const MIGRATIONS: Table = Table { name: &["app_migrations"] };
const MIGRATION_ID: Column<Text> = Column { name: &["migration", "id"], sort: PhantomData };

/// Applies migrations to a context holding one SQLite connection, recording each completion in
/// `app_migrations`.
pub struct SqliteMigrator<'a, Context> {
    pub(crate) context: &'a mut Context,
}

impl<'a, Context> SqliteMigrator<'a, Context>
where
    Context: HasStoreAlg<Store = SqliteStore> + StoreTransactionAlg,
{
    /// Prepares the completion ledger on the context's connection.
    ///
    /// # Errors
    ///
    /// Refuses to run inside an open transaction, and returns SQLite's failure to create the
    /// ledger.
    pub fn new(context: &'a mut Context) -> Result<Self> {
        ensure!(context.store().connection().is_autocommit(), "migrations require their own transaction");
        context.store_transaction(|context| -> Result<()> {
            let store = context.store_mut();
            let schema = SqliteObjects.schema_define(
                SqliteObjects.schema_version("1"),
                vec![SqliteObjects.schema_table(
                    MIGRATIONS.name[0],
                    vec![
                        SqliteObjects.required(SqliteObjects.string("migration_id")),
                        SqliteObjects.unique_index(&["migration_id"], "index_app_migrations_on_migration_id"),
                    ],
                )],
            );
            ensure_sqlite_schema(store, &schema)?;
            store.create_table(&SqlShapes.named_product(
                MIGRATIONS.name,
                vec![SqlShapes.key_field(&["id"]), SqlShapes.column_field(MIGRATION_ID)],
            ));
            Ok(())
        })?;
        Ok(Self { context })
    }
}

impl<Context> MigrationSyntaxAlg for SqliteMigrator<'_, Context> {
    type Migration = SqliteMigration<Context>;
    type Id = String;
    type Context = Context;
    type Error = anyhow::Error;

    fn migration_named(&self, id: &'static str) -> String {
        id.to_owned()
    }

    fn migration(&self, id: String, step: fn(&mut Context) -> Result<()>) -> SqliteMigration<Context> {
        SqliteMigration { id, step, evidence: None }
    }

    fn migration_baseline(
        &self,
        id: String,
        step: fn(&mut Context) -> Result<()>,
        evidence: fn(&Context) -> Result<BaselineState>,
    ) -> SqliteMigration<Context> {
        SqliteMigration { id, step, evidence: Some(evidence) }
    }
}

impl<Context> HasMigrationContextAlg for SqliteMigrator<'_, Context> {
    type Context = Context;

    fn migration_context(&mut self) -> &mut Context {
        self.context
    }
}

impl<Context> MigrationAlg for SqliteMigrator<'_, Context>
where
    Context: HasStoreAlg<Store = SqliteStore> + StoreTransactionAlg,
{
    type Migration = SqliteMigration<Context>;
    type Id = String;
    type Error = anyhow::Error;

    fn migration_id(&self, migration: &SqliteMigration<Context>) -> String {
        migration.id.clone()
    }

    fn migration_same_namespace(&self, id: &String, other: &String) -> bool {
        namespace(id) == namespace(other)
    }

    fn migration_apply(&mut self, migration: &SqliteMigration<Context>) -> Result<MigrationOutcome> {
        ensure!(self.context.store().connection().is_autocommit(), "migrations require their own transaction");
        let id = migration.id.clone();
        self.context
            .store_transaction(|context| -> Result<MigrationOutcome> {
                if context.store().exists(MIGRATIONS, context.store().is(MIGRATION_ID, &id)) {
                    return Ok(MigrationOutcome::AlreadyApplied);
                }
                let outcome = match migration.evidence.map(|observe| observe(context)).transpose()? {
                    Some(BaselineState::Matches) => MigrationOutcome::AdoptedBaseline,
                    Some(BaselineState::Incompatible) => {
                        return Err(MigrationRefusal::IncompatibleBaseline(migration.id.clone()).into());
                    }
                    Some(BaselineState::Fresh) | None => {
                        (migration.step)(context)?;
                        MigrationOutcome::Applied
                    }
                };
                let store = context.store_mut();
                let row = store.put(Row::new(), MIGRATION_ID, &id);
                store.store_insert(MIGRATIONS, row);
                Ok(outcome)
            })
            .with_context(|| format!("applying migration {}", migration.id))
    }

    fn migrations_recorded(&self) -> Result<Vec<String>> {
        let store = self.context.store();
        Ok(store.column(MIGRATIONS, store.filter_all(), MIGRATION_ID))
    }
}

/// Returns the application namespace of an identity written `namespace/name`.
fn namespace(id: &str) -> &str {
    id.split_once('/').map_or(id, |(namespace, _)| namespace)
}
