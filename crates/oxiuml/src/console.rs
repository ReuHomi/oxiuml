//! Attach command-line invocations to the parent Windows console.

use std::ffi::OsString;

const CLI_WORDS: &[&str] = &["check", "parse", "render", "layout"];

/// Attach to the calling terminal for CLI subcommands and help/version output.
pub(crate) fn attach_parent_if_cli(args: &[OsString]) {
    let needs_console = args.iter().any(|arg| {
        let arg = arg.to_string_lossy();
        matches!(arg.as_ref(), "--help" | "-h" | "--version" | "-V")
            || CLI_WORDS.contains(&arg.as_ref())
    });
    if needs_console {
        attach_parent();
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn attach_parent() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

    // The Windows GUI subsystem detaches the process from its parent console.
    // Reattach only for CLI output; failure is expected for double-click launches.
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent() {}
