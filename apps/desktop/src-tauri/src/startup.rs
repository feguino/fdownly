//! Start at sign-in, single instance and background start.
//!
//! `start_on_boot` used to be stored and shown but never registered with the
//! OS. Now `tauri-plugin-autostart` writes the per-user entry (Windows Run
//! key, macOS LaunchAgent, XDG autostart; no admin rights) with
//! `--background`, which starts FDownly hidden in the tray. A second launch
//! (from the Start menu, a shortcut or a `fdownly://` link) shows the running
//! window instead of opening another copy.
//!
//! In the Microsoft Store (MSIX) build the Run key is virtualized, so the
//! package's `StartupTask` is used instead (see `msix.rs`).

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_autostart::ManagerExt;

/// Passed by the autostart entry; also usable from a shortcut.
pub const BACKGROUND_ARG: &str = "--background";

pub fn started_in_background() -> bool {
    std::env::args().any(|a| a == BACKGROUND_ARG) || crate::msix::launched_by_startup_task()
}

pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Is FDownly registered to start at sign-in right now?
pub fn is_registered<R: Runtime>(app: &AppHandle<R>) -> Option<bool> {
    let state = if crate::msix::is_packaged() {
        crate::msix::startup_task_enabled()
    } else {
        app.autolaunch().is_enabled().map_err(|e| e.to_string())
    };
    match state {
        Ok(enabled) => Some(enabled),
        Err(e) => {
            tracing::warn!("Could not read start-at-sign-in state: {}", e);
            None
        }
    }
}

/// Register or unregister, then report what the OS actually has. The caller
/// saves this value, so the setting never claims more than is true.
pub fn apply<R: Runtime>(app: &AppHandle<R>, want: bool) -> bool {
    let result = if crate::msix::is_packaged() {
        crate::msix::set_startup_task(want)
    } else {
        let launcher = app.autolaunch();
        if want { launcher.enable() } else { launcher.disable() }.map_err(|e| e.to_string())
    };
    if let Err(e) = result {
        tracing::error!("Could not {} start at sign-in: {}", if want { "enable" } else { "disable" }, e);
    }
    // Unreadable: report "off", so the switch never shows a registration we cannot confirm.
    is_registered(app).unwrap_or(false)
}

/// At launch: bring the OS entry in line with the saved setting. Re-enabling
/// also refreshes the program path after an update or a move.
pub fn reconcile<R: Runtime>(app: &AppHandle<R>, want: bool) -> bool {
    match (want, is_registered(app)) {
        (false, Some(false)) => false,
        _ => apply(app, want),
    }
}
