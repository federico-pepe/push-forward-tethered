//! Runs add-ons on a Push: starts them as processes, gives them pads and buttons, shows their
//! pictures. One that crashes or hangs never stops us.
#![forbid(unsafe_code)]

pub mod child;
pub mod desk;
pub mod folder;
pub mod host;
pub mod install;
pub mod manifest;
pub mod pick;
pub mod programs;
pub mod session;
pub mod store;
pub mod wires;
