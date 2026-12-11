//! OneRust's desktop interface.
//!
//! The crate is a library so integration tests can mount the same views the
//! binary shows; `onerust` is a thin executable over it.

pub mod assets;
pub mod perf;
pub mod run;
pub mod shell;
pub mod theme;

pub use run::run;
