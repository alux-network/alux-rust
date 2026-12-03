//! Holds the SQLite store to every law `aluxdb-query` states, and to its own schema and transactions.

use alux_laws::LawsCompositionExt as _;
use alux_laws_check::{Run, SubjectLawsExt as _};
use aluxdb_query::{Made, MergedColumns, PeopleShapeExt, SetColumns, cell_laws, query_laws, transaction_laws};
use aluxdb_query_sqlite::{ColumnDefinition, SqlShape, SqlShapes, SqliteStore};
use rusqlite::Connection;

fn store() -> SqliteStore {
    let store = SqliteStore::new(Connection::open_in_memory().expect("in-memory database"));
    store.create_table(&SqlShapes.people_shape());
    store
}

/// The cells and columns every store is checked on.
fn cell_data<C, M>(run: Run<C, M>) -> Run<C, M>
where
    C: 'static,
{
    run.input(Made { integer: -7, text: "seven".to_owned() })
        .input(SetColumns { first: &["name"], second: &["age"], unset: &["nickname"] })
        .input(MergedColumns { kept: &["name"], shared: &["age"] })
}

#[test]
fn a_sqlite_store_obeys_the_query_laws() {
    cell_data(store.check()).obeys(query_laws().join(transaction_laws()).join(cell_laws()));
}

#[test]
fn reads_a_shape_as_a_table() {
    let shape = SqlShapes.people_shape();
    assert_eq!(
        shape.create_table().as_deref(),
        Some(
            r#"CREATE TABLE IF NOT EXISTS "people" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "name" varchar NOT NULL, "age" integer NOT NULL, "nickname" varchar)"#
        )
    );
    assert_eq!(store().table_columns("people").len(), 4);
}

#[test]
fn brings_an_existing_table_up_to_its_shape() {
    let store = SqliteStore::new(Connection::open_in_memory().expect("in-memory database"));
    let initial = SqlShape::Table {
        name: Some("changes".to_owned()),
        columns: vec![
            ColumnDefinition { name: "id".to_owned(), sql_type: "integer", nullable: false },
            ColumnDefinition { name: "kind".to_owned(), sql_type: "varchar", nullable: false },
        ],
    };
    let grown = SqlShape::Table {
        name: Some("changes".to_owned()),
        columns: [
            initial.table().unwrap().1.to_owned(),
            vec![ColumnDefinition { name: "generation".to_owned(), sql_type: "integer", nullable: false }],
        ]
        .concat(),
    };
    store.create_table(&initial);
    store.create_table(&grown);
    let columns = store.table_columns("changes");
    assert_eq!(columns.len(), 3);
    assert!(columns.iter().find(|column| column.name == "generation").unwrap().nullable);
}

mod transactions {
    use super::store;
    use aluxdb_query::{FilterAlg, HasStoreAlg, QueryExt};
    use aluxdb_query::{PEOPLE, QueryFixturesExt as _};
    use aluxdb_query_sqlite::{SqliteStore, sqlite_transaction};
    use std::panic::{AssertUnwindSafe, catch_unwind};

    struct Context(SqliteStore);

    impl HasStoreAlg for Context {
        type Store = SqliteStore;

        fn store(&self) -> &SqliteStore {
            &self.0
        }

        fn store_mut(&mut self) -> &mut SqliteStore {
            &mut self.0
        }
    }

    fn people(context: &Context) -> usize {
        context.store().count(PEOPLE, context.store().filter_all())
    }

    #[test]
    fn commits_what_succeeds_and_rolls_back_what_fails() {
        let mut context = Context(store());
        let failed: Result<(), &str> = sqlite_transaction(&mut context, |context| {
            context.store_mut().fixture_person("ada", 36, None);
            Err("refused")
        });
        assert_eq!(failed, Err("refused"));
        assert_eq!(people(&context), 0);
        let committed: Result<(), ()> = sqlite_transaction(&mut context, |context| {
            context.store_mut().fixture_person("bob", 41, None);
            Ok(())
        });
        assert_eq!(committed, Ok(()));
        assert_eq!(people(&context), 1);
    }

    #[test]
    fn rolls_back_an_unwind_and_leaves_the_connection_usable() {
        let mut context = Context(store());
        let unwound = catch_unwind(AssertUnwindSafe(|| {
            let _: Result<(), ()> = sqlite_transaction(&mut context, |context| {
                context.store_mut().fixture_person("ada", 36, None);
                panic!("unwinding");
            });
        }));
        assert!(unwound.is_err());
        assert_eq!(people(&context), 0);
        let committed: Result<(), ()> = sqlite_transaction(&mut context, |context| {
            context.store_mut().fixture_person("bob", 41, None);
            Ok(())
        });
        assert_eq!(committed, Ok(()));
        assert_eq!(people(&context), 1);
    }
}
