use alux_ext::ext;

/// Defines a relational database schema.
///
/// A schema is a version and a sequence of statements: tables, each with an integer key `id` and
/// its columns and indexes, foreign keys between them, and virtual tables. A term of this algebra
/// is a schema stated once; an interpretation reads it as the database's own statements, as the
/// Ruby that defines it, or as the constraints rows must keep.
pub trait SchemaAlg {
    /// A whole schema.
    type Schema;
    /// The migration version a schema is defined at.
    type Version;
    /// One top-level statement: a table, a foreign key, or a virtual table.
    type Statement;
    /// One member of a table: a column or an index.
    type Member;
    /// A column being stated: its name, its storage type, and its constraints.
    type Column;

    /// Names the migration version a schema is defined at, by its digits: `20240101000000`.
    fn schema_version(&self, version: &str) -> Self::Version;

    /// Defines the schema at a migration version.
    fn schema_define(&self, version: Self::Version, statements: Vec<Self::Statement>) -> Self::Schema;

    /// Creates a table keyed by an integer `id`.
    fn schema_table(&self, name: &str, members: Vec<Self::Member>) -> Self::Statement;

    /// States a short text column that may hold nothing, with no default and no limit.
    fn schema_string(&self, name: &str) -> Self::Column;

    /// States a long text column.
    fn schema_text(&self, name: &str) -> Self::Column;

    /// States a 32-bit integer column where the database tells them apart.
    fn schema_integer(&self, name: &str) -> Self::Column;

    /// States a 64-bit integer column.
    fn schema_bigint(&self, name: &str) -> Self::Column;

    /// States a date and time column, to the microsecond.
    fn schema_datetime(&self, name: &str) -> Self::Column;

    /// States a JSON document column.
    fn schema_json(&self, name: &str) -> Self::Column;

    /// Requires the column to hold something.
    fn schema_not_null(&self, column: Self::Column) -> Self::Column;

    /// Gives the column an integer default.
    fn schema_default_integer(&self, column: Self::Column, value: i64) -> Self::Column;

    /// Gives the column a text default.
    fn schema_default_text(&self, column: Self::Column, value: &str) -> Self::Column;

    /// Limits the column's text.
    fn schema_limit(&self, column: Self::Column, characters: u32) -> Self::Column;

    /// Adds the column to its table.
    fn schema_column(&self, column: Self::Column) -> Self::Member;

    /// Adds an index over the columns, in order.
    fn schema_index(&self, columns: &[&str], name: &str, unique: bool) -> Self::Member;

    /// Makes a column of one table refer to the key of another; the column is the conventional one
    /// unless named.
    fn schema_foreign_key(&self, from_table: &str, to_table: &str, column: Option<&str>) -> Self::Statement;

    /// Creates a table a database module keeps, such as a full-text index.
    fn schema_virtual_table(&self, name: &str, module: &str, arguments: &[&str]) -> Self::Statement;
}

/// Derives the column and index forms a schema is written with.
#[ext(name = SchemaExt)]
pub impl<This, Member, Column> This
where
    This: SchemaAlg<Member = Member, Column = Column>,
{
    /// States a short text column.
    fn string(&self, name: &str) -> Column {
        self.schema_string(name)
    }

    /// States a long text column.
    fn text(&self, name: &str) -> Column {
        self.schema_text(name)
    }

    /// States an integer column.
    fn integer(&self, name: &str) -> Column {
        self.schema_integer(name)
    }

    /// States a 64-bit integer column.
    fn bigint(&self, name: &str) -> Column {
        self.schema_bigint(name)
    }

    /// States a date and time column.
    fn datetime(&self, name: &str) -> Column {
        self.schema_datetime(name)
    }

    /// States a JSON column.
    fn json(&self, name: &str) -> Column {
        self.schema_json(name)
    }

    /// Adds a column that may hold nothing.
    fn optional(&self, column: Column) -> Member {
        self.schema_column(column)
    }

    /// Adds a column that must hold something.
    fn required(&self, column: Column) -> Member {
        self.schema_column(self.schema_not_null(column))
    }

    /// Adds an index.
    fn index(&self, columns: &[&str], name: &str) -> Member {
        self.schema_index(columns, name, false)
    }

    /// Adds a unique index.
    fn unique_index(&self, columns: &[&str], name: &str) -> Member {
        self.schema_index(columns, name, true)
    }
}

/// Derives the naming conventions of a schema.
#[ext(name = SchemaConventionExt)]
pub impl<This> This
where
    This: SchemaAlg,
{
    /// Returns the column a foreign key to the table uses by convention: the table's name,
    /// singular, then `_id`.
    ///
    /// A table named by an English plural ending in `s` loses the `s`; any other name is kept.
    fn conventional_foreign_key(&self, to_table: &str) -> String {
        format!("{}_id", to_table.strip_suffix('s').unwrap_or(to_table))
    }
}
