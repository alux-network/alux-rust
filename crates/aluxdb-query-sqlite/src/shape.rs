use alux_shape::{FieldAlg, ShapeAlg, Sorts, Words};

/// Spells a name as SQLite's tables and columns are named: its words joined by underscores.
pub fn spell(words: Words<'_>) -> String {
    words.join("_")
}

/// Describes one column of a SQLite table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnDefinition {
    /// The column's name, spelled.
    pub name: String,
    /// The column's SQLite type.
    pub sql_type: &'static str,
    /// Whether the column may hold nothing.
    pub nullable: bool,
}

/// Holds what a shape means to SQLite: one column's type, or a whole table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SqlShape {
    /// A column's SQLite type, and whether it may hold nothing.
    Column {
        /// The SQLite type.
        sql_type: &'static str,
        /// Whether it may hold nothing.
        nullable: bool,
    },
    /// A table: its name, once named, and its columns.
    Table {
        /// The table's name, spelled.
        name: Option<String>,
        /// The table's columns, in order.
        columns: Vec<ColumnDefinition>,
    },
}

impl SqlShape {
    fn column(sql_type: &'static str) -> Self {
        SqlShape::Column { sql_type, nullable: false }
    }

    /// Returns the table this shape describes, or `None` when it describes a column.
    pub fn table(&self) -> Option<(&str, &[ColumnDefinition])> {
        match self {
            SqlShape::Table { name: Some(name), columns } => Some((name, columns)),
            SqlShape::Table { name: None, .. } | SqlShape::Column { .. } => None,
        }
    }

    /// Writes the statement that creates the table this shape describes, keyed by its first column.
    pub fn create_table(&self) -> Option<String> {
        let (name, columns) = self.table()?;
        let columns: Vec<String> = columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                if index == 0 {
                    format!(r#""{}" integer PRIMARY KEY AUTOINCREMENT NOT NULL"#, column.name)
                } else {
                    let null = if column.nullable { "" } else { " NOT NULL" };
                    format!(r#""{}" {}{null}"#, column.name, column.sql_type)
                }
            })
            .collect();
        Some(format!(r#"CREATE TABLE IF NOT EXISTS "{name}" ({})"#, columns.join(", ")))
    }
}

/// Interprets shapes as SQLite tables and column types.
#[derive(Clone, Copy, Debug, Default)]
pub struct SqlShapes;

impl Sorts for SqlShapes {
    type Ty = SqlShape;
    type Field = ColumnDefinition;
}

impl ShapeAlg for SqlShapes {
    fn truth(&self) -> SqlShape {
        SqlShape::column("boolean")
    }

    fn unit(&self) -> SqlShape {
        SqlShape::Column { sql_type: "text", nullable: true }
    }

    fn text(&self) -> SqlShape {
        SqlShape::column("varchar")
    }

    fn literal(&self, _text: &str) -> SqlShape {
        SqlShape::column("varchar")
    }

    fn name_word(&self, _words: Words<'_>) -> SqlShape {
        SqlShape::column("varchar")
    }

    fn int(&self, _signed: bool, _bits: u16) -> SqlShape {
        SqlShape::column("integer")
    }

    fn float(&self, _bits: u16) -> SqlShape {
        SqlShape::column("float")
    }

    fn bytes(&self, _len: Option<usize>) -> SqlShape {
        SqlShape::column("blob")
    }

    fn hex(&self, _item: SqlShape) -> SqlShape {
        SqlShape::column("varchar")
    }

    fn decimal(&self, _item: SqlShape) -> SqlShape {
        SqlShape::column("varchar")
    }

    fn base64(&self, _item: SqlShape) -> SqlShape {
        SqlShape::column("varchar")
    }

    fn opt(&self, item: SqlShape) -> SqlShape {
        match item {
            SqlShape::Column { sql_type, .. } => SqlShape::Column { sql_type, nullable: true },
            table @ SqlShape::Table { .. } => table,
        }
    }

    fn seq(&self, _item: SqlShape) -> SqlShape {
        SqlShape::column("json")
    }

    fn tuple(&self, _items: Vec<SqlShape>) -> SqlShape {
        SqlShape::column("json")
    }

    fn map(&self, _key: SqlShape, _value: SqlShape) -> SqlShape {
        SqlShape::column("json")
    }

    fn product(&self, fields: Vec<ColumnDefinition>) -> SqlShape {
        SqlShape::Table { name: None, columns: fields }
    }

    fn choice(&self, _alternatives: Vec<SqlShape>) -> SqlShape {
        SqlShape::column("varchar")
    }

    fn named(&self, words: Words<'_>, body: SqlShape) -> SqlShape {
        match body {
            SqlShape::Table { columns, .. } => SqlShape::Table { name: Some(spell(words)), columns },
            column @ SqlShape::Column { .. } => column,
        }
    }

    fn reference(&self, _words: Words<'_>) -> SqlShape {
        SqlShape::column("integer")
    }
}

impl FieldAlg for SqlShapes {
    fn field(&self, words: Words<'_>, shape: SqlShape) -> ColumnDefinition {
        let (sql_type, nullable) = match shape {
            SqlShape::Column { sql_type, nullable } => (sql_type, nullable),
            SqlShape::Table { .. } => ("json", true),
        };
        ColumnDefinition { name: spell(words), sql_type, nullable }
    }

    fn merge(&self, shape: SqlShape) -> ColumnDefinition {
        self.field(&["merged"], shape)
    }
}
