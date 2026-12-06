//! Laws every gate interpreter must satisfy, run by each interpreter's tests.

mod gate;
mod identity;
mod origins;
mod pass_through;
mod relay;

pub use gate::*;
pub use identity::*;
pub use origins::*;
pub use pass_through::*;
pub use relay::*;
