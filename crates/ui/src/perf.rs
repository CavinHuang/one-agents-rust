//! Opt-in timings read by `scripts/perf-baseline.sh`.
//!
//! Set `ONERUST_PERF_LOG` to make the application print one line per measurement
//! on stderr. With the variable unset every call here is a single atomic load.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static LAUNCHED_AT: OnceLock<Instant> = OnceLock::new();
static ENABLED: OnceLock<bool> = OnceLock::new();
static FIRST_FRAME_LOGGED: AtomicBool = AtomicBool::new(false);

/// Record when the process started; called once from `run`.
pub fn mark_launch() {
    let _ = LAUNCHED_AT.set(Instant::now());
}

fn enabled() -> bool {
    *ENABLED.get_or_init(|| std::env::var_os("ONERUST_PERF_LOG").is_some())
}

/// Log the time from launch to the first rendered frame, once.
pub fn log_first_frame() {
    if FIRST_FRAME_LOGGED.load(Ordering::Relaxed) || !enabled() {
        return;
    }
    FIRST_FRAME_LOGGED.store(true, Ordering::Relaxed);
    if let Some(started) = LAUNCHED_AT.get() {
        eprintln!(
            "onerust-perf first-frame-ms={}",
            started.elapsed().as_millis()
        );
    }
}
