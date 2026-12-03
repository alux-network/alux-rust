use alux_ext::ext;

/// Introduces and eliminates what one column of one row holds: nothing, a signed integer, or text.
///
/// The interpreter chooses the carrier, so a store keeps cells as its storage does.
pub trait CellAlg {
    /// What one column of one row holds.
    type Cell;

    /// Holds nothing.
    fn cell_null(&self) -> Self::Cell;

    /// Holds a signed integer.
    fn cell_integer(&self, integer: i64) -> Self::Cell;

    /// Holds text.
    fn cell_text(&self, text: String) -> Self::Cell;

    /// Returns the integer the cell holds, or nothing when it holds none.
    fn cell_integer_of(&self, cell: &Self::Cell) -> Option<i64>;

    /// Returns the text the cell holds, or nothing when it holds none.
    fn cell_text_of(&self, cell: &Self::Cell) -> Option<String>;
}

/// Derives what follows from a cell's three forms.
#[ext(name = CellExt)]
pub impl<This, Cell> This
where
    This: CellAlg<Cell = Cell>,
{
    /// Tells whether the cell holds nothing: neither an integer nor text.
    fn cell_holds_nothing(&self, cell: &Cell) -> bool {
        self.cell_integer_of(cell).is_none() && self.cell_text_of(cell).is_none()
    }
}
