use crate::{Column, Flag, Integer, Nullable, Text};
use alux_ext::ext;
use alux_shape::{FieldAlg, ShapeAlg, ShapeOf, Sorts, Words};

impl<Alg> ShapeOf<Alg> for Integer
where
    Alg: ShapeAlg,
{
    type Shape = Alg::Ty;

    fn shape_of(alg: &Alg) -> Alg::Ty {
        alg.int(true, 64)
    }
}

impl<Alg> ShapeOf<Alg> for Text
where
    Alg: ShapeAlg,
{
    type Shape = Alg::Ty;

    fn shape_of(alg: &Alg) -> Alg::Ty {
        alg.text()
    }
}

impl<Alg> ShapeOf<Alg> for Flag
where
    Alg: ShapeAlg,
{
    type Shape = Alg::Ty;

    fn shape_of(alg: &Alg) -> Alg::Ty {
        alg.truth()
    }
}

impl<Alg, Sort> ShapeOf<Alg> for Nullable<Sort>
where
    Alg: ShapeAlg,
    Sort: ShapeOf<Alg, Shape = Alg::Ty>,
{
    type Shape = Alg::Ty;

    fn shape_of(alg: &Alg) -> Alg::Ty {
        alg.opt(Sort::shape_of(alg))
    }
}

/// Derives the members of a table's shape from its columns.
#[ext(name = ColumnShapeExt)]
pub impl<This, Ty, Field> This
where
    This: Sorts<Ty = Ty, Field = Field> + ShapeAlg + FieldAlg,
{
    /// Describes a column as a member of its table's shape: its name, and its sort's shape.
    fn column_field<Sort>(&self, column: Column<Sort>) -> Field
    where
        Sort: ShapeOf<This, Shape = Ty>,
    {
        self.field(column.name, Sort::shape_of(self))
    }

    /// Describes a table's key column, by its name.
    fn key_field(&self, key: Words<'static>) -> Field {
        self.field(key, self.int(true, 64))
    }
}
