use alux_shape::Words;

/// Holds what one column of one row holds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Value {
    /// Nothing.
    Null,
    /// A signed integer.
    Integer(i64),
    /// Text.
    Text(String),
}

impl Value {
    /// Returns the integer this holds, or zero when it holds none.
    pub fn integer(&self) -> i64 {
        match self {
            Value::Integer(integer) => *integer,
            Value::Null | Value::Text(_) => 0,
        }
    }

    /// Returns the text this holds, or nothing when it holds none.
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(text) => Some(text),
            Value::Null | Value::Integer(_) => None,
        }
    }
}

/// Holds the columns of one row by their names, in the order they were set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Row(Vec<(Vec<String>, Value)>);

impl Row {
    /// Makes a row with no columns.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns what the named column holds, or [`Value::Null`] when the row does not have it.
    pub fn get(&self, column: Words<'_>) -> Value {
        self.0.iter().find(|(name, _)| name.iter().eq(column)).map_or(Value::Null, |(_, value)| value.clone())
    }

    /// Sets the named column, replacing what it held.
    pub fn set(&mut self, column: Words<'_>, value: Value) {
        match self.0.iter_mut().find(|(name, _)| name.iter().eq(column)) {
            Some(entry) => entry.1 = value,
            None => self.0.push((column.iter().map(|word| (*word).to_owned()).collect(), value)),
        }
    }

    /// Returns the row with the named column set.
    #[must_use]
    pub fn with(mut self, column: Words<'_>, value: Value) -> Self {
        self.set(column, value);
        self
    }

    /// Returns the columns the row has, as their words, in the order they were set.
    pub fn columns(&self) -> impl Iterator<Item = (&[String], &Value)> {
        self.0.iter().map(|(name, value)| (name.as_slice(), value))
    }

    /// Copies every column of the other row into this one.
    pub fn merge(&mut self, other: &Row) {
        for (name, value) in &other.0 {
            match self.0.iter_mut().find(|(held, _)| held == name) {
                Some(entry) => entry.1 = value.clone(),
                None => self.0.push((name.clone(), value.clone())),
            }
        }
    }
}

/// Declares that an interpreter answers `CellAlg` with [`Value`] and `RowAlg` with [`Row`]; a
/// generic interpreter names its parameters first: `plain_cells!(impl<Policy> Store<Policy>)`.
#[macro_export]
macro_rules! plain_cells {
    (impl<$($generic:ident),*> $interpreter:ty) => {
        impl<$($generic),*> $crate::__CellAlg for $interpreter {
            type Cell = $crate::Value;

            fn cell_null(&self) -> $crate::Value {
                $crate::Value::Null
            }

            fn cell_integer(&self, integer: i64) -> $crate::Value {
                $crate::Value::Integer(integer)
            }

            fn cell_text(&self, text: String) -> $crate::Value {
                $crate::Value::Text(text)
            }

            fn cell_integer_of(&self, cell: &$crate::Value) -> Option<i64> {
                match cell {
                    $crate::Value::Integer(integer) => Some(*integer),
                    _ => None,
                }
            }

            fn cell_text_of(&self, cell: &$crate::Value) -> Option<String> {
                cell.text().map(str::to_owned)
            }
        }

        impl<$($generic),*> $crate::__RowAlg for $interpreter {
            type Row = $crate::Row;
            type Cell = $crate::Value;

            fn row_empty(&self) -> $crate::Row {
                $crate::Row::new()
            }

            fn row_get(&self, row: &$crate::Row, column: &[&str]) -> $crate::Value {
                row.get(column)
            }

            fn row_set(&self, row: $crate::Row, column: &[&str], cell: $crate::Value) -> $crate::Row {
                row.with(column, cell)
            }

            fn row_columns(&self, row: &$crate::Row) -> Vec<(Vec<String>, $crate::Value)> {
                row.columns().map(|(name, value)| (name.to_vec(), value.clone())).collect()
            }
        }
    };
    ($interpreter:ty) => {
        $crate::plain_cells!(impl<> $interpreter);
    };
}

/// Declares that an interpreter carries each of the given key sorts as an `i64`, written as an
/// integer.
#[macro_export]
macro_rules! integer_keys {
    ($interpreter:ty: $($sort:ty),* $(,)?) => {
        $(
            impl $crate::__SortAlg<$sort> for $interpreter {
                type Carrier = i64;
                type Cell = $crate::Value;

                fn sort_value(&self, carrier: &i64) -> $crate::Value {
                    $crate::Value::Integer(*carrier)
                }

                fn sort_read(&self, value: &$crate::Value) -> i64 {
                    value.integer()
                }
            }
        )*
    };
}
