# aluxdb-schema-sqlite

Writes a [`aluxdb-schema`](https://docs.rs/aluxdb-schema) term as the SQLite statements that create it: each table keyed by `"id" integer PRIMARY KEY AUTOINCREMENT NOT NULL`, its columns in SQLite's types (`varchar`, `varchar(16)`, `text`, `integer`, `bigint`, `datetime(6)`, `json`) with their defaults and `NOT NULL`, its foreign keys inline and named by their table and column ([`foreign_key_name`]), followed by its indexes, then the virtual tables.

```rust
use aluxdb_schema::{SchemaAlg, SchemaExt};
use aluxdb_schema_sqlite::SqliteSchema;

let alg = SqliteSchema;
let statements = alg.schema_define(
    alg.schema_version("20240101000000"),
    vec![alg.schema_table("rooms", vec![alg.required(alg.string("name"))])],
);
assert_eq!(statements, [r#"CREATE TABLE "rooms" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "name" varchar NOT NULL)"#]);
```
