// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Started by a browser for its extension: answer and exit, with no window.
    if let Some(code) = fdownly_desktop_lib::run_native_host() {
        std::process::exit(code);
    }
    fdownly_desktop_lib::run()
}
