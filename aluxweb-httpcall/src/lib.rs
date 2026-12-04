#![doc = include_str!("../README.md")]

mod call;

#[cfg(feature = "laws")]
mod laws;

pub use call::*;

#[cfg(feature = "laws")]
pub use laws::*;
