use crate::{
    CellAlg, CellExt as _, Column, ColumnShapeExt, FilterAlg, Integer, Nullable, Order, QueryExt, RowAlg, RowExt as _,
    StoreAlg, StoreTransactionAlg, Table, Text,
};
use alux_ext::ext;
use alux_laws::laws;
use alux_shape::{FieldAlg, ShapeAlg, ShapeExt, Sorts, Words};
use anyhow::{Context, Result, ensure};
use std::fmt::Debug;
use std::marker::PhantomData;

/// Names the table the laws use.
pub const PEOPLE: Table = Table { name: &["people"] };
/// Keys a person.
pub const ID: Column<Integer> = Column { name: &["id"], sort: PhantomData };
/// Names a person.
pub const NAME: Column<Text> = Column { name: &["name"], sort: PhantomData };
/// Counts a person's years.
pub const AGE: Column<Integer> = Column { name: &["age"], sort: PhantomData };
/// Gives a person's nickname, when they have one.
pub const NICKNAME: Column<Nullable<Text>> = Column { name: &["nickname"], sort: PhantomData };

/// Derives the shape of the table the laws use, so a store that needs a schema can make it.
#[ext(name = PeopleShapeExt)]
pub impl<This, Ty, Field> This
where
    This: Sorts<Ty = Ty, Field = Field> + ShapeAlg + FieldAlg,
{
    /// Describes the table the laws use.
    fn people_shape(&self) -> Ty {
        self.named_product(
            PEOPLE.name,
            vec![self.key_field(ID.name), self.column_field(NAME), self.column_field(AGE), self.column_field(NICKNAME)],
        )
    }
}

/// Inserts the people the laws read, and reads their names.
#[ext(name = QueryFixturesExt)]
pub impl<This, Filter, Row, Cell> This
where
    This: FilterAlg<Filter = Filter, Cell = Cell>
        + StoreAlg<Filter = Filter, Row = Row, Cell = Cell>
        + RowAlg<Row = Row, Cell = Cell>
        + CellAlg<Cell = Cell>,
{
    /// Inserts a person.
    fn fixture_person(&mut self, name: &str, age: i64, nickname: Option<&str>) -> i64 {
        let row = self.put(self.row_empty(), NAME, &name.to_owned());
        let row = self.put(row, AGE, &age);
        let row = self.put(row, NICKNAME, &nickname.map(str::to_owned));
        self.insert(PEOPLE, row, ID)
    }

    /// Returns the names the filter selects, in key order.
    fn names(&self, filter: Filter) -> Vec<String> {
        self.column(PEOPLE, filter, NAME)
    }
}

/// States the laws every store of the query specification satisfies.
#[ext(name = QueryLaws, defunc(via = laws))]
pub impl<This, Filter, Row, Cell> This
where
    This: FilterAlg<Filter = Filter, Cell = Cell>
        + StoreAlg<Filter = Filter, Row = Row, Cell = Cell>
        + RowAlg<Row = Row, Cell = Cell>
        + CellAlg<Cell = Cell>,
    Filter: Debug,
{
    /// Every insert gets a key no row had, and the row reads back as inserted.
    fn inserting_assigns_new_keys(&mut self) -> Result<()> {
        let ada = self.fixture_person("ada", 36, None);
        let bob = self.fixture_person("bob", 41, Some("bobby"));
        ensure!(ada != bob, "two rows got one key");
        let row = self.first(PEOPLE, self.keyed(ID, &bob)).context("lost")?;
        ensure!(self.read(&row, NAME) == "bob" && self.read(&row, AGE) == 41, "a row did not read back");
        ensure!(self.read(&row, ID) == bob, "a row did not hold its key");
        ensure!(self.read(&row, NICKNAME).as_deref() == Some("bobby"), "a nullable column did not read back");
        Ok(())
    }

    /// Each filter selects exactly the rows it describes.
    fn filters_select_what_they_say(&mut self) -> Result<()> {
        self.fixture_person("ada", 36, None);
        self.fixture_person("bob", 41, Some("bobby"));
        self.fixture_person("cy", 29, None);
        ensure!(self.names(self.filter_all()) == ["ada", "bob", "cy"], "all did not select every row");
        ensure!(self.names(self.filter_eq(NAME.name, self.cell_text("bob".into()))) == ["bob"], "eq");
        let ages = vec![self.cell_integer(36), self.cell_integer(29)];
        ensure!(self.names(self.filter_in(AGE.name, ages)) == ["ada", "cy"], "in");
        ensure!(self.names(self.filter_lt(AGE.name, self.cell_integer(36))) == ["cy"], "lt");
        ensure!(self.names(self.filter_gt(AGE.name, self.cell_integer(36))) == ["bob"], "gt");
        let older = self.filter_gt(AGE.name, self.cell_integer(30));
        let not_bob = self.filter_not(self.filter_eq(NAME.name, self.cell_text("bob".into())));
        ensure!(self.names(self.filter_and(older, not_bob)) == ["ada"], "and, not");
        ensure!(self.names(self.filter_in(AGE.name, Vec::new())).is_empty(), "in nothing selected a row");
        Ok(())
    }

    /// Rows come ordered by the columns given, then by key, and a limit keeps the first ones.
    fn order_and_limit_shape_a_selection(&mut self) -> Result<()> {
        self.fixture_person("ada", 36, None);
        self.fixture_person("bob", 41, None);
        self.fixture_person("cy", 36, None);
        let by_age: Vec<String> = self
            .store_select(PEOPLE, self.filter_all(), &[(AGE.name, Order::Descending)], None)
            .iter()
            .map(|row| self.read(row, NAME))
            .collect();
        ensure!(by_age == ["bob", "ada", "cy"], "descending by age, then by key: {by_age:?}");
        let youngest = self.store_select(PEOPLE, self.filter_all(), &[(AGE.name, Order::Ascending)], Some(2));
        let youngest: Vec<String> = youngest.iter().map(|row| self.read(row, NAME)).collect();
        ensure!(youngest == ["ada", "cy"], "a limit did not keep the first rows: {youngest:?}");
        Ok(())
    }

    /// Updates and deletes change only the rows their filter selects.
    fn changes_touch_only_selected_rows(&mut self) -> Result<()> {
        self.fixture_person("ada", 36, None);
        self.fixture_person("bob", 41, None);
        let ada = self.filter_eq(NAME.name, self.cell_text("ada".into()));
        self.store_update(PEOPLE, ada, self.put(self.row_empty(), AGE, &37));
        let ages = self.column(PEOPLE, self.filter_all(), AGE);
        ensure!(ages == [37, 41], "an update changed the wrong rows: {ages:?}");
        self.store_delete(PEOPLE, self.filter_eq(NAME.name, self.cell_text("bob".into())));
        ensure!(self.names(self.filter_all()) == ["ada"], "a delete removed the wrong rows");
        let kept = self.store_atomically(|store| {
            store.fixture_person("cy", 29, None);
            store.count(PEOPLE, store.filter_all())
        });
        ensure!(kept == 2, "an atomic operation lost its change");
        Ok(())
    }

    /// A comparison never holds for a column holding nothing, and nothing equals only nothing.
    fn nothing_compares_with_null(&mut self) -> Result<()> {
        self.fixture_person("ada", 36, None);
        self.fixture_person("bob", 41, Some("bobby"));
        ensure!(self.names(self.filter_lt(NICKNAME.name, self.cell_text("zzz".into()))) == ["bob"], "null compared");
        ensure!(self.names(self.filter_eq(NICKNAME.name, self.cell_null())) == ["ada"], "null did not equal null");
        Ok(())
    }
}

/// States what a store that keeps transactions satisfies.
#[ext(name = TransactionLaws, defunc(via = laws))]
pub impl<This, Filter, Row, Cell> This
where
    This: FilterAlg<Filter = Filter, Cell = Cell>
        + StoreAlg<Filter = Filter, Row = Row, Cell = Cell>
        + StoreTransactionAlg
        + RowAlg<Row = Row, Cell = Cell>
        + CellAlg<Cell = Cell>,
{
    /// A transaction that fails leaves no rows, and one that succeeds commits them.
    fn transactions_commit_only_what_succeeds(&mut self) -> Result<()> {
        let failed: Result<(), &str> = self.store_transaction(|store| {
            store.fixture_person("ada", 36, None);
            Err("refused")
        });
        ensure!(failed == Err("refused"), "a failed transaction did not return its failure");
        ensure!(self.names(self.filter_all()).is_empty(), "a failed transaction left rows");
        let committed: Result<i64, ()> = self.store_transaction(|store| Ok(store.fixture_person("bob", 41, None)));
        ensure!(committed.is_ok(), "a transaction that succeeded failed");
        ensure!(self.names(self.filter_all()) == ["bob"], "a transaction that succeeded lost its rows");
        Ok(())
    }

    /// A transaction inside another joins it: the enclosing transaction's end decides every
    /// change, whatever the nested one returned.
    fn nested_transactions_join_the_enclosing_one(&mut self) -> Result<()> {
        let outer: Result<(), &str> = self.store_transaction(|store| {
            let inner: Result<(), &str> = store.store_transaction(|store| {
                store.fixture_person("ada", 36, None);
                Err("refused")
            });
            if inner.is_ok() {
                return Err("a nested failure succeeded");
            }
            store.fixture_person("bob", 41, None);
            Ok(())
        });
        ensure!(outer.is_ok(), "the enclosing transaction failed");
        ensure!(self.names(self.filter_all()) == ["ada", "bob"], "a nested failure rolled back on its own");
        let failed: Result<(), &str> = self.store_transaction(|store| {
            let _: Result<i64, ()> = store.store_transaction(|store| Ok(store.fixture_person("cy", 29, None)));
            Err("refused")
        });
        ensure!(failed.is_err(), "a failed transaction did not return its failure");
        ensure!(self.names(self.filter_all()) == ["ada", "bob"], "an enclosing failure kept nested rows");
        Ok(())
    }
}

/// The integer and text a cell is made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// The integer an integer cell is made of.
    pub integer: i64,
    /// The text a text cell is made of.
    pub text: String,
}

/// Three distinct columns: two set in a row, the first of them twice, and one never set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetColumns {
    /// The column set first, and set again last.
    pub first: Words<'static>,
    /// The column set second.
    pub second: Words<'static>,
    /// The column never set.
    pub unset: Words<'static>,
}

/// Two distinct columns: one only a row holds, and one both rows merged hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MergedColumns {
    /// The column only the row holds.
    pub kept: Words<'static>,
    /// The column both rows hold.
    pub shared: Words<'static>,
}

/// States the laws of cells and rows over any interpreter of both, each over values whoever runs
/// it chooses.
#[ext(name = CellLaws, defunc(via = laws))]
pub impl<This, Row, Cell> This
where
    This: RowAlg<Row = Row, Cell = Cell> + CellAlg<Cell = Cell>,
{
    /// A cell reads back as the integer or text it was made of and as nothing else, and the
    /// null cell reads as neither and alone holds nothing.
    fn cells_read_back_as_made(&mut self, Made { integer, text }: &Made) -> Result<()> {
        let integer = *integer;
        let (number, words, null) = (self.cell_integer(integer), self.cell_text(text.to_owned()), self.cell_null());
        ensure!(self.cell_integer_of(&number) == Some(integer), "an integer cell did not read back");
        ensure!(self.cell_text_of(&number).is_none(), "an integer cell read as text");
        ensure!(self.cell_text_of(&words).as_deref() == Some(text), "a text cell did not read back");
        ensure!(self.cell_integer_of(&words).is_none(), "a text cell read as an integer");
        ensure!(self.cell_integer_of(&null).is_none() && self.cell_text_of(&null).is_none(), "null held a value");
        ensure!(self.cell_holds_nothing(&null), "null held something");
        ensure!(!self.cell_holds_nothing(&number) && !self.cell_holds_nothing(&words), "a value held nothing");
        Ok(())
    }

    /// A row holds the last cell set in each column, nothing in a column never set, and
    /// lists its columns in the order they were first set.
    fn rows_hold_the_last_cell_set(&mut self, &SetColumns { first, second, unset }: &SetColumns) -> Result<()> {
        let row = self.row_set(self.row_empty(), first, self.cell_integer(1));
        let row = self.row_set(row, second, self.cell_text("two".to_owned()));
        let row = self.row_set(row, first, self.cell_integer(3));
        ensure!(self.cell_integer_of(&self.row_get(&row, first)) == Some(3), "a row did not hold the last cell set");
        ensure!(self.cell_text_of(&self.row_get(&row, second)).as_deref() == Some("two"), "a row lost a column");
        ensure!(self.cell_holds_nothing(&self.row_get(&row, unset)), "a column never set held something");
        let columns: Vec<Vec<String>> = self.row_columns(&row).into_iter().map(|(name, _)| name).collect();
        let named = |words: Words<'_>| words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
        ensure!(columns == [named(first), named(second)], "a row listed {columns:?}");
        ensure!(self.row_columns(&self.row_empty()).is_empty(), "the empty row has columns");
        Ok(())
    }

    /// Merging copies every column of the other row over the row, keeping the rest.
    fn merging_copies_the_other_rows_columns(&mut self, &MergedColumns { kept, shared }: &MergedColumns) -> Result<()> {
        let row = self.row_set(self.row_empty(), kept, self.cell_integer(1));
        let row = self.row_set(row, shared, self.cell_integer(2));
        let other = self.row_set(self.row_empty(), shared, self.cell_integer(3));
        let merged = self.row_merge(row, &other);
        ensure!(self.cell_integer_of(&self.row_get(&merged, kept)) == Some(1), "merging lost a column");
        ensure!(self.cell_integer_of(&self.row_get(&merged, shared)) == Some(3), "merging kept the row's cell");
        Ok(())
    }
}
