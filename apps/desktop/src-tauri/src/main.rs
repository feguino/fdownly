// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Started by a browser for its extension, or by the uninstaller: do that
    // and exit, with no window.
    if let Some(code) = fdownly_desktop_lib::run_without_window() {
        std::process::exit(code);
    }
    fdownly_desktop_lib::run()
}
