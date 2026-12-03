use alux_shape::Words;

/// Keeps rows in tables, each keyed by a key the store assigns, held in the column
/// [`store_key_column`](StoreAlg::store_key_column) names.
///
/// Every change is to the rows a filter selects in one table. A transition that must change
/// several tables together runs inside [`store_atomically`](StoreAlg::store_atomically).
pub trait StoreAlg {
    /// A condition on a row, built by a `FilterAlg` with the same carrier.
    type Filter;
    /// A row, built by a `RowAlg` with the same carrier.
    type Row;
    /// What one column of one row holds, built by a `CellAlg` with the same carrier.
    type Cell;
    /// The key the store assigns a row it inserts.
    type Key;

    /// Names the column every table is keyed by.
    fn store_key_column(&self) -> Words<'static>;

    /// Returns what the key column of the row keyed by the key holds.
    fn store_key_cell(&self, key: Self::Key) -> Self::Cell;

    /// Returns the rows the filter selects, ordered by the given columns in turn, at most `limit`
    /// of them. Rows the order does not tell apart come in key order.
    fn store_select(
        &self,
        table: Table,
        filter: Self::Filter,
        order: &[(Words<'static>, Order)],
        limit: Option<usize>,
    ) -> Vec<Self::Row>;

    /// Inserts the row, returning the key the store assigned it.
    fn store_insert(&mut self, table: Table, row: Self::Row) -> Self::Key;

    /// Sets the given columns of every row the filter selects.
    fn store_update(&mut self, table: Table, filter: Self::Filter, changes: Self::Row);

    /// Deletes every row the filter selects.
    fn store_delete(&mut self, table: Table, filter: Self::Filter);

    /// Runs the operation so that every change it makes happens together or not at all.
    fn store_atomically<Answer>(&mut self, operation: impl FnOnce(&mut Self) -> Answer) -> Answer;
}

/// Runs an operation that may fail as one transaction of a store.
pub trait StoreTransactionAlg {
    /// Runs the operation so that its changes happen together when it returns `Ok`, and not at all
    /// when it returns `Err` or unwinds. Inside an enclosing transaction it joins that one, whose
    /// end decides its changes.
    ///
    /// # Errors
    ///
    /// Returns the failure the operation returns.
    fn store_transaction<Answer, Failure>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<Answer, Failure>,
    ) -> Result<Answer, Failure>;
}

/// Projects the store an environment carries.
pub trait HasStoreAlg {
    /// The store the environment carries.
    type Store;

    /// Returns the store.
    fn store(&self) -> &Self::Store;

    /// Returns the store to change.
    fn store_mut(&mut self) -> &mut Self::Store;
}

/// Names a table by its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Table {
    /// The table's name.
    pub name: Words<'static>,
}

/// Says which way rows are ordered by a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Order {
    /// Smallest first.
    Ascending,
    /// Largest first.
    Descending,
}
