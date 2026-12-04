//! Holds a second plain interpretation of cells and rows to their laws: a cell as text tagged by
//! its form, a row as a list of dotted column names.

use alux_laws_check::SubjectLawsExt as _;
use alux_shape::Words;
use aluxdb_query::{CellAlg, RowAlg};
use aluxdb_query::{Made, MergedColumns, SetColumns, cell_laws};

struct Tagged;

impl CellAlg for Tagged {
    type Cell = String;

    fn cell_null(&self) -> String {
        "n".to_owned()
    }

    fn cell_integer(&self, integer: i64) -> String {
        format!("i{integer}")
    }

    fn cell_text(&self, text: String) -> String {
        format!("t{text}")
    }

    fn cell_integer_of(&self, cell: &String) -> Option<i64> {
        cell.strip_prefix('i')?.parse().ok()
    }

    fn cell_text_of(&self, cell: &String) -> Option<String> {
        cell.strip_prefix('t').map(str::to_owned)
    }
}

impl RowAlg for Tagged {
    type Row = Vec<(String, String)>;
    type Cell = String;

    fn row_empty(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    fn row_get(&self, row: &Vec<(String, String)>, column: Words<'_>) -> String {
        let name = column.join(".");
        row.iter().find(|(kept, _)| *kept == name).map_or_else(|| self.cell_null(), |(_, cell)| cell.clone())
    }

    fn row_set(&self, mut row: Vec<(String, String)>, column: Words<'_>, cell: String) -> Vec<(String, String)> {
        let name = column.join(".");
        match row.iter_mut().find(|(kept, _)| *kept == name) {
            Some(kept) => kept.1 = cell,
            None => row.push((name, cell)),
        }
        row
    }

    fn row_columns(&self, row: &Vec<(String, String)>) -> Vec<(Vec<String>, String)> {
        row.iter().map(|(name, cell)| (name.split('.').map(str::to_owned).collect(), cell.clone())).collect()
    }
}

#[test]
fn tagged_cells_obey_the_cell_laws() {
    (|| Tagged)
        .check()
        .input(Made { integer: 42, text: "forty-two".to_owned() })
        .input(SetColumns { first: &["a", "b"], second: &["c"], unset: &["d"] })
        .input(MergedColumns { kept: &["a"], shared: &["b", "c"] })
        .obeys(cell_laws());
}
