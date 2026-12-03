# aluxdb-schema

`aluxdb-schema` describes the shape of a relational database: which tables exist, what each column holds, and the rules every row must keep.

## What a schema is

In a relational database, data lives in tables. A table is a set of rows, and every row has the same columns. The schema is the description of all of that, separate from the rows themselves:

- **Tables.** Each table has a name, and each of its rows a key: here an integer `id` the database assigns.
- **Columns.** Each column has a name and a type (text, integer, date and time, JSON), and options: whether it may be empty (`NULL`), its default, a length limit.
- **Indexes.** An index makes finding rows by some columns fast. A *unique* index also forbids two rows with the same values in those columns, such as two users with one email address.
- **Foreign keys.** A foreign key says a column holds the key of a row in another table, such as a message's `room_id` naming a room. The database refuses a row that names a room that does not exist.
- **Virtual tables.** A table whose rows a module stores and queries, such as SQLite's `fts5`, which keeps a full-text index of what is written into it. It is read and written like any table, but it is neither a view (a saved query) nor code run by the database.
- **A version.** The schema says which migration it reflects, so a database knows how far it is.

## A schema is a term

Here a schema is a value built from the operations of [`SchemaAlg`]. The term says nothing about how it is used; each interpretation reads the same term its own way:

```rust
use alux_ext::ext;
use aluxdb_schema::{SchemaAlg, SchemaExt};

#[ext(name = ChatSchemaExt)]
pub impl<This, Schema> This
where
    This: SchemaAlg<Schema = Schema>,
{
    fn chat_schema(&self) -> Schema {
        let rooms = self.schema_table("rooms", vec![
            self.optional(self.string("name")),
            self.required(self.datetime("created_at")),
        ]);
        let messages = self.schema_table("messages", vec![
            self.required(self.integer("room_id")),
            self.optional(self.text("body")),
            self.index(&["room_id"], "index_messages_on_room_id"),
        ]);
        let belongs = self.schema_foreign_key("messages", "rooms", None);
        self.schema_define(self.schema_version("20240101000000"), vec![rooms, messages, belongs])
    }
}
```

The same `chat_schema` becomes:

- the `CREATE TABLE`, `CREATE INDEX`, and foreign key statements that build a SQLite database ([`aluxdb-schema-sqlite`](https://docs.rs/aluxdb-schema-sqlite));
- the constraints an in-memory store checks on every write: no `NULL` where one is forbidden, no duplicate in a unique index, no key naming a missing row ([`aluxdb-query-memory`](https://docs.rs/aluxdb-query-memory));
- a readable file describing the database ([`aluxdb-schema-ruby`](https://docs.rs/aluxdb-schema-ruby)).

Because one term feeds all of them, the database a program creates, the rules its tests enforce, and the description people read cannot disagree.

## Operations

| Operation | States |
| --- | --- |
| [`SchemaAlg::schema_version`], [`SchemaAlg::schema_define`] | The whole schema: its version and its statements |
| [`SchemaAlg::schema_table`] | A table with its columns and indexes |
| [`SchemaAlg::schema_string`] and its siblings, one per storage type | A column of that type; [`SchemaExt::string`], [`SchemaExt::integer`], [`SchemaExt::datetime`], and their siblings name each |
| [`SchemaAlg::schema_not_null`], [`SchemaAlg::schema_default_integer`], [`SchemaAlg::schema_default_text`], [`SchemaAlg::schema_limit`] | A column's constraints: whether it may be empty, its default, its length limit |
| [`SchemaAlg::schema_column`] | A column added to its table; [`SchemaExt::optional`] and [`SchemaExt::required`] add one that may or must hold something |
| [`SchemaAlg::schema_index`] | An index, unique or not; [`SchemaExt::index`], [`SchemaExt::unique_index`] |
| [`SchemaAlg::schema_foreign_key`] | A column naming a row of another table; without a column, [`SchemaConventionExt::conventional_foreign_key`] names it after the table (`rooms` → `room_id`) |
| [`SchemaAlg::schema_virtual_table`] | A table a module provides |
