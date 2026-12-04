use alux_ext::ext;
use alux_shape::Words;

/// Introduces and eliminates rows: the cells of one row by their columns' names.
pub trait RowAlg {
    /// A row.
    type Row;
    /// What one column of the row holds, introduced by a `CellAlg` with the same carrier.
    type Cell;

    /// Makes a row with no columns.
    fn row_empty(&self) -> Self::Row;

    /// Returns what the named column holds, or nothing when the row does not have it.
    fn row_get(&self, row: &Self::Row, column: Words<'_>) -> Self::Cell;

    /// Returns the row with the named column set, replacing what it held.
    fn row_set(&self, row: Self::Row, column: Words<'_>, cell: Self::Cell) -> Self::Row;

    /// Returns the columns the row has, as their words, in the order they were set.
    fn row_columns(&self, row: &Self::Row) -> Vec<(Vec<String>, Self::Cell)>;
}

/// Derives combining rows.
#[ext(name = RowExt)]
pub impl<This, Row, Cell> This
where
    This: RowAlg<Row = Row, Cell = Cell>,
{
    /// Returns the row with every column of the other row copied into it.
    fn row_merge(&self, row: Row, other: &Row) -> Row {
        self.row_columns(other).into_iter().fold(row, |row, (name, cell)| {
            let words: Vec<&str> = name.iter().map(String::as_str).collect();
            self.row_set(row, &words, cell)
        })
    }
}
