# aluxdb-schema-ruby

Writes a [`aluxdb-schema`](https://docs.rs/aluxdb-schema) term as the Ruby a Rails application keeps in `db/schema.rb`, exactly as Rails' schema dumper writes it: the preamble, the `define` with its version, each `create_table` block, the foreign keys, and the virtual tables. [`RubySchema`] takes the Rails version the dumper names (`ActiveRecord::Schema[8.2]`).

```rust
use aluxdb_schema::{SchemaAlg, SchemaExt};
use aluxdb_schema_ruby::RubySchema;

let alg = RubySchema::new("8.2");
let ruby = alg.schema_define(
    alg.schema_version("20240101000000"),
    vec![alg.schema_table("rooms", vec![alg.required(alg.string("name"))])],
);
assert!(ruby.contains("ActiveRecord::Schema[8.2].define(version: 2024_01_01_000000) do\n"));
assert!(ruby.contains("  create_table \"rooms\", force: :cascade do |t|\n    t.string \"name\", null: false\n  end\n"));
```

## Read as Rails

Each operation of the term is written as the `db/schema.rb` form Rails dumps for it:

| Rails | Here |
| --- | --- |
| `ActiveRecord::Schema.define(version:)` | `schema_define` at a `schema_version` |
| `create_table name do \|t\| … end` | `schema_table` |
| `t.string`, `t.text`, `t.integer`, `t.bigint`, `t.datetime`, `t.json` | `schema_string`, `schema_text`, `schema_integer`, `schema_bigint`, `schema_datetime`, `schema_json` |
| `null: false`, `default:`, `limit:` | `schema_not_null`, `schema_default_integer` or `schema_default_text`, `schema_limit` |
| `t.index [columns], name:, unique:` | `schema_index` |
| `add_foreign_key from, to, column:` | `schema_foreign_key` |
| `create_virtual_table name, module, [arguments]` | `schema_virtual_table` |

Rails reads its schema file to load a database and writes it when it dumps one. The schema is the term, and the Ruby file is one of its readings.
