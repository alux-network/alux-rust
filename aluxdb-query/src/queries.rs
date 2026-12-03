use crate::{CellAlg, Column, FilterAlg, Order, RowAlg, Sorted, StoreAlg, Table};
use alux_ext::ext;

/// Derives typed reading and writing of rows, so code generic over carriers states each column's
/// sort once, where the column is named.
#[ext(name = QueryExt)]
pub impl<This, Filter, Row, Cell> This
where
    This: FilterAlg<Filter = Filter, Cell = Cell>
        + StoreAlg<Filter = Filter, Row = Row, Cell = Cell>
        + RowAlg<Row = Row, Cell = Cell>
        + CellAlg<Cell = Cell>,
{
    /// Writes a carried value of the column's sort.
    fn value_of<Sort, Carrier>(&self, _column: Column<Sort>, carrier: &Carrier) -> Cell
    where
        Sort: Sorted<This, Carrier = Carrier, Cell = Cell>,
    {
        Sort::sorted_value(self, carrier)
    }

    /// Reads what the row holds in the column, as the column's sort.
    fn read<Sort, Carrier>(&self, row: &Row, column: Column<Sort>) -> Carrier
    where
        Sort: Sorted<This, Carrier = Carrier, Cell = Cell>,
    {
        Sort::sorted_read(self, &self.row_get(row, column.name))
    }

    /// Returns the row with the column set to the carried value.
    fn put<Sort, Carrier>(&self, row: Row, column: Column<Sort>, carrier: &Carrier) -> Row
    where
        Sort: Sorted<This, Carrier = Carrier, Cell = Cell>,
    {
        self.row_set(row, column.name, Sort::sorted_value(self, carrier))
    }

    /// Holds when the column holds the carried value.
    fn is<Sort, Carrier>(&self, column: Column<Sort>, carrier: &Carrier) -> Filter
    where
        Sort: Sorted<This, Carrier = Carrier, Cell = Cell>,
    {
        self.filter_eq(column.name, Sort::sorted_value(self, carrier))
    }

    /// Holds when the column holds one of the carried values.
    fn among<Sort, Carrier>(&self, column: Column<Sort>, carriers: &[Carrier]) -> Filter
    where
        Sort: Sorted<This, Carrier = Carrier, Cell = Cell>,
    {
        self.filter_in(column.name, carriers.iter().map(|carrier| Sort::sorted_value(self, carrier)).collect())
    }

    /// Holds when the row's columns hold what the given row's columns hold.
    fn matching(&self, row: &Row) -> Filter {
        self.row_columns(row).into_iter().fold(self.filter_all(), |filter, (name, cell)| {
            let words: Vec<&str> = name.iter().map(String::as_str).collect();
            self.filter_and(filter, self.filter_eq(&words, cell))
        })
    }

    /// Returns what the row holds in the key column.
    fn row_key(&self, row: &Row) -> Cell {
        self.row_get(row, self.store_key_column())
    }

    /// Holds when the row is keyed by the key column's carried value.
    fn keyed<Sort, Carrier>(&self, _key: Column<Sort>, carrier: &Carrier) -> Filter
    where
        Sort: Sorted<This, Carrier = Carrier, Cell = Cell>,
    {
        self.filter_eq(self.store_key_column(), Sort::sorted_value(self, carrier))
    }

    /// Inserts the row, returning the key the store assigned it as the key column's sort.
    fn insert<Sort, Carrier>(&mut self, table: Table, row: Row, _key: Column<Sort>) -> Carrier
    where
        Sort: Sorted<This, Carrier = Carrier, Cell = Cell>,
    {
        let key = self.store_insert(table, row);
        Sort::sorted_read(self, &self.store_key_cell(key))
    }

    /// Returns the rows the filter selects, in key order.
    fn rows(&self, table: Table, filter: Filter) -> Vec<Row> {
        self.store_select(table, filter, &[(self.store_key_column(), Order::Ascending)], None)
    }

    /// Returns the first row the filter selects, in key order.
    fn first(&self, table: Table, filter: Filter) -> Option<Row> {
        self.store_select(table, filter, &[(self.store_key_column(), Order::Ascending)], Some(1)).into_iter().next()
    }

    /// Reads the column of every row the filter selects, in key order.
    fn column<Sort, Carrier>(&self, table: Table, filter: Filter, column: Column<Sort>) -> Vec<Carrier>
    where
        Sort: Sorted<This, Carrier = Carrier, Cell = Cell>,
    {
        self.rows(table, filter).iter().map(|row| self.read(row, column)).collect()
    }

    /// Tells whether the filter selects any row.
    fn exists(&self, table: Table, filter: Filter) -> bool {
        !self.store_select(table, filter, &[], Some(1)).is_empty()
    }

    /// Counts the rows the filter selects.
    fn count(&self, table: Table, filter: Filter) -> usize {
        self.store_select(table, filter, &[], None).len()
    }
}
