#![doc = include_str!("../README.md")]

mod plain;

pub use plain::*;

#[doc(hidden)]
pub use aluxdb_query::{CellAlg as __CellAlg, RowAlg as __RowAlg, SortAlg as __SortAlg};
