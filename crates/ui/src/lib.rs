//! OneRust's desktop interface.
//!
//! The crate is a library so integration tests can mount the same views the
//! binary shows; `onerust` is a thin executable over it.

pub mod assets;
pub mod perf;
pub mod placeholder;
pub mod run;
pub mod runtime;
pub mod tray;
pub mod shell;
pub mod theme;

rust_i18n::i18n!("locales", fallback = "en");

pub use run::run;

/// Switch the interface language. rust-i18n keeps one locale for the whole
/// process, so this changes every `t!` in it.
pub fn set_locale(locale: &str) {
    rust_i18n::set_locale(locale);
}

/// The text of a translation key in the interface language right now.
pub fn text(key: &str) -> String {
    rust_i18n::t!(key).to_string()
}
