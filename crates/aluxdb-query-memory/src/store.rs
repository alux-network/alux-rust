use crate::{ColumnDefault, Constraints, TableConstraints};
use alux_shape::Words;
use aluxdb_query::{FilterAlg, Order, StoreAlg, StoreTransactionAlg, Table};
use aluxdb_query_value::{Row, Value, plain_cells};
use std::collections::{BTreeMap, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;
use std::sync::Arc;

/// Holds tables in memory: each a map from key to row, keyed in insertion order.
///
/// A store made with [`constrained`](MemoryStore::constrained) keeps a schema's constraints as a
/// database would, and panics at a change that breaks one: a table or column the schema does not
/// declare, nothing in a column that requires something, a second row with a unique index's values,
/// a foreign key to no row, or a deleted row something still refers to. Defaults fill the columns
/// an insert leaves out. Values are not checked against column types, as SQLite does not check
/// them.
#[derive(Clone, Debug, Default)]
pub struct MemoryStore {
    tables: HashMap<Words<'static>, BTreeMap<i64, Row>>,
    last_key: HashMap<Words<'static>, i64>,
    constraints: Option<Arc<Constraints>>,
    in_transaction: bool,
}

impl MemoryStore {
    /// Makes a store with no rows that keeps no constraints.
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes a store with no rows that keeps the constraints of a schema, such as one
    /// [`crate::MemoryConstraints`] reads.
    pub fn constrained(constraints: Constraints) -> Self {
        Self { constraints: Some(Arc::new(constraints)), ..Self::default() }
    }

    /// Returns the rows of a table by its spelled name.
    fn rows_of(&self, table: &str) -> impl Iterator<Item = (&i64, &Row)> {
        self.tables.iter().filter(move |(name, _)| spelled(name) == table).flat_map(|(_, rows)| rows.iter())
    }

    /// Fills the defaults an insert leaves out.
    fn fill_defaults(&self, table: Table, row: &mut Row) {
        let Some(constraints) = self.table_constraints(table) else { return };
        for (column, _, default) in &constraints.columns {
            if let Some(default) = default
                && row.columns().all(|(name, _)| name.join("_") != *column)
            {
                let value = match default {
                    ColumnDefault::Integer(value) => Value::Integer(*value),
                    ColumnDefault::Text(value) => Value::Text(value.clone()),
                };
                row.set(&words(column), value);
            }
        }
    }

    fn table_constraints(&self, table: Table) -> Option<&TableConstraints> {
        let constraints = self.constraints.as_ref()?;
        let name = spelled(table.name);
        Some(constraints.tables.get(&name).unwrap_or_else(|| panic!("memory store: no table {name}")))
    }

    /// Panics unless the row, keyed as given, keeps the table's constraints.
    fn check(&self, table: Table, key: i64, row: &Row) {
        let Some(constraints) = self.table_constraints(table) else { return };
        let name = spelled(table.name);
        for (column, _) in row.columns() {
            let column = column.join("_");
            assert!(
                column == "id" || constraints.columns.iter().any(|(declared, ..)| *declared == column),
                "memory store: no column {name}.{column}"
            );
        }
        for (column, null, _) in &constraints.columns {
            assert!(*null || row.get(&words(column)) != Value::Null, "memory store: {name}.{column} may not be null");
        }
        for columns in &constraints.unique {
            let values: Vec<Value> = columns.iter().map(|column| row.get(&words(column))).collect();
            if values.contains(&Value::Null) {
                continue;
            }
            let taken = self.rows_of(&name).any(|(other, held)| {
                *other != key && columns.iter().zip(&values).all(|(column, value)| held.get(&words(column)) == *value)
            });
            assert!(!taken, "memory store: {name} already has a row with {columns:?} = {values:?}");
        }
        for (column, to) in &constraints.foreign_keys {
            let value = row.get(&words(column));
            if value != Value::Null {
                let found = self.rows_of(to).any(|(other, _)| Value::Integer(*other) == value);
                assert!(found, "memory store: {name}.{column} = {value:?} refers to no row of {to}");
            }
        }
    }

    /// Panics if a row of another table still refers to one of the keys.
    fn check_unreferenced(&self, table: Table, keys: &[i64]) {
        let Some(constraints) = self.constraints.as_ref() else { return };
        let name = spelled(table.name);
        for (holder, held) in &constraints.tables {
            for (column, to) in &held.foreign_keys {
                if *to == name {
                    let referring =
                        self.rows_of(holder).any(|(_, row)| keys.contains(&row.get(&words(column)).integer()));
                    assert!(!referring, "memory store: a row of {holder} still refers to {name} through {column}");
                }
            }
        }
    }
}

/// Spells a name as a schema names tables and columns: its words joined by underscores.
fn spelled(words: Words<'_>) -> String {
    words.join("_")
}

/// Returns the words a spelled name is made of.
fn words(spelled: &str) -> Vec<&str> {
    spelled.split('_').collect()
}

/// Decides whether a row is selected.
#[derive(Clone)]
pub struct Predicate(Rc<dyn Fn(&Row) -> bool>);

impl Predicate {
    fn new(holds: impl Fn(&Row) -> bool + 'static) -> Self {
        Self(Rc::new(holds))
    }

    fn holds(&self, row: &Row) -> bool {
        (self.0)(row)
    }
}

impl std::fmt::Debug for Predicate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Predicate")
    }
}

plain_cells!(MemoryStore);

/// Names the column every table is keyed by.
const KEY: Words<'static> = &["id"];

impl FilterAlg for MemoryStore {
    type Filter = Predicate;
    type Cell = Value;

    fn filter_all(&self) -> Predicate {
        Predicate::new(|_| true)
    }

    fn filter_eq(&self, column: Words<'_>, value: Value) -> Predicate {
        let column = owned(column);
        Predicate::new(move |row| held(row, &column) == value)
    }

    fn filter_in(&self, column: Words<'_>, values: Vec<Value>) -> Predicate {
        let column = owned(column);
        Predicate::new(move |row| values.contains(&held(row, &column)))
    }

    fn filter_lt(&self, column: Words<'_>, value: Value) -> Predicate {
        let column = owned(column);
        Predicate::new(move |row| comparable(&held(row, &column), &value).is_some_and(|(held, given)| held < given))
    }

    fn filter_gt(&self, column: Words<'_>, value: Value) -> Predicate {
        let column = owned(column);
        Predicate::new(move |row| comparable(&held(row, &column), &value).is_some_and(|(held, given)| held > given))
    }

    fn filter_and(&self, left: Predicate, right: Predicate) -> Predicate {
        Predicate::new(move |row| left.holds(row) && right.holds(row))
    }

    fn filter_not(&self, filter: Predicate) -> Predicate {
        Predicate::new(move |row| !filter.holds(row))
    }
}

/// Keeps a column's name.
fn owned(column: Words<'_>) -> Vec<String> {
    column.iter().map(|word| (*word).to_owned()).collect()
}

/// Returns what a row holds in the named column.
fn held(row: &Row, column: &[String]) -> Value {
    let words: Vec<&str> = column.iter().map(String::as_str).collect();
    row.get(&words)
}

/// Pairs two values that compare, as SQL does: nothing compares with null.
fn comparable<'a>(held: &'a Value, given: &'a Value) -> Option<(&'a Value, &'a Value)> {
    (*held != Value::Null && *given != Value::Null).then_some((held, given))
}

impl StoreAlg for MemoryStore {
    type Filter = Predicate;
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
        filter: Predicate,
        order: &[(Words<'static>, Order)],
        limit: Option<usize>,
    ) -> Vec<Row> {
        let mut rows: Vec<Row> = self
            .tables
            .get(table.name)
            .map(|rows| rows.values().filter(|row| filter.holds(row)).cloned().collect())
            .unwrap_or_default();
        rows.sort_by(|left, right| {
            order
                .iter()
                .map(|(column, direction)| {
                    let ordering = left.get(column).cmp(&right.get(column));
                    if *direction == Order::Descending { ordering.reverse() } else { ordering }
                })
                .find(|ordering| ordering.is_ne())
                .unwrap_or_else(|| left.get(KEY).cmp(&right.get(KEY)))
        });
        rows.truncate(limit.unwrap_or(usize::MAX));
        rows
    }

    fn store_insert(&mut self, table: Table, mut row: Row) -> i64 {
        let key = self.last_key.get(table.name).copied().unwrap_or(0) + 1;
        self.fill_defaults(table, &mut row);
        let row = row.with(KEY, Value::Integer(key));
        self.check(table, key, &row);
        self.last_key.insert(table.name, key);
        self.tables.entry(table.name).or_default().insert(key, row);
        key
    }

    fn store_update(&mut self, table: Table, filter: Predicate, changes: Row) {
        let revised: Vec<(i64, Row)> = self
            .tables
            .get(table.name)
            .map(|rows| {
                rows.iter()
                    .filter(|(_, row)| filter.holds(row))
                    .map(|(key, row)| {
                        let mut row = row.clone();
                        row.merge(&changes);
                        (*key, row)
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (key, row) in &revised {
            self.check(table, *key, row);
        }
        let rows = self.tables.entry(table.name).or_default();
        for (key, row) in revised {
            rows.insert(key, row);
        }
    }

    fn store_delete(&mut self, table: Table, filter: Predicate) {
        let doomed: Vec<i64> = self
            .tables
            .get(table.name)
            .map(|rows| rows.iter().filter(|(_, row)| filter.holds(row)).map(|(key, _)| *key).collect())
            .unwrap_or_default();
        self.check_unreferenced(table, &doomed);
        if let Some(rows) = self.tables.get_mut(table.name) {
            rows.retain(|key, _| !doomed.contains(key));
        }
    }

    fn store_atomically<Answer>(&mut self, operation: impl FnOnce(&mut Self) -> Answer) -> Answer {
        operation(self)
    }
}

impl StoreTransactionAlg for MemoryStore {
    fn store_transaction<Answer, Failure>(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<Answer, Failure>,
    ) -> Result<Answer, Failure> {
        // A nested transaction joins the enclosing one, whose end decides every change.
        if self.in_transaction {
            return operation(self);
        }
        let snapshot = (self.tables.clone(), self.last_key.clone());
        self.in_transaction = true;
        let answer = catch_unwind(AssertUnwindSafe(|| operation(self)));
        self.in_transaction = false;
        if !matches!(answer, Ok(Ok(_))) {
            (self.tables, self.last_key) = snapshot;
        }
        answer.unwrap_or_else(|panic| resume_unwind(panic))
    }
}
