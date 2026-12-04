# aluxdb-query-memory

Interprets the [`aluxdb-query`](https://docs.rs/aluxdb-query) specification over tables kept in memory: each table a map from key to row, keys assigned in insertion order. A condition is a [`Predicate`] over a row; ordering follows [`Value`](aluxdb_query_value::Value)'s order, and nothing compares with a null, as in SQL.

A store made with [`MemoryStore::constrained`] keeps a [`aluxdb-schema`](https://docs.rs/aluxdb-schema)'s constraints as a database does: [`MemoryConstraints`] reads the schema, defaults fill what an insert leaves out, and a change that breaks the schema panics: an undeclared table or column, nothing in a required column, a second row with a unique index's values, a foreign key to no row, or a deleted row something still refers to. Values are not checked against column types, as SQLite does not check them.

It obeys every law `aluxdb-query` states.

```rust
use aluxdb_query::{FilterAlg, StoreAlg, Table};
use aluxdb_query_value::{Row, Value};
use aluxdb_query_memory::MemoryStore;

let people = Table { name: &["people"] };
let mut store = MemoryStore::new();
store.store_insert(people, Row::new().with(&["name"], Value::Text("ada".into())));
store.store_insert(people, Row::new().with(&["name"], Value::Text("bob".into())));

let ada = store.filter_eq(&["name"], Value::Text("ada".into()));
assert_eq!(store.store_select(people, ada, &[], None).len(), 1);
```
