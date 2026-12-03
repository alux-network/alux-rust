use aluxdb_schema::{SchemaAlg, SchemaConventionExt};
use std::collections::HashMap;

/// Holds what a schema requires of the rows of each table, as a store that keeps them checks it.
#[derive(Clone, Debug, Default)]
pub struct Constraints {
    pub(crate) tables: HashMap<String, TableConstraints>,
}

/// Holds what a schema requires of one table's rows.
#[derive(Clone, Debug, Default)]
pub struct TableConstraints {
    /// Each column, with whether it may hold nothing and what it holds when left out.
    pub(crate) columns: Vec<(String, bool, Option<ColumnDefault>)>,
    /// The columns of each unique index.
    pub(crate) unique: Vec<Vec<String>>,
    /// Each foreign key: its column, and the table whose key it holds.
    pub(crate) foreign_keys: Vec<(String, String)>,
}

/// Interprets a schema as the constraints its rows keep.
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryConstraints;

/// Holds one statement of a schema, before tables gather their foreign keys.
#[derive(Clone, Debug)]
pub enum ConstraintStatement {
    /// A table and what it requires.
    Table(String, TableConstraints),
    /// A foreign key: the table holding it, its column, and the table it refers to.
    ForeignKey(String, String, String),
    /// A virtual table, which keeps its own rows.
    Virtual(String),
}

/// Holds one member of a table: a column, or the columns of an index.
#[derive(Clone, Debug)]
pub enum ConstraintMember {
    /// A column, whether it may hold nothing, and what it holds when left out.
    Column(String, bool, Option<ColumnDefault>),
    /// The columns of an index, and whether it is unique.
    Index(Vec<String>, bool),
}

impl SchemaAlg for MemoryConstraints {
    type Schema = Constraints;
    type Statement = ConstraintStatement;
    type Member = ConstraintMember;
    type Version = String;
    type Column = ColumnOptions;

    fn schema_version(&self, version: &str) -> String {
        version.to_owned()
    }

    fn schema_string(&self, name: &str) -> ColumnOptions {
        ColumnOptions::new(name, ColumnType::String)
    }

    fn schema_text(&self, name: &str) -> ColumnOptions {
        ColumnOptions::new(name, ColumnType::Text)
    }

    fn schema_integer(&self, name: &str) -> ColumnOptions {
        ColumnOptions::new(name, ColumnType::Integer)
    }

    fn schema_bigint(&self, name: &str) -> ColumnOptions {
        ColumnOptions::new(name, ColumnType::Bigint)
    }

    fn schema_datetime(&self, name: &str) -> ColumnOptions {
        ColumnOptions::new(name, ColumnType::Datetime)
    }

    fn schema_json(&self, name: &str) -> ColumnOptions {
        ColumnOptions::new(name, ColumnType::Json)
    }

    fn schema_not_null(&self, column: ColumnOptions) -> ColumnOptions {
        ColumnOptions { null: false, ..column }
    }

    fn schema_default_integer(&self, column: ColumnOptions, value: i64) -> ColumnOptions {
        ColumnOptions { default: Some(ColumnDefault::Integer(value)), ..column }
    }

    fn schema_default_text(&self, column: ColumnOptions, value: &str) -> ColumnOptions {
        ColumnOptions { default: Some(ColumnDefault::Text(value.to_owned())), ..column }
    }

    fn schema_limit(&self, column: ColumnOptions, characters: u32) -> ColumnOptions {
        ColumnOptions { limit: Some(characters), ..column }
    }

    fn schema_define(&self, _version: String, statements: Vec<ConstraintStatement>) -> Constraints {
        let mut tables = HashMap::new();
        let mut keys = Vec::new();
        for statement in statements {
            match statement {
                ConstraintStatement::Table(name, table) => {
                    tables.insert(name, table);
                }
                ConstraintStatement::ForeignKey(from, column, to) => keys.push((from, column, to)),
                ConstraintStatement::Virtual(name) => {
                    tables.insert(name, TableConstraints::default());
                }
            }
        }
        for (from, column, to) in keys {
            if let Some(table) = tables.get_mut(&from) {
                table.foreign_keys.push((column, to));
            }
        }
        Constraints { tables }
    }

    fn schema_table(&self, name: &str, members: Vec<ConstraintMember>) -> ConstraintStatement {
        let mut table = TableConstraints::default();
        for member in members {
            match member {
                ConstraintMember::Column(column, null, default) => table.columns.push((column, null, default)),
                ConstraintMember::Index(columns, true) => table.unique.push(columns),
                ConstraintMember::Index(_, false) => {}
            }
        }
        ConstraintStatement::Table(name.to_owned(), table)
    }

    fn schema_column(&self, options: ColumnOptions) -> ConstraintMember {
        ConstraintMember::Column(options.name, options.null, options.default)
    }

    fn schema_index(&self, columns: &[&str], _name: &str, unique: bool) -> ConstraintMember {
        ConstraintMember::Index(columns.iter().map(|column| (*column).to_owned()).collect(), unique)
    }

    fn schema_foreign_key(&self, from_table: &str, to_table: &str, column: Option<&str>) -> ConstraintStatement {
        let column = column.map_or_else(|| self.conventional_foreign_key(to_table), str::to_owned);
        ConstraintStatement::ForeignKey(from_table.to_owned(), column, to_table.to_owned())
    }

    fn schema_virtual_table(&self, name: &str, _module: &str, _arguments: &[&str]) -> ConstraintStatement {
        ConstraintStatement::Virtual(name.to_owned())
    }
}

/// Names the storage type of a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColumnType {
    /// Short text: `t.string`.
    String,
    /// Long text: `t.text`.
    Text,
    /// A 32-bit integer where the database tells them apart: `t.integer`.
    Integer,
    /// A 64-bit integer: `t.bigint`.
    Bigint,
    /// A date and time, to the microsecond: `t.datetime`.
    Datetime,
    /// A JSON document: `t.json`.
    Json,
}

/// Holds the value a column takes when a row leaves it out.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ColumnDefault {
    /// An integer.
    Integer(i64),
    /// Text.
    Text(String),
}

/// Holds a column being stated: its name, its type, whether it may hold nothing, what it holds
/// when left out, and how long its text may be.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ColumnOptions {
    /// The column's name.
    pub name: String,
    /// The column's storage type.
    pub column_type: ColumnType,
    /// Whether the column may hold nothing.
    pub null: bool,
    /// What the column holds when a row leaves it out.
    pub default: Option<ColumnDefault>,
    /// The most characters the column holds.
    pub limit: Option<u32>,
}

impl ColumnOptions {
    /// States a column of the type that may hold nothing, with no default and no limit.
    pub fn new(name: &str, column_type: ColumnType) -> Self {
        Self { name: name.to_owned(), column_type, null: true, default: None, limit: None }
    }
}
