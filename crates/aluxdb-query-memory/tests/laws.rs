//! Holds the in-memory store to every law `aluxdb-query` states, and to its own constraints.

use alux_laws::LawsCompositionExt as _;
use alux_laws_check::{Run, SubjectLawsExt as _};
use aluxdb_query::{Made, MergedColumns, SetColumns, cell_laws, query_laws, transaction_laws};
use aluxdb_query_memory::MemoryStore;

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
fn a_store_in_memory_obeys_the_query_laws() {
    cell_data(MemoryStore::new.check()).obeys(query_laws().join(transaction_laws()).join(cell_laws()));
}

mod constraints {
    use aluxdb_query::{FilterAlg, StoreAlg, Table};
    use aluxdb_query_memory::{MemoryConstraints, MemoryStore};
    use aluxdb_query_value::{Row, Value};
    use aluxdb_schema::{SchemaAlg, SchemaExt};
    use std::panic::{AssertUnwindSafe, catch_unwind};

    const ROOMS: Table = Table { name: &["rooms"] };
    const MEMBERSHIPS: Table = Table { name: &["memberships"] };

    fn store() -> MemoryStore {
        let alg = MemoryConstraints;
        let schema = alg.schema_define(
            alg.schema_version("1"),
            vec![
                alg.schema_table("rooms", vec![alg.required(alg.string("name"))]),
                alg.schema_table(
                    "memberships",
                    vec![
                        alg.required(alg.integer("room_id")),
                        alg.optional(alg.schema_default_text(alg.string("involvement"), "mentions")),
                        alg.unique_index(&["room_id"], "index_memberships_on_room_id"),
                    ],
                ),
                alg.schema_foreign_key("memberships", "rooms", None),
            ],
        );
        MemoryStore::constrained(schema)
    }

    fn refused(change: impl FnOnce(&mut MemoryStore)) -> bool {
        let mut store = store();
        let room = store.store_insert(ROOMS, Row::new().with(&["name"], Value::Text("lounge".into())));
        assert_eq!(room, 1);
        catch_unwind(AssertUnwindSafe(|| change(&mut store))).is_err()
    }

    #[test]
    fn fills_defaults_and_keeps_rows_that_hold() {
        let mut store = store();
        let room = store.store_insert(ROOMS, Row::new().with(&["name"], Value::Text("lounge".into())));
        store.store_insert(MEMBERSHIPS, Row::new().with(&["room", "id"], Value::Integer(room)));
        let rows = store.store_select(MEMBERSHIPS, store.filter_all(), &[], None);
        assert_eq!(rows[0].get(&["involvement"]), Value::Text("mentions".into()));
    }

    #[test]
    fn refuses_what_a_database_refuses() {
        assert!(refused(|store| {
            store.store_insert(ROOMS, Row::new());
        }));
        assert!(refused(|store| {
            store
                .store_insert(ROOMS, Row::new().with(&["name"], Value::Text("x".into())).with(&["color"], Value::Null));
        }));
        assert!(refused(|store| {
            store.store_insert(Table { name: &["nowhere"] }, Row::new());
        }));
        assert!(refused(|store| {
            store.store_insert(MEMBERSHIPS, Row::new().with(&["room", "id"], Value::Integer(9)));
        }));
        assert!(refused(|store| {
            store.store_insert(MEMBERSHIPS, Row::new().with(&["room", "id"], Value::Integer(1)));
            store.store_insert(MEMBERSHIPS, Row::new().with(&["room", "id"], Value::Integer(1)));
        }));
        assert!(refused(|store| {
            store.store_insert(MEMBERSHIPS, Row::new().with(&["room", "id"], Value::Integer(1)));
            let room = store.filter_eq(&["id"], Value::Integer(1));
            store.store_delete(ROOMS, room);
        }));
    }
}
