# aluxdb-query-value

`aluxdb-query-value` interprets the cells and rows of [`aluxdb-query`](https://docs.rs/aluxdb-query) as plain values: a [`Value`] is nothing, an integer, or text, and a [`Row`] keeps its columns by name in the order they were set. A store answers `CellAlg` and `RowAlg` with them by declaring [`plain_cells!`], and carries key sorts as integers with [`integer_keys!`].

```rust
use aluxdb_query::{CellAlg, RowAlg};
use aluxdb_query_value::{Value, plain_cells};

struct Store;
plain_cells!(Store);

let row = Store.row_set(Store.row_empty(), &["name"], Store.cell_text("Ada".to_owned()));
assert_eq!(Store.row_get(&row, &["name"]), Value::Text("Ada".to_owned()));
assert_eq!(Store.row_get(&row, &["age"]), Value::Null);
```
