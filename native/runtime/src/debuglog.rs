//! Optional breadcrumb logging for death-path debugging.
//!
//! The JS host discards our stderr (`runtime.js` "do not expose model output or
//! accidental secrets"), so panic messages and fatal-error context vanish. This
//! module appends timestamped breadcrumbs to a file. Strictly opt-in: a file is
//! only opened when `CONVERSE_DEBUG_LOG` is set; when unset, no file is created
//! and `log` is a no-op.

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

static LOG: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new();

pub fn init() {
    let Some(path) = std::env::var_os("CONVERSE_DEBUG_LOG").map(PathBuf::from) else {
        // Strictly opt-in: without the env var no file is ever created.
        let _ = LOG.set(None);
        return;
    };
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok();
    if file.is_none() {
        eprintln!("converse debuglog: cannot open {path:?}");
    }
    let _ = LOG.set(file.map(Mutex::new));
    log(&format!(
        "=== debuglog initialized (pid {}) ===",
        std::process::id()
    ));
}

pub fn log(line: &str) {
    let Some(file) = LOG.get().and_then(|slot| slot.as_ref()) else {
        return;
    };
    let Ok(mut handle) = file.lock() else {
        return;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let _ = writeln!(
        handle,
        "{}.{:0>3} {}",
        now.as_secs(),
        now.subsec_millis(),
        line
    );
    let _ = handle.flush();
}

/// Log with the current thread's name, trimmed to nothing when unnamed.
pub fn log_thread(prefix: &str, detail: &str) {
    let thread = std::thread::current();
    log(&format!(
        "{prefix} thread={:?} {detail}",
        thread.name().unwrap_or("<unnamed>")
    ));
}

#[macro_export]
macro_rules! cdebug {
    ($($arg:tt)*) => {
        $crate::debuglog::log(&format!($($arg)*))
    };
}

/// Install a panic hook that persists the panic plus a backtrace to the debug log
/// before restoring the default stderr behavior.
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("<unnamed>");
        let location = info
            .location()
            .map(|l| l.to_string())
            .unwrap_or_else(|| "<unknown>".into());
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "<non-string panic payload>".into());
        log(&format!("PANIC thread={name:?} at {location}: {payload}"));
        log(&format!(
            "PANIC-BACKTRACE\n{}",
            std::backtrace::Backtrace::force_capture()
        ));
        default_hook(info);
    }));
}
