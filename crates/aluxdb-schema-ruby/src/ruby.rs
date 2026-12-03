use aluxdb_schema::{SchemaAlg, SchemaConventionExt};
use std::fmt::Write;

/// Says what Rails writes above every schema it dumps.
const PREAMBLE: &str = "\
# This file is auto-generated from the current state of the database. Instead
# of editing this file, please use the migrations feature of Active Record to
# incrementally modify your database, and then regenerate this schema definition.
#
# This file is the source Rails uses to define your schema when running `bin/rails
# db:schema:load`. When creating a new database, `bin/rails db:schema:load` tends to
# be faster and is potentially less error prone than running all of your
# migrations from scratch. Old migrations may fail to apply correctly if those
# migrations use external dependencies or application code.
#
# It's strongly recommended that you check this file into your version control system.

";

/// Says what Rails writes above the virtual tables it dumps.
const VIRTUAL_TABLES: &str = "  # Virtual tables defined in this database.
  # Note that virtual tables may not work with other database engines. Be careful if changing database.
";

/// Writes a schema as the Ruby a Rails application of the given version keeps in `db/schema.rb`,
/// exactly as its schema dumper writes it.
#[derive(Clone, Copy, Debug)]
pub struct RubySchema<'a> {
    rails: &'a str,
}

impl<'a> RubySchema<'a> {
    /// Writes schemas as the Rails version given, such as `"8.2"`, dumps them.
    pub fn new(rails: &'a str) -> Self {
        Self { rails }
    }
}

/// Holds one statement of the schema, as the lines it writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RubyStatement {
    /// A `create_table` block.
    Table(String),
    /// An `add_foreign_key` line.
    ForeignKey(String),
    /// A `create_virtual_table` line.
    VirtualTable(String),
}

/// Writes text as a Ruby string literal.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Writes text items as a Ruby array literal.
fn array(items: &[&str]) -> String {
    format!("[{}]", items.iter().map(|item| quoted(item)).collect::<Vec<_>>().join(", "))
}

/// Writes a migration version as Rails writes it in the schema: `2025_12_12_154340`.
fn version(version: &str) -> String {
    if version.len() == 14 && version.chars().all(|c| c.is_ascii_digit()) {
        format!("{}_{}_{}_{}", &version[..4], &version[4..6], &version[6..8], &version[8..])
    } else {
        version.to_owned()
    }
}

impl SchemaAlg for RubySchema<'_> {
    type Schema = String;
    type Statement = RubyStatement;
    type Member = String;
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

    fn schema_define(&self, at: String, statements: Vec<RubyStatement>) -> String {
        let mut ruby = format!("{PREAMBLE}ActiveRecord::Schema[{}].define(version: {}) do\n", self.rails, version(&at));
        let (mut tables, mut foreign_keys, mut virtual_tables) = (Vec::new(), Vec::new(), Vec::new());
        for statement in statements {
            match statement {
                RubyStatement::Table(table) => tables.push(table),
                RubyStatement::ForeignKey(line) => foreign_keys.push(line),
                RubyStatement::VirtualTable(line) => virtual_tables.push(line),
            }
        }
        let mut sections = vec![tables.join("\n")];
        if !foreign_keys.is_empty() {
            sections.push(foreign_keys.concat());
        }
        if !virtual_tables.is_empty() {
            sections.push(format!("{VIRTUAL_TABLES}{}", virtual_tables.concat()));
        }
        ruby.push_str(&sections.join("\n"));
        ruby.push_str("end\n");
        ruby
    }

    fn schema_table(&self, name: &str, members: Vec<String>) -> RubyStatement {
        RubyStatement::Table(format!(
            "  create_table {}, force: :cascade do |t|\n{}  end\n",
            quoted(name),
            members.concat()
        ))
    }

    fn schema_column(&self, options: ColumnOptions) -> String {
        let kind = match options.column_type {
            ColumnType::String => "string",
            ColumnType::Text => "text",
            ColumnType::Integer => "integer",
            ColumnType::Bigint => "bigint",
            ColumnType::Datetime => "datetime",
            ColumnType::Json => "json",
        };
        let mut line = format!("    t.{kind} {}", quoted(&options.name));
        if let Some(limit) = options.limit {
            let _ = write!(line, ", limit: {limit}");
        }
        match options.default {
            Some(ColumnDefault::Integer(value)) => {
                let _ = write!(line, ", default: {value}");
            }
            Some(ColumnDefault::Text(value)) => {
                let _ = write!(line, ", default: {}", quoted(&value));
            }
            None => {}
        }
        if !options.null {
            line.push_str(", null: false");
        }
        line.push('\n');
        line
    }

    fn schema_index(&self, columns: &[&str], name: &str, unique: bool) -> String {
        let unique = if unique { ", unique: true" } else { "" };
        format!("    t.index {}, name: {}{unique}\n", array(columns), quoted(name))
    }

    fn schema_foreign_key(&self, from_table: &str, to_table: &str, column: Option<&str>) -> RubyStatement {
        let column = column
            .filter(|column| *column != self.conventional_foreign_key(to_table))
            .map(|column| format!(", column: {}", quoted(column)))
            .unwrap_or_default();
        RubyStatement::ForeignKey(format!("  add_foreign_key {}, {}{column}\n", quoted(from_table), quoted(to_table)))
    }

    fn schema_virtual_table(&self, name: &str, module: &str, arguments: &[&str]) -> RubyStatement {
        RubyStatement::VirtualTable(format!(
            "  create_virtual_table {}, {}, {}\n",
            quoted(name),
            quoted(module),
            array(arguments)
        ))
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
