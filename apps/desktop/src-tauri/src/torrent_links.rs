//! Magnet links and .torrent files handed to FDownly from outside: the OS
//! (start-up arguments, a second launch, the `magnet:` scheme), and the
//! browser extension. Each becomes an `open-torrent` event that opens the
//! Add Torrent dialog. Requests that arrive before the window has loaded
//! wait until the front end asks for them.
//!
//! Also registers FDownly as the handler for `magnet:` links and .torrent
//! files, when the user turns that on in Settings ▸ Torrents.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Runtime};

/// The largest magnet link accepted (real ones are well under 2 KB).
const MAX_MAGNET_LEN: usize = 8 * 1024;
/// The same request twice within this window is one request (a launch can
/// reach us both as arguments and as a deep link).
const DEDUPE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TorrentRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub magnet: Option<String>,
    #[serde(rename = "filePath", skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
}

static PENDING: Mutex<Vec<TorrentRequest>> = Mutex::new(Vec::new());
static READY: Mutex<bool> = Mutex::new(false);
static LAST: Mutex<Option<(TorrentRequest, Instant)>> = Mutex::new(None);

/// A `magnet:` link that names a BitTorrent info hash.
pub fn is_magnet(value: &str) -> bool {
    let v = value.trim();
    v.len() <= MAX_MAGNET_LEN
        && v.len() > 8
        && v[..8].eq_ignore_ascii_case("magnet:?")
        && (v.to_ascii_lowercase().contains("xt=urn:btih:") || v.to_ascii_lowercase().contains("xt=urn:btmh:"))
        && !v.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn is_torrent_path(arg: &str) -> bool {
    arg.len() > 8 && arg.to_ascii_lowercase().ends_with(".torrent")
}

/// Magnet links and existing .torrent files among command-line arguments
/// (the first one, the program, is skipped). Relative paths are taken
/// from `cwd`.
pub fn from_args(args: &[String], cwd: Option<&Path>) -> Vec<TorrentRequest> {
    args.iter()
        .skip(1)
        .filter_map(|arg| {
            let arg = arg.trim().trim_matches('"');
            if is_magnet(arg) {
                return Some(TorrentRequest { magnet: Some(arg.to_string()), file_path: None });
            }
            if is_torrent_path(arg) {
                let path = PathBuf::from(arg);
                let path = match (path.is_absolute(), cwd) {
                    (false, Some(dir)) => dir.join(path),
                    _ => path,
                };
                if path.is_file() {
                    return Some(TorrentRequest { magnet: None, file_path: Some(path.to_string_lossy().into_owned()) });
                }
            }
            None
        })
        .collect()
}

/// Open the Add Torrent dialog for each request (now, or once the window
/// has loaded) and bring the window forward.
pub fn deliver<R: Runtime>(app: &AppHandle<R>, requests: Vec<TorrentRequest>) {
    if requests.is_empty() {
        return;
    }
    let ready = *READY.lock().unwrap();
    for request in requests {
        {
            let mut last = LAST.lock().unwrap();
            if let Some((prev, at)) = last.as_ref() {
                if *prev == request && at.elapsed() < DEDUPE {
                    continue;
                }
            }
            *last = Some((request.clone(), Instant::now()));
        }
        if ready {
            if let Err(e) = app.emit("open-torrent", &request) {
                tracing::warn!("Could not open the torrent dialog: {}", e);
            }
        } else {
            PENDING.lock().unwrap().push(request);
        }
    }
    crate::startup::show_main_window(app);
}

/// Requests that arrived before the window loaded. Afterwards new ones
/// come as `open-torrent` events.
#[tauri::command]
pub fn take_pending_torrent_requests() -> Vec<TorrentRequest> {
    *READY.lock().unwrap() = true;
    std::mem::take(&mut *PENDING.lock().unwrap())
}

// ---------------------------------------------------------------------------
// Handler registration
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct HandlerStatus {
    /// "registry" (installed or portable Windows build), "store" (choose
    /// FDownly in Windows Settings), "linux" (magnet links only) or "none".
    pub mode: &'static str,
    /// FDownly opens `magnet:` links now.
    pub magnet: bool,
    /// FDownly opens .torrent files now.
    pub torrent_file: bool,
    /// Windows kept another app as the default, so its Default apps
    /// settings were opened for the user to pick FDownly.
    pub settings_opened: bool,
}

#[tauri::command]
pub fn torrent_handler_status<R: Runtime>(app: AppHandle<R>) -> HandlerStatus {
    platform::status(&app)
}

/// Make FDownly the handler for magnet links and .torrent files, or stop.
/// Windows does not let an app take over a default the user chose for
/// another app, so when it still names another one after registering,
/// its Default apps settings open at FDownly's page.
#[tauri::command]
pub fn set_torrent_handler<R: Runtime>(app: AppHandle<R>, enabled: bool) -> Result<HandlerStatus, String> {
    platform::set(&app, enabled)?;
    let mut status = platform::status(&app);
    if enabled && cfg!(windows) && !(status.magnet && status.torrent_file) {
        match platform::open_default_apps() {
            Ok(()) => status.settings_opened = true,
            Err(e) => tracing::warn!("Could not open Default apps settings: {e}"),
        }
    }
    Ok(status)
}

/// Open the system settings where the default torrent app is chosen.
#[tauri::command]
pub fn open_default_apps_settings() -> Result<(), String> {
    platform::open_default_apps()
}

#[cfg(windows)]
mod platform {
    use super::HandlerStatus;
    use tauri::{AppHandle, Runtime};
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const MAGNET_PROGID: &str = "FDownly.Magnet";
    const TORRENT_PROGID: &str = "FDownly.Torrent";
    const CAPABILITIES: &str = r"Software\FDownly\Capabilities";

    fn exe() -> Result<String, String> {
        std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string())
    }

    /// The program Windows starts for a scheme or extension (follows the
    /// user's choice in Default apps, not just our keys).
    fn handler(assoc: &str) -> Option<String> {
        use windows::core::{HSTRING, PWSTR};
        use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_EXECUTABLE};
        let assoc = HSTRING::from(assoc);
        let verb = HSTRING::from("open");
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let hr = unsafe {
            AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, &assoc, &verb, Some(PWSTR(buf.as_mut_ptr())), &mut len)
        };
        if hr.is_err() {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }

    fn is_us(path: Option<String>) -> bool {
        match (path, exe()) {
            (Some(p), Ok(me)) => p.eq_ignore_ascii_case(&me),
            _ => false,
        }
    }

    pub fn status<R: Runtime>(_app: &AppHandle<R>) -> HandlerStatus {
        HandlerStatus {
            mode: if crate::msix::is_packaged() { "store" } else { "registry" },
            magnet: is_us(handler("magnet")),
            torrent_file: is_us(handler(".torrent")),
            settings_opened: false,
        }
    }

    /// Settings ▸ Apps ▸ Default apps, at FDownly's own page where Windows
    /// supports that (Windows 11); older versions open the Default apps list.
    pub fn open_default_apps() -> Result<(), String> {
        let uri = if crate::msix::is_packaged() {
            match windows::ApplicationModel::Package::Current().and_then(|p| p.Id()).and_then(|id| id.FamilyName()) {
                Ok(family) => format!("ms-settings:defaultapps?registeredAUMID={family}!FDownly"),
                Err(_) => "ms-settings:defaultapps".to_string(),
            }
        } else {
            "ms-settings:defaultapps?registeredAppUser=FDownly".to_string()
        };
        opener::open(&uri).map_err(|e| e.to_string())
    }

    fn notify_shell() {
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }

    pub fn set<R: Runtime>(_app: &AppHandle<R>, enabled: bool) -> Result<(), String> {
        if crate::msix::is_packaged() {
            // A Store install declares both in its manifest; Windows lets
            // the user pick it in Settings ▸ Default apps (opened by the caller).
            return Ok(());
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let classes = hkcu.open_subkey_with_flags(r"Software\Classes", winreg::enums::KEY_ALL_ACCESS).map_err(|e| e.to_string())?;
        let exe = exe()?;
        let command = format!("\"{exe}\" \"%1\"");
        let icon = format!("\"{exe}\",0");
        if enabled {
            let progid = |name: &str, label: &str, url: bool| -> std::io::Result<()> {
                let (key, _) = classes.create_subkey(name)?;
                key.set_value("", &label)?;
                if url {
                    key.set_value("URL Protocol", &"")?;
                }
                key.create_subkey("DefaultIcon")?.0.set_value("", &icon)?;
                key.create_subkey(r"shell\open\command")?.0.set_value("", &command)?;
                Ok(())
            };
            progid(MAGNET_PROGID, "Magnet link", true).map_err(|e| e.to_string())?;
            progid(TORRENT_PROGID, "Torrent file", false).map_err(|e| e.to_string())?;
            // The scheme itself, so links open in FDownly when no app was
            // picked in Default apps.
            progid("magnet", "URL:Magnet link", true).map_err(|e| e.to_string())?;
            let (ext, _) = classes.create_subkey(".torrent").map_err(|e| e.to_string())?;
            ext.set_value("", &TORRENT_PROGID).map_err(|e| e.to_string())?;
            ext.set_value("Content Type", &"application/x-bittorrent").map_err(|e| e.to_string())?;
            ext.create_subkey("OpenWithProgids").and_then(|(k, _)| k.set_value(TORRENT_PROGID, &"")).map_err(|e| e.to_string())?;
            // Listed in Settings ▸ Default apps.
            let (caps, _) = hkcu.create_subkey(CAPABILITIES).map_err(|e| e.to_string())?;
            caps.set_value("ApplicationName", &"FDownly").map_err(|e| e.to_string())?;
            caps.set_value("ApplicationDescription", &"Download manager").map_err(|e| e.to_string())?;
            caps.create_subkey("URLAssociations").and_then(|(k, _)| k.set_value("magnet", &MAGNET_PROGID)).map_err(|e| e.to_string())?;
            caps.create_subkey("FileAssociations").and_then(|(k, _)| k.set_value(".torrent", &TORRENT_PROGID)).map_err(|e| e.to_string())?;
            hkcu.create_subkey(r"Software\RegisteredApplications")
                .and_then(|(k, _)| k.set_value("FDownly", &CAPABILITIES))
                .map_err(|e| e.to_string())?;
        } else {
            let _ = classes.delete_subkey_all(MAGNET_PROGID);
            let _ = classes.delete_subkey_all(TORRENT_PROGID);
            // Leave another app's magnet: key alone.
            if let Ok(cmd) = classes.open_subkey(r"magnet\shell\open\command").and_then(|k| k.get_value::<String, _>("")) {
                if cmd.contains(&exe) {
                    let _ = classes.delete_subkey_all("magnet");
                }
            }
            if let Ok(ext) = classes.open_subkey_with_flags(".torrent", winreg::enums::KEY_ALL_ACCESS) {
                if ext.get_value::<String, _>("").map(|v| v == TORRENT_PROGID).unwrap_or(false) {
                    let _ = ext.delete_value("");
                }
                if let Ok(ow) = ext.open_subkey_with_flags("OpenWithProgids", winreg::enums::KEY_ALL_ACCESS) {
                    let _ = ow.delete_value(TORRENT_PROGID);
                }
            }
            let _ = hkcu.delete_subkey_all(r"Software\FDownly");
            if let Ok(reg) = hkcu.open_subkey_with_flags(r"Software\RegisteredApplications", winreg::enums::KEY_ALL_ACCESS) {
                let _ = reg.delete_value("FDownly");
            }
        }
        notify_shell();
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::HandlerStatus;
    use tauri::{AppHandle, Runtime};
    use tauri_plugin_deep_link::DeepLinkExt;

    pub fn status<R: Runtime>(app: &AppHandle<R>) -> HandlerStatus {
        HandlerStatus {
            mode: "linux",
            magnet: app.deep_link().is_registered("magnet").unwrap_or(false),
            torrent_file: false,
            settings_opened: false,
        }
    }

    pub fn open_default_apps() -> Result<(), String> {
        Err("Not available on this system.".into())
    }

    pub fn set<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> Result<(), String> {
        if enabled {
            app.deep_link().register("magnet").map_err(|e| e.to_string())
        } else {
            app.deep_link().unregister("magnet").map_err(|e| e.to_string())
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use super::HandlerStatus;
    use tauri::{AppHandle, Runtime};

    pub fn status<R: Runtime>(_app: &AppHandle<R>) -> HandlerStatus {
        HandlerStatus { mode: "none", magnet: false, torrent_file: false, settings_opened: false }
    }

    pub fn open_default_apps() -> Result<(), String> {
        Err("Not available on this system.".into())
    }

    pub fn set<R: Runtime>(_app: &AppHandle<R>, _enabled: bool) -> Result<(), String> {
        Err("Not available on this system yet.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINK: &str = "magnet:?xt=urn:btih:e75a1a6b922815d64cfa9b8904208d3a85143495&dn=x";

    #[test]
    fn recognizes_magnet_links() {
        assert!(is_magnet(LINK));
        assert!(is_magnet("MAGNET:?XT=URN:BTIH:abc"));
        assert!(!is_magnet("magnet:?dn=no-hash"));
        assert!(!is_magnet("https://example.com/a.torrent"));
        assert!(!is_magnet(&format!("{LINK}\njavascript:alert(1)")));
        assert!(!is_magnet(&format!("magnet:?xt=urn:btih:{}", "a".repeat(MAX_MAGNET_LEN))));
    }

    #[test]
    fn finds_requests_in_arguments() {
        let dir = std::env::temp_dir().join(format!("fdownly-args-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.torrent"), b"d4:infod4:name1:aee").unwrap();
        let args = vec![
            "fdownly.exe".to_string(),
            "--minimized".to_string(),
            LINK.to_string(),
            "a.torrent".to_string(),
            "missing.torrent".to_string(),
        ];
        let found = from_args(&args, Some(&dir));
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].magnet.as_deref(), Some(LINK));
        assert!(found[1].file_path.as_deref().unwrap().ends_with("a.torrent"));
        // The program itself is never a request, even if it looks like one.
        assert!(from_args(&[LINK.to_string()], None).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
