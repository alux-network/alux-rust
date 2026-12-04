use aluxdb_schema::{SchemaAlg, SchemaConventionExt};
use sha2::{Digest, Sha256};
use std::fmt::Write;

/// Writes a schema as the statements that create it in SQLite: each table with its foreign keys
/// inline, followed by its indexes, then the virtual tables.
#[derive(Clone, Copy, Debug, Default)]
pub struct SqliteSchema;

/// Holds one statement of the schema before the tables gather their foreign keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SqliteStatement {
    /// A table: its name, its columns, and the statements creating its indexes.
    Table {
        /// The table's name.
        name: String,
        /// Each column: its name, and its declaration.
        columns: Vec<(String, String)>,
        /// Each index: its name, and the statement creating it.
        indexes: Vec<(String, String)>,
    },
    /// A foreign key: the table holding it, the table it refers to, and its column.
    ForeignKey {
        /// The table holding the key.
        from_table: String,
        /// The table referred to.
        to_table: String,
        /// The column holding the key.
        column: String,
    },
    /// A virtual table: its name, and the statement creating it.
    VirtualTable {
        /// The table's name.
        name: String,
        /// The statement creating it.
        create: String,
    },
}

/// Holds one member of a table: a column declaration, or an index before it knows its table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SqliteMember {
    /// A column: its name, and its declaration.
    Column {
        /// The column's name.
        name: String,
        /// The column as SQLite declares it.
        declared: String,
    },
    /// An index: its columns, name, and whether it is unique.
    Index {
        /// The columns, in order.
        columns: Vec<String>,
        /// The index's name.
        name: String,
        /// Whether no two rows share its columns.
        unique: bool,
    },
}

/// Names a foreign key by the table and column it starts from: `fk_` and the first ten hexadecimal
/// digits of the SHA-256 of `{table}_{column}_fk`.
pub fn foreign_key_name(from_table: &str, column: &str) -> String {
    let digest = Sha256::digest(format!("{from_table}_{column}_fk").as_bytes());
    let hex = digest.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    format!("fk_{}", &hex[..10])
}

fn quoted(name: &str) -> String {
    format!("\"{name}\"")
}

impl SchemaAlg for SqliteSchema {
    type Schema = Vec<String>;
    type Statement = SqliteStatement;
    type Member = SqliteMember;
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

    fn schema_define(&self, _version: String, statements: Vec<SqliteStatement>) -> Vec<String> {
        let mut sql = Vec::new();
        for statement in &statements {
            match statement {
                SqliteStatement::Table { name, columns, indexes } => {
                    sql.push(create_table(name, columns, &statements));
                    sql.extend(indexes.iter().map(|(_, create)| create.clone()));
                }
                SqliteStatement::VirtualTable { create, .. } => sql.push(create.clone()),
                SqliteStatement::ForeignKey { .. } => {}
            }
        }
        sql
    }

    fn schema_table(&self, name: &str, members: Vec<SqliteMember>) -> SqliteStatement {
        let mut columns = Vec::new();
        let mut indexes = Vec::new();
        for member in members {
            match member {
                SqliteMember::Column { name, declared } => columns.push((name, declared)),
                SqliteMember::Index { columns, name: index, unique } => {
                    let unique = if unique { "UNIQUE " } else { "" };
                    let columns: Vec<String> = columns.iter().map(|column| quoted(column)).collect();
                    let create =
                        format!("CREATE {unique}INDEX {} ON {} ({})", quoted(&index), quoted(name), columns.join(", "));
                    indexes.push((index, create));
                }
            }
        }
        SqliteStatement::Table { name: name.to_owned(), columns, indexes }
    }

    fn schema_column(&self, options: ColumnOptions) -> SqliteMember {
        let sql_type = match (options.column_type, options.limit) {
            (ColumnType::String, Some(limit)) => format!("varchar({limit})"),
            (ColumnType::String, None) => "varchar".to_owned(),
            (ColumnType::Text, _) => "text".to_owned(),
            (ColumnType::Integer, _) => "integer".to_owned(),
            (ColumnType::Bigint, _) => "bigint".to_owned(),
            (ColumnType::Datetime, _) => "datetime(6)".to_owned(),
            (ColumnType::Json, _) => "json".to_owned(),
        };
        let mut column = format!("{} {sql_type}", quoted(&options.name));
        match options.default {
            Some(ColumnDefault::Integer(value)) => {
                let _ = write!(column, " DEFAULT {value}");
            }
            Some(ColumnDefault::Text(value)) => {
                let _ = write!(column, " DEFAULT '{}'", value.replace('\'', "''"));
            }
            None => {}
        }
        if !options.null {
            column.push_str(" NOT NULL");
        }
        SqliteMember::Column { name: options.name, declared: column }
    }

    fn schema_index(&self, columns: &[&str], name: &str, unique: bool) -> SqliteMember {
        SqliteMember::Index {
            columns: columns.iter().map(|column| (*column).to_owned()).collect(),
            name: name.to_owned(),
            unique,
        }
    }

    fn schema_foreign_key(&self, from_table: &str, to_table: &str, column: Option<&str>) -> SqliteStatement {
        SqliteStatement::ForeignKey {
            from_table: from_table.to_owned(),
            to_table: to_table.to_owned(),
            column: column.map_or_else(|| self.conventional_foreign_key(to_table), str::to_owned),
        }
    }

    fn schema_virtual_table(&self, name: &str, module: &str, arguments: &[&str]) -> SqliteStatement {
        let create = format!("CREATE VIRTUAL TABLE {name} USING {module} ({})", arguments.join(", "));
        SqliteStatement::VirtualTable { name: name.to_owned(), create }
    }
}

/// Writes the statement creating a table: its key, its columns, and the foreign keys the
/// schema's other statements give it.
fn create_table(name: &str, columns: &[(String, String)], statements: &[SqliteStatement]) -> String {
    let mut members = vec!["\"id\" integer PRIMARY KEY AUTOINCREMENT NOT NULL".to_owned()];
    members.extend(columns.iter().map(|(_, declared)| declared.clone()));
    members.extend(statements.iter().filter_map(|statement| match statement {
        SqliteStatement::ForeignKey { from_table, to_table, column } if from_table == name => Some(format!(
            "CONSTRAINT {}\nFOREIGN KEY ({})\n  REFERENCES {} (\"id\")\n",
            quoted(&foreign_key_name(from_table, column)),
            quoted(column),
            quoted(to_table)
        )),
        _ => None,
    }));
    format!("CREATE TABLE {} ({})", quoted(name), members.join(", "))
}

/// Reads a schema as each thing it makes in a database, by name, with the statement that makes
/// it: every table, then every column of every table, then every index. A database made before
/// some of them were added gains each it lacks by running that one's statement, so it reaches the
/// schema without any statement being read back. Only what is added is reached: a renamed,
/// removed, or changed column is not.
#[derive(Clone, Copy, Debug, Default)]
pub struct SqliteObjects;

/// Names one thing a schema makes in a database, with the statement that makes it there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SqliteObject {
    /// A table, or a virtual one, made whole.
    Table {
        /// The table's name.
        name: String,
        /// The statement creating it.
        create: String,
    },
    /// A column, added to a table made before it was declared.
    Column {
        /// The table it belongs to.
        table: String,
        /// The column's name.
        name: String,
        /// The statement adding it.
        add: String,
    },
    /// An index.
    Index {
        /// The index's name.
        name: String,
        /// The statement creating it.
        create: String,
    },
}

impl SchemaAlg for SqliteObjects {
    type Schema = Vec<SqliteObject>;
    type Statement = SqliteStatement;
    type Member = SqliteMember;
    type Version = String;
    type Column = ColumnOptions;

    fn schema_version(&self, version: &str) -> String {
        version.to_owned()
    }

    fn schema_string(&self, name: &str) -> ColumnOptions {
        SqliteSchema.schema_string(name)
    }

    fn schema_text(&self, name: &str) -> ColumnOptions {
        SqliteSchema.schema_text(name)
    }

    fn schema_integer(&self, name: &str) -> ColumnOptions {
        SqliteSchema.schema_integer(name)
    }

    fn schema_bigint(&self, name: &str) -> ColumnOptions {
        SqliteSchema.schema_bigint(name)
    }

    fn schema_datetime(&self, name: &str) -> ColumnOptions {
        SqliteSchema.schema_datetime(name)
    }

    fn schema_json(&self, name: &str) -> ColumnOptions {
        SqliteSchema.schema_json(name)
    }

    fn schema_not_null(&self, column: ColumnOptions) -> ColumnOptions {
        SqliteSchema.schema_not_null(column)
    }

    fn schema_default_integer(&self, column: ColumnOptions, value: i64) -> ColumnOptions {
        SqliteSchema.schema_default_integer(column, value)
    }

    fn schema_default_text(&self, column: ColumnOptions, value: &str) -> ColumnOptions {
        SqliteSchema.schema_default_text(column, value)
    }

    fn schema_limit(&self, column: ColumnOptions, characters: u32) -> ColumnOptions {
        SqliteSchema.schema_limit(column, characters)
    }

    fn schema_define(&self, _version: String, statements: Vec<SqliteStatement>) -> Vec<SqliteObject> {
        let mut tables = Vec::new();
        let mut columns = Vec::new();
        let mut indexes = Vec::new();
        for statement in &statements {
            match statement {
                SqliteStatement::Table { name, columns: declared, indexes: created } => {
                    tables.push(SqliteObject::Table {
                        name: name.clone(),
                        create: create_table(name, declared, &statements),
                    });
                    columns.extend(declared.iter().map(|(column, declaration)| SqliteObject::Column {
                        table: name.clone(),
                        name: column.clone(),
                        add: format!("ALTER TABLE {} ADD COLUMN {declaration}", quoted(name)),
                    }));
                    indexes.extend(
                        created
                            .iter()
                            .map(|(index, create)| SqliteObject::Index { name: index.clone(), create: create.clone() }),
                    );
                }
                SqliteStatement::VirtualTable { name, create } => {
                    tables.push(SqliteObject::Table { name: name.clone(), create: create.clone() });
                }
                SqliteStatement::ForeignKey { .. } => {}
            }
        }
        tables.into_iter().chain(columns).chain(indexes).collect()
    }

    fn schema_table(&self, name: &str, members: Vec<SqliteMember>) -> SqliteStatement {
        SqliteSchema.schema_table(name, members)
    }

    fn schema_column(&self, options: ColumnOptions) -> SqliteMember {
        SqliteSchema.schema_column(options)
    }

    fn schema_index(&self, columns: &[&str], name: &str, unique: bool) -> SqliteMember {
        SqliteSchema.schema_index(columns, name, unique)
    }

    fn schema_foreign_key(&self, from_table: &str, to_table: &str, column: Option<&str>) -> SqliteStatement {
        SqliteSchema.schema_foreign_key(from_table, to_table, column)
    }

    fn schema_virtual_table(&self, name: &str, module: &str, arguments: &[&str]) -> SqliteStatement {
        SqliteSchema.schema_virtual_table(name, module, arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_foreign_key_by_its_table_and_column() {
        assert_eq!(foreign_key_name("bans", "user_id"), "fk_070022cd76");
    }

    #[test]
    fn lists_tables_then_columns_then_indexes_each_with_what_makes_it() {
        let objects = SqliteObjects.schema_define(
            SqliteObjects.schema_version("1"),
            vec![
                SqliteObjects.schema_table(
                    "notes",
                    vec![
                        SqliteObjects.schema_column(SqliteObjects.schema_text("body")),
                        SqliteObjects.schema_index(&["body"], "index_notes_on_body", false),
                    ],
                ),
                SqliteObjects.schema_virtual_table("notes_search", "fts5", &["body"]),
            ],
        );
        assert_eq!(
            objects,
            [
                SqliteObject::Table {
                    name: "notes".to_owned(),
                    create: r#"CREATE TABLE "notes" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL, "body" text)"#
                        .to_owned(),
                },
                SqliteObject::Table {
                    name: "notes_search".to_owned(),
                    create: "CREATE VIRTUAL TABLE notes_search USING fts5 (body)".to_owned(),
                },
                SqliteObject::Column {
                    table: "notes".to_owned(),
                    name: "body".to_owned(),
                    add: r#"ALTER TABLE "notes" ADD COLUMN "body" text"#.to_owned(),
                },
                SqliteObject::Index {
                    name: "index_notes_on_body".to_owned(),
                    create: r#"CREATE INDEX "index_notes_on_body" ON "notes" ("body")"#.to_owned(),
                },
            ]
        );
    }

    #[test]
    fn creates_a_table_with_only_its_key() {
        let sql = SqliteSchema
            .schema_define(SqliteSchema.schema_version("1"), vec![SqliteSchema.schema_table("marks", vec![])]);
        assert_eq!(sql, [r#"CREATE TABLE "marks" ("id" integer PRIMARY KEY AUTOINCREMENT NOT NULL)"#]);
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
