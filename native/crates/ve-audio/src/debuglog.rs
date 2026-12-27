//! Opt-in breadcrumb logger (see the runtime crate's debuglog for rationale).
//! Enabled only by `CONVERSE_DEBUG_LOG`; when unset, no file is created and
//! `log` is a no-op.

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

static LOG: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new();

pub fn init() {
    let Some(path) = std::env::var_os("CONVERSE_DEBUG_LOG").map(PathBuf::from) else {
        let _ = LOG.set(None);
        return;
    };
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok();
    let _ = LOG.set(file.map(Mutex::new));
    log(&format!(
        "=== ve-audio debuglog initialized (pid {}) ===",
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
        "{}.{:0>3} [ve-audio] {}",
        now.as_secs(),
        now.subsec_millis(),
        line
    );
    let _ = handle.flush();
}
