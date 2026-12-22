//! Pairing through native messaging: no code to type.
//!
//! FDownly registers itself with each browser as a native messaging host. A
//! browser starts it only for the extension IDs the registration allows, so the
//! extension that asks is FDownly's own. FDownly then runs in host mode instead
//! of starting its window: it answers one `{"type":"pair"}` message with the
//! port and the pairing token, and exits.
//!
//! The one-time code (`pairing.rs`) stays for browsers this does not reach, such
//! as Opera, portable copies and the Microsoft Store build.
use crate::pairing;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

/// What the app and the extension share: name, extension IDs, Chromium key.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shared {
    name: String,
    description: String,
    chromium_ids: Vec<String>,
    gecko_id: String,
}

fn shared() -> &'static Shared {
    static SHARED: std::sync::OnceLock<Shared> = std::sync::OnceLock::new();
    SHARED.get_or_init(|| {
        serde_json::from_str(include_str!("../../../extension/native-host.json")).expect("native-host.json")
    })
}

/// The app's identifier in tauri.conf.json: the name of its data folder.
const IDENTIFIER: &str = "com.feguens.fdownly";
/// Where the app notes the port of its browser integration server.
pub const PORT_FILE: &str = "browser-integration.json";
const DEFAULT_PORT: u16 = 7899;
/// Messages from the extension are tiny; refuse anything larger.
const MAX_MESSAGE: u32 = 64 * 1024;

/// Who started this process, when it was a browser.
#[derive(Debug, PartialEq)]
pub enum Caller {
    /// FDownly's extension.
    Extension,
    /// A native messaging launch for an extension that is not FDownly's.
    Other,
}

/// Chromium browsers pass the extension's origin (`chrome-extension://<id>/`),
/// Firefox the registration file and the add-on ID.
pub fn caller(args: &[String]) -> Option<Caller> {
    let s = shared();
    for arg in args.iter().skip(1) {
        if let Some(id) = arg.strip_prefix("chrome-extension://") {
            let id = id.trim_end_matches('/');
            return Some(if s.chromium_ids.iter().any(|known| known == id) { Caller::Extension } else { Caller::Other });
        }
        if *arg == s.gecko_id {
            return Some(Caller::Extension);
        }
    }
    None
}

/// The data folder of this copy of FDownly, as the app finds it.
fn data_dir() -> Option<PathBuf> {
    if let Ok(Some(dir)) = crate::storage_mode::portable_data_dir() {
        return Some(dir);
    }
    directories::BaseDirs::new().map(|dirs| dirs.data_dir().join(IDENTIFIER))
}

fn read_message(input: &mut impl Read) -> io::Result<Value> {
    let mut len = [0u8; 4];
    input.read_exact(&mut len)?;
    let len = u32::from_ne_bytes(len);
    if len > MAX_MESSAGE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "message too large"));
    }
    let mut body = vec![0u8; len as usize];
    input.read_exact(&mut body)?;
    serde_json::from_slice(&body).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

fn write_message(output: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(message)?;
    output.write_all(&(body.len() as u32).to_ne_bytes())?;
    output.write_all(&body)?;
    output.flush()
}

fn port_in(dir: &Path) -> u16 {
    fs::read(dir.join(PORT_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|v| v.get("port")?.as_u64())
        .and_then(|p| u16::try_from(p).ok())
        .filter(|p| *p != 0)
        .unwrap_or(DEFAULT_PORT)
}

fn answer(request: &Value, caller: &Caller, dir: Option<&Path>) -> Value {
    if *caller != Caller::Extension {
        return json!({ "success": false, "error": "not_allowed" });
    }
    if request.get("type").and_then(Value::as_str) != Some("pair") {
        return json!({ "success": false, "error": "unknown_request" });
    }
    // The app makes the token at its first start; this only reads it.
    match dir.and_then(|dir| pairing::read_token(dir).map(|token| (token, port_in(dir)))) {
        Some((token, port)) => json!({ "success": true, "port": port, "token": token }),
        None => json!({ "success": false, "error": "not_set_up" }),
    }
}

/// Host mode: answer one message on stdin and return the exit code.
pub fn serve(caller: Caller) -> i32 {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let reply = match read_message(&mut input) {
        Ok(request) => answer(&request, &caller, data_dir().as_deref()),
        Err(_) => json!({ "success": false, "error": "bad_request" }),
    };
    match write_message(&mut output, &reply) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

// ---------------------------------------------------------------------------
// Registration with the browsers
// ---------------------------------------------------------------------------

fn manifest(program: &Path, firefox: bool) -> Value {
    let s = shared();
    let mut m = json!({
        "name": s.name,
        "description": s.description,
        "path": program,
        "type": "stdio",
    });
    if firefox {
        m["allowed_extensions"] = json!([s.gecko_id]);
    } else {
        m["allowed_origins"] = json!(s.chromium_ids.iter().map(|id| format!("chrome-extension://{id}/")).collect::<Vec<_>>());
    }
    m
}

/// Write `value` unless the file already holds it. Returns whether it wrote.
fn write_if_changed(path: &Path, value: &Value) -> io::Result<bool> {
    let bytes = serde_json::to_vec_pretty(value)?;
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)?;
    Ok(true)
}

/// The program a browser should start. An AppImage runs from a temporary
/// mount, so it is the AppImage file itself.
fn program() -> io::Result<PathBuf> {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return Ok(PathBuf::from(appimage));
    }
    std::env::current_exe()
}

/// Per-user registry keys whose default value names the registration file.
#[cfg(windows)]
const REGISTRY: &[(&str, bool)] = &[
    (r"Software\Google\Chrome\NativeMessagingHosts", false),
    (r"Software\Microsoft\Edge\NativeMessagingHosts", false),
    (r"Software\Chromium\NativeMessagingHosts", false),
    (r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts", false),
    (r"Software\Mozilla\NativeMessagingHosts", true),
];

/// The registration files in the app data folder: Chromium, Firefox.
#[cfg(windows)]
fn registration_files(data_dir: &Path) -> (PathBuf, PathBuf) {
    let folder = data_dir.join("native-messaging");
    (folder.join("chromium.json"), folder.join("firefox.json"))
}

#[cfg(windows)]
fn register_with_browsers(data_dir: &Path, program: &Path) -> io::Result<()> {
    register_in("", data_dir, program)
}

/// `prefix` goes before each registry key; tests use their own.
#[cfg(windows)]
fn register_in(prefix: &str, data_dir: &Path, program: &Path) -> io::Result<()> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (chromium, firefox) = registration_files(data_dir);
    write_if_changed(&chromium, &manifest(program, false))?;
    write_if_changed(&firefox, &manifest(program, true))?;
    let root = RegKey::predef(HKEY_CURRENT_USER);
    for (base, is_firefox) in REGISTRY {
        let file = if *is_firefox { &firefox } else { &chromium };
        let (key, _) = root.create_subkey(format!(r"{prefix}{base}\{}", shared().name))?;
        let value = file.to_string_lossy().to_string();
        if key.get_value::<String, _>("").ok().as_deref() != Some(value.as_str()) {
            key.set_value("", &value)?;
        }
    }
    Ok(())
}

/// Remove the registry keys that name this app's registration files, and the
/// files. Keys another program changed since are left alone.
#[cfg(windows)]
fn unregister_in(prefix: &str, data_dir: &Path) -> io::Result<()> {
    use winreg::{enums::{HKEY_CURRENT_USER, KEY_ALL_ACCESS}, RegKey};
    let (chromium, firefox) = registration_files(data_dir);
    let root = RegKey::predef(HKEY_CURRENT_USER);
    for (base, is_firefox) in REGISTRY {
        let file = if *is_firefox { &firefox } else { &chromium };
        let Ok(hosts) = root.open_subkey_with_flags(format!("{prefix}{base}"), KEY_ALL_ACCESS) else { continue };
        let ours = hosts
            .open_subkey(&shared().name)
            .and_then(|key| key.get_value::<String, _>(""))
            .is_ok_and(|value| Path::new(&value) == file.as_path());
        if ours {
            hosts.delete_subkey_all(&shared().name)?;
        }
    }
    for file in [&chromium, &firefox] {
        match fs::remove_file(file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    let _ = fs::remove_dir(chromium.parent().unwrap_or(data_dir));
    Ok(())
}

#[cfg(windows)]
fn unregister_from_browsers(data_dir: &Path, _program: &Path) -> io::Result<()> {
    unregister_in("", data_dir)
}

/// Folders, relative to the user's, of each browser's own configuration; the
/// registration goes into a `NativeMessagingHosts` folder in it.
#[cfg(target_os = "macos")]
const BROWSER_DIRS: &[(&str, &str, bool)] = &[
    ("Library/Application Support/Google/Chrome", "NativeMessagingHosts", false),
    ("Library/Application Support/Microsoft Edge", "NativeMessagingHosts", false),
    ("Library/Application Support/Chromium", "NativeMessagingHosts", false),
    ("Library/Application Support/BraveSoftware/Brave-Browser", "NativeMessagingHosts", false),
    ("Library/Application Support/Vivaldi", "NativeMessagingHosts", false),
    ("Library/Application Support/Mozilla", "NativeMessagingHosts", true),
];

#[cfg(all(unix, not(target_os = "macos")))]
const BROWSER_DIRS: &[(&str, &str, bool)] = &[
    (".config/google-chrome", "NativeMessagingHosts", false),
    (".config/microsoft-edge", "NativeMessagingHosts", false),
    (".config/chromium", "NativeMessagingHosts", false),
    (".config/BraveSoftware/Brave-Browser", "NativeMessagingHosts", false),
    (".config/vivaldi", "NativeMessagingHosts", false),
    (".mozilla", "native-messaging-hosts", true),
];

#[cfg(unix)]
fn register_with_browsers(_data_dir: &Path, program: &Path) -> io::Result<()> {
    let home = directories::BaseDirs::new()
        .map(|dirs| dirs.home_dir().to_path_buf())
        .ok_or_else(|| io::Error::other("No home folder"))?;
    for (browser, hosts, firefox) in BROWSER_DIRS {
        let base = home.join(browser);
        // Only browsers that are there; others would find a stray folder.
        if !base.is_dir() {
            continue;
        }
        let file = base.join(hosts).join(format!("{}.json", shared().name));
        write_if_changed(&file, &manifest(program, *firefox))?;
    }
    Ok(())
}

/// Remove the registration files that start this program.
#[cfg(unix)]
fn unregister_from_browsers(_data_dir: &Path, program: &Path) -> io::Result<()> {
    let home = directories::BaseDirs::new()
        .map(|dirs| dirs.home_dir().to_path_buf())
        .ok_or_else(|| io::Error::other("No home folder"))?;
    for (browser, hosts, _) in BROWSER_DIRS {
        let file = home.join(browser).join(hosts).join(format!("{}.json", shared().name));
        let ours = fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|m| m["path"].as_str().map(Path::new) == Some(program));
        if ours {
            fs::remove_file(&file)?;
        }
    }
    Ok(())
}

/// The uninstaller asks the app to undo its registration
/// (`--unregister-browsers`). Returns the exit code.
pub fn unregister() -> i32 {
    let result = match (data_dir(), program()) {
        (Some(dir), Ok(program)) => unregister_from_browsers(&dir, &program),
        _ => Err(io::Error::other("No data folder")),
    };
    i32::from(result.is_err())
}

/// Register this copy with the browsers, renewing what an update or a move
/// changed. Portable copies and the Microsoft Store build keep to the code:
/// a portable copy must not take over the installed app's registration, and
/// the Store package cannot write where browsers look.
pub fn register(data_dir: PathBuf, portable: bool) {
    if portable || crate::msix::is_packaged() {
        return;
    }
    std::thread::spawn(move || {
        let result = program().and_then(|program| register_with_browsers(&data_dir, &program));
        if let Err(e) = result {
            tracing::warn!("Could not register automatic browser pairing: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn args(list: &[&str]) -> Vec<String> {
        std::iter::once("fdownly").chain(list.iter().copied()).map(String::from).collect()
    }

    #[test]
    fn knows_who_started_it() {
        let id = &shared().chromium_ids[0];
        assert_eq!(caller(&args(&[&format!("chrome-extension://{id}/"), "--parent-window=0"])), Some(Caller::Extension));
        assert_eq!(caller(&args(&["chrome-extension://abcdefghijklmnopabcdefghijklmnop/"])), Some(Caller::Other));
        assert_eq!(caller(&args(&[r"C:\x\firefox.json", "fdownly@feguens.com"])), Some(Caller::Extension));
        // A normal start, or one with a magnet link.
        assert_eq!(caller(&args(&[])), None);
        assert_eq!(caller(&args(&["magnet:?xt=urn:btih:abc"])), None);
    }

    #[test]
    fn messages_are_length_prefixed_json() {
        let mut buffer = Vec::new();
        write_message(&mut buffer, &json!({ "type": "pair" })).unwrap();
        assert_eq!(u32::from_ne_bytes(buffer[..4].try_into().unwrap()) as usize, buffer.len() - 4);
        assert_eq!(read_message(&mut Cursor::new(buffer)).unwrap(), json!({ "type": "pair" }));
        let huge = (MAX_MESSAGE + 1).to_ne_bytes();
        assert!(read_message(&mut Cursor::new(huge.to_vec())).is_err());
    }

    #[test]
    fn hands_the_token_only_to_fdownly() {
        let dir = std::env::temp_dir().join(format!("fdownly-native-{}", uuid::Uuid::new_v4()));
        let pair = json!({ "type": "pair" });
        assert_eq!(answer(&pair, &Caller::Extension, Some(&dir))["error"], "not_set_up");

        let token = pairing::Pairing::load(&dir).token_for_tests();
        let reply = answer(&pair, &Caller::Extension, Some(&dir));
        assert_eq!(reply["token"], token.as_str());
        assert_eq!(reply["port"], DEFAULT_PORT);

        fs::write(dir.join(PORT_FILE), br#"{"port":7900}"#).unwrap();
        assert_eq!(answer(&pair, &Caller::Extension, Some(&dir))["port"], 7900);
        assert_eq!(answer(&pair, &Caller::Other, Some(&dir)), json!({ "success": false, "error": "not_allowed" }));
        assert_eq!(answer(&json!({ "type": "x" }), &Caller::Extension, Some(&dir))["error"], "unknown_request");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn registrations_allow_only_fdownly() {
        let program = Path::new("/opt/fdownly/fdownly");
        let chromium = manifest(program, false);
        assert_eq!(chromium["name"], "com.feguens.fdownly");
        assert_eq!(chromium["type"], "stdio");
        assert_eq!(chromium["allowed_origins"][0], format!("chrome-extension://{}/", shared().chromium_ids[0]));
        assert!(chromium.get("allowed_extensions").is_none());
        assert_eq!(manifest(program, true)["allowed_extensions"], json!(["fdownly@feguens.com"]));
    }

    #[cfg(windows)]
    #[test]
    fn unregistering_removes_only_this_apps_registration() {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let prefix = format!(r"Software\FDownlyTest-{}\", uuid::Uuid::new_v4());
        let dir = std::env::temp_dir().join(format!("fdownly-native-{}", uuid::Uuid::new_v4()));
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = |base: &str| format!(r"{prefix}{base}\{}", shared().name);

        register_in(&prefix, &dir, Path::new(r"C:\FDownly\fdownly.exe")).unwrap();
        let (chromium, firefox) = registration_files(&dir);
        assert!(chromium.is_file() && firefox.is_file());
        let edge: String = hkcu.open_subkey(key(REGISTRY[1].0)).unwrap().get_value("").unwrap();
        assert_eq!(Path::new(&edge), chromium);

        // Another program took over Chrome's entry since: keep it.
        hkcu.open_subkey_with_flags(key(REGISTRY[0].0), winreg::enums::KEY_SET_VALUE)
            .unwrap()
            .set_value("", &r"C:\Other\host.json")
            .unwrap();
        unregister_in(&prefix, &dir).unwrap();
        assert!(hkcu.open_subkey(key(REGISTRY[1].0)).is_err());
        assert!(hkcu.open_subkey(key(REGISTRY[4].0)).is_err());
        assert!(hkcu.open_subkey(key(REGISTRY[0].0)).is_ok());
        assert!(!chromium.exists() && !firefox.exists());
        // Nothing left to do is fine too.
        unregister_in(&prefix, &dir).unwrap();

        let _ = hkcu.delete_subkey_all(prefix.trim_end_matches('\\'));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_folder_matches_the_app() {
        let config: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], IDENTIFIER);
    }
}
