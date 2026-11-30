//! Opt-in timing from `main` to the first frame callback.

use std::{cell::Cell, ffi::OsStr, io::Write as _, time::Instant};

// The native event loop calls `App::ui` on the thread that starts it.
thread_local! {
    static START: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub(crate) fn begin() {
    let start = Instant::now();
    if std::env::var_os("OXIUML_TRACE_STARTUP").as_deref() == Some(OsStr::new("1")) {
        START.set(Some(start));
    }
}

pub(crate) fn first_frame() {
    if let Some(start) = START.take() {
        let millis = start.elapsed().as_millis();
        let _ = writeln!(
            std::io::stderr().lock(),
            "startup: first frame after {millis} ms"
        );
    }
}
