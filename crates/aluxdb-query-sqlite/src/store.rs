use crate::{ColumnDefinition, SqlShape, spell};
use alux_shape::Words;
use aluxdb_query::{FilterAlg, HasStoreAlg, Order, StoreAlg, StoreTransactionAlg, Table};
use aluxdb_query_value::{Row, Value, plain_cells};
use rusqlite::types::{ToSqlOutput, ValueRef};
use rusqlite::{Connection, ToSql};
use std::cell::Cell;
use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

/// Keeps tables in a SQLite database.
///
/// A failing database panics: the store's operations cannot fail in the specification.
pub struct SqliteStore {
    connection: Connection,
    depth: Cell<u32>,
}

impl std::fmt::Debug for SqliteStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SqliteStore")
    }
}

/// Holds a condition as SQL, with the values it binds in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlFilter {
    sql: String,
    values: Vec<Value>,
}

impl SqlFilter {
    /// Makes a condition from SQL and the values it binds in order.
    pub fn new(sql: impl Into<String>, values: Vec<Value>) -> Self {
        Self { sql: sql.into(), values }
    }
}

struct Bound<'a>(&'a Value);

impl ToSql for Bound<'_> {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(match self.0 {
            Value::Null => ToSqlOutput::Borrowed(ValueRef::Null),
            Value::Integer(integer) => ToSqlOutput::Borrowed(ValueRef::Integer(*integer)),
            Value::Text(text) => ToSqlOutput::Borrowed(ValueRef::Text(text.as_bytes())),
        })
    }
}

fn read(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(integer) => Value::Integer(integer),
        #[allow(clippy::cast_possible_truncation)]
        ValueRef::Real(real) => Value::Integer(real as i64),
        ValueRef::Text(text) | ValueRef::Blob(text) => Value::Text(String::from_utf8_lossy(text).into_owned()),
    }
}

fn quoted(words: Words<'_>) -> String {
    format!(r#""{}""#, spell(words))
}

/// Unwraps a database result; a store whose database fails is a broken interpreter.
fn db<T>(result: rusqlite::Result<T>) -> T {
    result.unwrap_or_else(|error| panic!("sqlite store: {error}"))
}

impl SqliteStore {
    /// Keeps tables in the database the connection opens.
    pub fn new(connection: Connection) -> Self {
        Self { connection, depth: Cell::new(0) }
    }

    /// Returns the connection, for what an interpreter does beyond the store's operations.
    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    /// Makes the named table hold every column its shape describes.
    ///
    /// Adds a column missing from an older table as nullable, because its rows have no value for
    /// it yet. A later update gives those rows the value the interpreter needs.
    ///
    /// # Panics
    ///
    /// Panics when the shape does not describe a named table, or SQLite refuses it.
    pub fn create_table(&self, shape: &SqlShape) {
        let (table, columns) = shape.table().expect("the shape describes a named table");
        let existing = self.table_columns(table);
        if existing.is_empty() {
            let statement = shape.create_table().expect("the shape describes a named table");
            db(self.connection.execute_batch(&statement));
            return;
        }
        for column in columns.iter().filter(|column| existing.iter().all(|known| known.name != column.name)) {
            let statement = format!(r#"ALTER TABLE "{table}" ADD COLUMN "{}" {}"#, column.name, column.sql_type);
            db(self.connection.execute_batch(&statement));
        }
    }

    /// Returns the columns the database's table has, as SQLite reports them.
    pub fn table_columns(&self, table: &str) -> Vec<ColumnDefinition> {
        let sql = format!(r#"SELECT "name", "type", "notnull" FROM pragma_table_info('{table}')"#);
        db(self.connection.prepare(&sql).and_then(|mut statement| {
            statement
                .query_map([], |row| {
                    let sql_type: String = row.get(1)?;
                    Ok(ColumnDefinition {
                        name: row.get(0)?,
                        sql_type: if sql_type.to_lowercase().contains("int") { "integer" } else { "varchar" },
                        nullable: row.get::<_, i64>(2)? == 0,
                    })
                })?
                .collect()
        }))
    }

    /// Begins an immediate transaction unless one is open, returning whether this call opened it.
    ///
    /// An interpreter that keeps the store inside itself runs its own operations atomically with
    /// this and [`transaction_end`](SqliteStore::transaction_end).
    pub fn transaction_begin(&self) -> bool {
        if self.depth.get() > 0 {
            return false;
        }
        db(self.connection.execute_batch("BEGIN IMMEDIATE"));
        self.depth.set(1);
        true
    }

    /// Ends the transaction a [`transaction_begin`](SqliteStore::transaction_begin) that opened it
    /// began: committing it when the operation finished, rolling it back when it did not.
    pub fn transaction_end(&self, opened: bool, finished: bool) {
        if !opened {
            return;
        }
        self.depth.set(0);
        if finished {
            db(self.connection.execute_batch("COMMIT"));
        } else {
            let _ = self.connection.execute_batch("ROLLBACK");
        }
    }

    /// Runs SQL that changes rows, binding the values in order.
    fn run(&self, sql: &str, values: &[Value]) -> usize {
        let bound: Vec<Bound<'_>> = values.iter().map(Bound).collect();
        let params: Vec<&dyn ToSql> = bound.iter().map(|value| value as &dyn ToSql).collect();
        db(self.connection.prepare_cached(sql).and_then(|mut statement| statement.execute(params.as_slice())))
    }
}

plain_cells!(SqliteStore);

/// Names the column every table is keyed by.
const KEY: Words<'static> = &["id"];

impl FilterAlg for SqliteStore {
    type Filter = SqlFilter;
    type Cell = Value;

    fn filter_all(&self) -> SqlFilter {
        SqlFilter::new("1", Vec::new())
    }

    fn filter_eq(&self, column: Words<'_>, value: Value) -> SqlFilter {
        if value == Value::Null {
            SqlFilter::new(format!("{} IS NULL", quoted(column)), Vec::new())
        } else {
            SqlFilter::new(format!("{} = ?", quoted(column)), vec![value])
        }
    }

    fn filter_in(&self, column: Words<'_>, values: Vec<Value>) -> SqlFilter {
        if values.is_empty() {
            return SqlFilter::new("0", Vec::new());
        }
        let marks = vec!["?"; values.len()].join(", ");
        SqlFilter::new(format!("{} IN ({marks})", quoted(column)), values)
    }

    fn filter_lt(&self, column: Words<'_>, value: Value) -> SqlFilter {
        SqlFilter::new(format!("{} < ?", quoted(column)), vec![value])
    }

    fn filter_gt(&self, column: Words<'_>, value: Value) -> SqlFilter {
        SqlFilter::new(format!("{} > ?", quoted(column)), vec![value])
    }

    fn filter_and(&self, left: SqlFilter, right: SqlFilter) -> SqlFilter {
        let mut values = left.values;
        values.extend(right.values);
        SqlFilter::new(format!("({}) AND ({})", left.sql, right.sql), values)
    }

    fn filter_not(&self, filter: SqlFilter) -> SqlFilter {
        SqlFilter::new(format!("COALESCE(({}), 0) = 0", filter.sql), filter.values)
    }
}

impl StoreAlg for SqliteStore {
    type Filter = SqlFilter;
    type Row = Row;
    type Cell = Value;
    type Key = i64;

    fn store_key_column(&self) -> Words<'static> {
        KEY
    }

    fn store_key_cell(&self, key: i64) -> Value {
        Value::Integer(key)
    }

    fn store_select(
        &self,
        table: Table,
        filter: SqlFilter,
        order: &[(Words<'static>, Order)],
        limit: Option<usize>,
    ) -> Vec<Row> {
        let mut sql = format!("SELECT * FROM {} WHERE {}", quoted(table.name), filter.sql);
        let mut terms: Vec<String> = order
            .iter()
            .map(|(column, direction)| {
                format!("{} {}", quoted(column), if *direction == Order::Descending { "DESC" } else { "ASC" })
            })
            .collect();
        terms.push(format!("{} ASC", quoted(KEY)));
        let _ = write!(sql, " ORDER BY {}", terms.join(", "));
        if let Some(limit) = limit.and_then(|limit| i64::try_from(limit).ok()) {
            let _ = write!(sql, " LIMIT {limit}");
        }
        let bound: Vec<Bound<'_>> = filter.values.iter().map(Bound).collect();
        let params: Vec<&dyn ToSql> = bound.iter().map(|value| value as &dyn ToSql).collect();
        db(self.connection.prepare_cached(&sql).and_then(|mut statement| {
            let names: Vec<Vec<String>> =
                statement.column_names().map(|name| name.split('_').map(str::to_owned).collect()).collect();
            statement
                .query_map(params.as_slice(), |sql_row| {
                    let mut row = Row::new();
                    for (index, name) in names.iter().enumerate() {
                        let words: Vec<&str> = name.iter().map(String::as_str).collect();
                        row.set(&words, read(sql_row.get_ref(index)?));
                    }
                    Ok(row)
                })?
                .collect()
        }))
    }

    fn store_insert(&mut self, table: Table, row: Row) -> i64 {
        let (names, values): (Vec<String>, Vec<Value>) = row
            .columns()
            .map(|(words, value)| {
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                (quoted(&words), value.clone())
            })
            .unzip();
        let marks = vec!["?"; values.len()].join(", ");
        let sql = format!("INSERT INTO {} ({}) VALUES ({marks})", quoted(table.name), names.join(", "));
        self.run(&sql, &values);
        self.connection.last_insert_rowid()
    }

    fn store_update(&mut self, table: Table, filter: SqlFilter, changes: Row) {
        let (sets, mut values): (Vec<String>, Vec<Value>) = changes
            .columns()
            .map(|(words, value)| {
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                (format!("{} = ?", quoted(&words)), value.clone())
            })
            .unzip();
        if sets.is_empty() {
            return;
        }
        values.extend(filter.values);
        let sql = format!("UPDATE {} SET {} WHERE {}", quoted(table.name), sets.join(", "), filter.sql);
        self.run(&sql, &values);
    }

    fn store_delete(&mut self, table: Table, filter: SqlFilter) {
        let sql = format!("DELETE FROM {} WHERE {}", quoted(table.name), filter.sql);
        self.run(&sql, &filter.values);
    }

    fn store_atomically<Answer>(&mut self, operation: impl FnOnce(&mut Self) -> Answer) -> Answer {
        let opened = self.transaction_begin();
        let answer = catch_unwind(AssertUnwindSafe(|| operation(self)));
        self.transaction_end(opened, answer.is_ok());
        answer.unwrap_or_else(|panic| resume_unwind(panic))
    }
}

impl StoreTransactionAlg for SqliteStore {
    fn store_transaction<Answer, Failure>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<Answer, Failure>,
    ) -> Result<Answer, Failure> {
        let opened = self.transaction_begin();
        let answer = catch_unwind(AssertUnwindSafe(|| operation(self)));
        self.transaction_end(opened, matches!(answer, Ok(Ok(_))));
        answer.unwrap_or_else(|panic| resume_unwind(panic))
    }
}

/// Runs the operation as one transaction of the SQLite store the context carries: committing its
/// changes when it returns `Ok`, rolling them back when it returns `Err` or unwinds, and joining a
/// transaction already open.
///
/// # Errors
///
/// Returns the failure the operation returns.
pub fn sqlite_transaction<Context, Answer, Failure>(
    context: &mut Context,
    operation: impl FnOnce(&mut Context) -> Result<Answer, Failure>,
) -> Result<Answer, Failure>
where
    Context: HasStoreAlg<Store = SqliteStore>,
{
    let opened = context.store().transaction_begin();
    let answer = catch_unwind(AssertUnwindSafe(|| operation(context)));
    context.store().transaction_end(opened, matches!(answer, Ok(Ok(_))));
    answer.unwrap_or_else(|panic| resume_unwind(panic))
}
