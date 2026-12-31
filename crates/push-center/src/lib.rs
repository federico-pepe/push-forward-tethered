//! What a program around the host needs, with a window or without one: all connected Pushes, the
//! settings, the add-ons and the catalog. Nothing here knows of a window.
#![forbid(unsafe_code)]

mod addons;
mod center;
mod hardware;
mod log;
pub mod modules;
mod pairs;
mod settings;
mod views;

pub use addons::{Outcome, Shelf, ShelfAddon, Source};
pub use center::{Center, Options};
pub use hardware::{Hardware, Job, Real};
pub use log::Line;
pub use pairs::Pair;
pub use settings::Sockets;
pub use views::*;
