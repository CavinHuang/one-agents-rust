//! Desktop runtime bridge connecting the GPUI main thread to the background
//! Tokio runtime and `one_core::coordinator::SessionCoordinator`.

pub mod bridge;
pub mod paths;
pub mod prefs;
pub mod view_model;

pub use bridge::RuntimeBridge;
pub use paths::AppPaths;
pub use prefs::LivePrefs;
pub use view_model::{ChatTimelineItem, LiveSessionSummary, LiveSnapshot};
