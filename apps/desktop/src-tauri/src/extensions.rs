//! The bundled browser extension, and what is left to set up after installing.
//!
//! No installer can add the extension by itself: Chrome and Edge only take
//! extensions from their stores, Firefox only signed ones, and each asks the
//! user first. So the app does the rest: it finds the browsers, writes the files,
//! starts the browser and pairs the extension once it is loaded.
use crate::{pairing::write_private, state::AppState};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager, State};

const FILES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/extensions.rs"));
const FOLDER: &str = "browser-extensions";
/// Written once the user finished or skipped the first-run setup.
const SETUP_DONE: &str = "setup-done";

struct Known {
    id: &'static str,
    name: &'static str,
    /// The page that loads extensions.
    address: &'static str,
    /// Program names: Windows first, then Linux.
    programs: &'static [&'static str],
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    mac_app: &'static str,
}

const BROWSERS: &[Known] = &[
    Known {
        id: "chrome",
        name: "Google Chrome",
        address: "chrome://extensions",
        programs: &["chrome.exe", "google-chrome", "google-chrome-stable"],
        mac_app: "Google Chrome",
    },
    Known {
        id: "edge",
        name: "Microsoft Edge",
        address: "edge://extensions",
        programs: &["msedge.exe", "microsoft-edge", "microsoft-edge-stable"],
        mac_app: "Microsoft Edge",
    },
    Known {
        id: "brave",
        name: "Brave",
        address: "brave://extensions",
        programs: &["brave.exe", "brave-browser", "brave"],
        mac_app: "Brave Browser",
    },
    Known {
        id: "vivaldi",
        name: "Vivaldi",
        address: "vivaldi://extensions",
        programs: &["vivaldi.exe", "vivaldi", "vivaldi-stable"],
        mac_app: "Vivaldi",
    },
    Known {
        id: "opera",
        name: "Opera",
        address: "opera://extensions",
        programs: &["opera.exe", "launcher.exe", "opera"],
        mac_app: "Opera",
    },
    Known {
        id: "firefox",
        name: "Firefox",
        address: "about:debugging#/runtime/this-firefox",
        programs: &["firefox.exe", "firefox"],
        mac_app: "Firefox",
    },
];

/// The program in a registered command: `"C:\…\chrome.exe" --flag` or a bare path.
#[cfg_attr(not(windows), allow(dead_code))]
fn program_in(command: &str) -> &str {
    let command = command.trim();
    match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(rest),
        None => command,
    }
}

/// The browsers installed for this user, by the program that starts them.
#[cfg(windows)]
fn installed() -> Vec<(&'static Known, PathBuf)> {
    use winreg::{enums::*, RegKey};
    let mut commands = Vec::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Ok(list) = RegKey::predef(root).open_subkey(r"SOFTWARE\Clients\StartMenuInternet") else {
            continue;
        };
        for name in list.enum_keys().flatten() {
            if let Ok(key) = list.open_subkey(format!(r"{name}\shell\open\command")) {
                if let Ok(command) = key.get_value::<String, _>("") {
                    commands.push(PathBuf::from(program_in(&command)));
                }
            }
        }
    }
    BROWSERS
        .iter()
        .filter_map(|b| {
            let path = commands.iter().find(|p| {
                let file = p.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
                // Opera starts through launcher.exe, a name others may use too.
                let shared = file == "launcher.exe" && !p.to_string_lossy().to_ascii_lowercase().contains("opera");
                b.programs.contains(&file.as_str()) && !shared && p.is_file()
            })?;
            Some((b, path.clone()))
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn installed() -> Vec<(&'static Known, PathBuf)> {
    BROWSERS
        .iter()
        .map(|b| (b, Path::new("/Applications").join(format!("{}.app", b.mac_app))))
        .filter(|(_, path)| path.is_dir())
        .collect()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn installed() -> Vec<(&'static Known, PathBuf)> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    BROWSERS
        .iter()
        .filter_map(|b| {
            let program = b
                .programs
                .iter()
                .flat_map(|name| dirs.iter().map(move |dir| dir.join(name)))
                .find(|p| p.is_file())?;
            Some((b, program))
        })
        .collect()
}

fn start_browser(program: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    let child = std::process::Command::new("open").arg("-a").arg(program).spawn();
    #[cfg(not(target_os = "macos"))]
    let child = std::process::Command::new(program).spawn();
    child.map(|_| ())
}

fn unpack(root: &Path) -> io::Result<()> {
    for &(name, bytes) in FILES {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, bytes)?;
    }
    Ok(())
}

/// Browsers load the extension from this folder, so an app update has to renew
/// it; they pick the new files up at their next start.
pub fn refresh(state: &AppState) {
    let root = state.data_dir.join(FOLDER);
    let stale = FILES.iter().any(|(name, bytes)| {
        name.ends_with("manifest.json") && fs::read(root.join(name)).is_ok_and(|old| old != *bytes)
    });
    if stale {
        if let Err(e) = unpack(&root) {
            tracing::warn!("Could not update the browser extension files: {e}");
        }
    }
}

#[derive(Serialize)]
pub struct Browser {
    id: &'static str,
    name: &'static str,
}

/// Empty when this build has no extension to add.
#[tauri::command]
pub async fn installed_browsers() -> Vec<Browser> {
    if FILES.is_empty() {
        return Vec::new();
    }
    installed().into_iter().map(|(b, _)| Browser { id: b.id, name: b.name }).collect()
}

#[derive(Serialize)]
pub struct Steps {
    /// To open in the browser. Browsers ignore these pages when another program asks.
    address: &'static str,
    /// To choose there: a folder, or for Firefox the manifest in it.
    path: PathBuf,
}

/// Write the extension's files with a fresh pairing code and start the browser.
/// `browser` is an id from [`installed_browsers`]; any other is a Chromium
/// browser that was not found, which the user starts.
#[tauri::command]
pub async fn add_extension(state: State<'_, AppState>, browser: String) -> Result<Steps, String> {
    if FILES.is_empty() {
        return Err("This build has no bundled extensions.".into());
    }
    let port = state
        .integration
        .status(false)
        .listening_port
        .ok_or("Start the browser integration server first.")?;
    let root = state.data_dir.join(FOLDER);
    let firefox = browser == "firefox";
    let folder = root.join(if firefox { "firefox-mv2" } else { "chrome-mv3" });
    unpack(&root).map_err(|e| e.to_string())?;
    let setup = serde_json::json!({"port": port, "code": state.pairing.start_code().code});
    if let Err(e) = write_private(&folder.join("setup.json"), setup.to_string().as_bytes()) {
        state.pairing.cancel_code();
        return Err(e.to_string());
    }
    let found = installed().into_iter().find(|(b, _)| b.id == browser);
    if let Some((_, program)) = &found {
        // The steps still work with a browser the user starts.
        if let Err(e) = start_browser(program) {
            tracing::warn!("Could not start {}: {e}", program.display());
        }
    }
    Ok(Steps {
        address: found.map_or("chrome://extensions", |(b, _)| b.address),
        path: if firefox { folder.join("manifest.json") } else { folder },
    })
}

/// Is there anything left to set up, and has the user not answered yet?
#[tauri::command]
pub async fn setup_pending(state: State<'_, AppState>) -> Result<bool, String> {
    if state.data_dir.join(SETUP_DONE).exists() {
        return Ok(false);
    }
    let extension = !FILES.is_empty() && !state.pairing.status().paired;
    Ok(extension || crate::tools::any_missing())
}

#[tauri::command]
pub async fn finish_setup(app: AppHandle) -> Result<(), String> {
    fs::write(app.state::<AppState>().data_dir.join(SETUP_DONE), b"").map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_commands() {
        let path = r"C:\Program Files\Google\Chrome\Application\chrome.exe";
        assert_eq!(program_in(&format!("\"{path}\"")), path);
        assert_eq!(program_in(&format!("\"{path}\" --new-window")), path);
        assert_eq!(program_in(path), path);
        assert_eq!(program_in(""), "");
    }

    #[test]
    fn every_installed_browser_can_be_started() {
        for (browser, path) in installed() {
            assert!(path.exists(), "{}: {}", browser.id, path.display());
        }
    }
}
