# aluxdb-query-sqlite

Interprets the [`aluxdb-query`](https://docs.rs/aluxdb-query) specification as SQLite statements, and [`alux-shape`](https://docs.rs/alux-shape) terms as SQLite tables.

- **Queries.** A condition is an [`SqlFilter`]: SQL with the values it binds. A selection is one `SELECT`, a change one `UPDATE`, `INSERT`, or `DELETE`. Names are spelled as SQLite tables and columns are, their words joined by underscores ([`spell`]). Changes that must happen together run in one immediate transaction, rolled back if the operation does not finish.
- **Shapes.** [`SqlShapes`] reads a named product as a table: each member a column, its type and whether it may hold nothing taken from its shape. [`SqlShape::create_table`] writes the statement that creates it, and [`SqliteStore::table_columns`] reports what a database's table actually has, so a schema stated as shapes can be checked against an existing database.

It obeys every law `aluxdb-query` states.

```rust
use alux_shape::{FieldAlg, ShapeAlg, ShapeExt};
use aluxdb_query::{Column, ColumnShapeExt, Text};
use aluxdb_query_sqlite::SqlShapes;
use std::marker::PhantomData;

const NAME: Column<Text> = Column { name: &["display", "name"], sort: PhantomData };

let alg = SqlShapes;
let people = alg.named_product(&["people"], vec![alg.key_field(&["id"]), alg.column_field(NAME)]);
assert_eq!(
    people.create_table().as_deref(),
    Some(r#"CREATE TABLE IF NOT EXISTS "people" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "display_name" varchar NOT NULL)"#),
);
```
