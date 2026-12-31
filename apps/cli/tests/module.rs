//! The real program, started as the app starts itself for a built-in module. Needs no Push.

const PROGRAM: &str = env!("CARGO_BIN_EXE_push-forward-tethered");
include!("shared/module.rs");
