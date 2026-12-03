use alux_shape::Words;

/// Builds conditions on a table's rows.
///
/// This is the basic set every store answers. A store that can answer more, such as matching words
/// in a full-text index, states that in an algebra of its own, and code that needs it says so in
/// its bounds.
pub trait FilterAlg {
    /// A condition on a row.
    type Filter;
    /// What one column of one row holds, introduced by a `CellAlg` with the same carrier.
    type Cell;

    /// Holds for every row.
    fn filter_all(&self) -> Self::Filter;

    /// Holds when the column holds the value.
    fn filter_eq(&self, column: Words<'_>, value: Self::Cell) -> Self::Filter;

    /// Holds when the column holds one of the values.
    fn filter_in(&self, column: Words<'_>, values: Vec<Self::Cell>) -> Self::Filter;

    /// Holds when the column holds a value smaller than the given one.
    fn filter_lt(&self, column: Words<'_>, value: Self::Cell) -> Self::Filter;

    /// Holds when the column holds a value larger than the given one.
    fn filter_gt(&self, column: Words<'_>, value: Self::Cell) -> Self::Filter;

    /// Holds when both conditions hold.
    fn filter_and(&self, left: Self::Filter, right: Self::Filter) -> Self::Filter;

    /// Holds when the condition does not.
    fn filter_not(&self, filter: Self::Filter) -> Self::Filter;
}
