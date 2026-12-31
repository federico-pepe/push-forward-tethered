//! What add-ons and the app say to each other, and the pictures made from it. No I/O to a Push here.
//! The Go app did it first: `tests/rec` holds what it did.
#![forbid(unsafe_code)]

mod event;
pub mod frame;
pub mod json;
mod render;
pub mod scenes;
pub mod wire;

pub use event::{Event, Expression};
pub use frame::{Frame, KINDS, Op};
pub use json::Bad;
pub use render::{Stats, render};
