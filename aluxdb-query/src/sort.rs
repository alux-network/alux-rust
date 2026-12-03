use crate::{CellAlg, CellExt};
use alux_shape::Words;
use std::marker::PhantomData;

/// Writes and reads one sort of column value.
///
/// An interpreter states what carries each sort, and how it is written as a cell: a key as an
/// integer, an instant as text in the format its storage uses, a kind as the name its storage
/// writes for it.
pub trait SortAlg<Sort> {
    /// What carries a value of the sort.
    type Carrier;
    /// What one column of one row holds, introduced by a `CellAlg` with the same carrier.
    type Cell;

    /// Writes a carried value.
    fn sort_value(&self, carrier: &Self::Carrier) -> Self::Cell;

    /// Reads a cell written by [`sort_value`](SortAlg::sort_value).
    fn sort_read(&self, cell: &Self::Cell) -> Self::Carrier;
}

/// Writes and reads a column of this sort for an interpreter, so a column's own sort decides how
/// its value is written.
///
/// Built-in sorts write themselves through the interpreter's `CellAlg`; a sort an interpreter
/// carries writes through the interpreter's [`SortAlg`], which
/// [`sorted_by_interpreter!`](crate::sorted_by_interpreter) declares.
pub trait Sorted<This> {
    /// What carries a value of the sort.
    type Carrier;
    /// What one column of one row holds.
    type Cell;

    /// Writes a carried value.
    fn sorted_value(this: &This, carrier: &Self::Carrier) -> Self::Cell;

    /// Reads a cell written by [`sorted_value`](Sorted::sorted_value).
    fn sorted_read(this: &This, cell: &Self::Cell) -> Self::Carrier;
}

/// Names a column of a table, and the sort of what it holds.
///
/// The sort is a marker type. What a column of that sort holds in a given interpreter is the
/// carrier [`SortAlg`] gives it, so code generic over carriers reads and writes each column as its
/// own type, and a value of one sort cannot be written into a column of another.
#[derive(Debug)]
pub struct Column<Sort> {
    /// The column's name.
    pub name: Words<'static>,
    /// The sort of what the column holds.
    pub sort: PhantomData<fn() -> Sort>,
}

/// Sorts a column that holds an integer.
#[derive(Clone, Copy, Debug)]
pub struct Integer;

/// Sorts a column that holds text.
#[derive(Clone, Copy, Debug)]
pub struct Text;

/// Sorts a column that holds a value of another sort, or nothing.
#[derive(Clone, Copy, Debug)]
pub struct Nullable<Sort>(PhantomData<fn() -> Sort>);

/// Sorts a column that holds whether something is so, as an integer.
#[derive(Clone, Copy, Debug)]
pub struct Flag;

// A column copies whatever its sort is: deriving would ask the sort marker to copy.
impl<Sort> Clone for Column<Sort> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Sort> Copy for Column<Sort> {}

impl<This> Sorted<This> for Integer
where
    This: CellAlg,
{
    type Carrier = i64;
    type Cell = This::Cell;

    fn sorted_value(this: &This, carrier: &i64) -> This::Cell {
        this.cell_integer(*carrier)
    }

    /// Reads the integer the cell holds, or zero when it holds none.
    fn sorted_read(this: &This, cell: &This::Cell) -> i64 {
        this.cell_integer_of(cell).unwrap_or_default()
    }
}

impl<This> Sorted<This> for Text
where
    This: CellAlg,
{
    type Carrier = String;
    type Cell = This::Cell;

    fn sorted_value(this: &This, carrier: &String) -> This::Cell {
        this.cell_text(carrier.clone())
    }

    /// Reads the text the cell holds, or empty text when it holds none.
    fn sorted_read(this: &This, cell: &This::Cell) -> String {
        this.cell_text_of(cell).unwrap_or_default()
    }
}

impl<This> Sorted<This> for Flag
where
    This: CellAlg,
{
    type Carrier = bool;
    type Cell = This::Cell;

    fn sorted_value(this: &This, carrier: &bool) -> This::Cell {
        this.cell_integer(i64::from(*carrier))
    }

    fn sorted_read(this: &This, cell: &This::Cell) -> bool {
        this.cell_integer_of(cell).unwrap_or_default() != 0
    }
}

impl<This, Sort, Cell> Sorted<This> for Nullable<Sort>
where
    This: CellAlg<Cell = Cell>,
    Sort: Sorted<This, Cell = Cell>,
{
    type Carrier = Option<Sort::Carrier>;
    type Cell = Cell;

    fn sorted_value(this: &This, carrier: &Self::Carrier) -> Cell {
        carrier.as_ref().map_or_else(|| this.cell_null(), |carrier| Sort::sorted_value(this, carrier))
    }

    fn sorted_read(this: &This, cell: &Cell) -> Self::Carrier {
        (!this.cell_holds_nothing(cell)).then(|| Sort::sorted_read(this, cell))
    }
}

/// Declares that columns of each of the given sorts are written by the interpreter's [`SortAlg`].
#[macro_export]
macro_rules! sorted_by_interpreter {
    ($($sort:ty),* $(,)?) => {
        $(
            impl<This> $crate::Sorted<This> for $sort
            where
                This: $crate::SortAlg<$sort>,
            {
                type Carrier = <This as $crate::SortAlg<$sort>>::Carrier;
                type Cell = <This as $crate::SortAlg<$sort>>::Cell;

                fn sorted_value(this: &This, carrier: &Self::Carrier) -> Self::Cell {
                    $crate::SortAlg::<$sort>::sort_value(this, carrier)
                }

                fn sorted_read(this: &This, cell: &Self::Cell) -> Self::Carrier {
                    $crate::SortAlg::<$sort>::sort_read(this, cell)
                }
            }
        )*
    };
}
