# aluxdb-query

`aluxdb-query` states what querying shaped tables means: what a column holds, which rows a condition selects, and what a store does with rows. The same query runs over memory, SQLite, or any store that answers it.

```rust
use alux_ext::ext;
use aluxdb_query::{CellAlg, Column, FilterAlg, QueryExt, RowAlg, StoreAlg, Table, Text};
use std::marker::PhantomData;

const PEOPLE: Table = Table { name: &["people"] };
const NAME: Column<Text> = Column { name: &["name"], sort: PhantomData };

#[ext(name = PeopleExt)]
pub impl<This, Filter, Row, Cell> This
where
    This: FilterAlg<Filter = Filter, Cell = Cell>
        + StoreAlg<Filter = Filter, Row = Row, Cell = Cell>
        + RowAlg<Row = Row, Cell = Cell>
        + CellAlg<Cell = Cell>,
{
    /// Enrolls a person, unless someone has the name already.
    fn person_enroll(&mut self, name: &str) -> bool {
        let named = self.is(NAME, &name.to_owned());
        if self.exists(PEOPLE, named) {
            return false;
        }
        let row = self.put(self.row_empty(), NAME, &name.to_owned());
        self.store_insert(PEOPLE, row);
        true
    }

    fn people_names(&self) -> Vec<String> {
        self.column(PEOPLE, self.filter_all(), NAME)
    }
}
```

A store is whatever answers [`StoreAlg`], [`FilterAlg`], [`RowAlg`], and [`CellAlg`]; the term above is a method of every one. [`aluxdb-query-value`](https://docs.rs/aluxdb-query-value) answers the last two with plain values.

## Typed columns over untyped rows

A row holds cells, each nothing, an integer, or text, in whatever carrier the store chooses. A [`Column`] adds the sort of what it holds, and an interpreter states what carries each sort through [`SortAlg`]. Code generic over carriers reads and writes rows only through [`QueryExt`], so a column of users' keys takes and gives the interpreter's user carrier, and putting a room's key there does not compile, even when every key is an integer underneath.

| Item | Meaning |
| --- | --- |
| [`CellAlg`], [`CellExt`] | What one column of one row holds: nothing, an integer, or text |
| [`RowAlg`], [`RowExt`] | A row as its cells by column name, and merging rows |
| [`Table`], [`StoreAlg::store_key_column`] | A table by its words, keyed by a key the store assigns in the column it names |
| [`Column`], [`SortAlg`], [`Sorted`] | A column by its words and sort, and how each sort is written and read |
| [`FilterAlg`] | Conditions on rows: all, equal, among, smaller, larger, both, not |
| [`StoreAlg`] | Selecting, inserting (answering the key the store assigned), updating, and deleting rows, and running changes atomically |
| [`StoreTransactionAlg`] | Running an operation that may fail as one transaction: committing what succeeds, rolling back what fails or unwinds |
| [`HasStoreAlg`] | Projecting the store an environment carries |
| [`QueryExt`] | Reading and writing rows through typed columns, and inserting a row keyed as a column's sort |
| [`ColumnShapeExt`] | A column, or the key, as a member of its table's shape |

## Extending queries

[`FilterAlg`] is the set every store answers. A store that answers more, such as a full-text match, states it in an algebra of its own, and code that needs it says so in its bounds.

The laws are programs checked by [`alux-laws-check`](https://docs.rs/alux-laws-check), over a small table ([`PEOPLE`], described by [`PeopleShapeExt`]): [`query_laws()`] covers new keys on every insert, what each filter selects, ordering and limits, changes that touch only the selected rows, and comparisons with nothing, which never hold; [`transaction_laws()`] covers transactions that commit only what succeeds and nested ones that join the enclosing one; [`cell_laws()`] covers cells and rows, over [`Made`], [`SetColumns`], and [`MergedColumns`]. The laws compile under the `laws` feature, which an interpreter enables in its `[dev-dependencies]`.
