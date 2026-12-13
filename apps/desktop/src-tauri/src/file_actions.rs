//! Open files and folders without a shell.
//!
//! The old commands ran `cmd /C start "" <path>` on Windows, which re-parses
//! the path: names with `&`, `^` or `%` failed or ran extra commands. The
//! `opener` crate calls ShellExecuteW / `open` / xdg-open with the path as one
//! argument, and `reveal` selects the file in Explorer, Finder or the
//! freedesktop file manager.
//!
//! Errors are short codes the UI maps to messages: `not_found`, `not_a_file`,
//! `executable` (needs the user's confirmation), or `open_failed: <detail>`.

use std::path::{Path, PathBuf};

/// Extensions that run code when opened. Opening one needs confirmation.
const EXECUTABLE_EXTENSIONS: &[&str] = &[
    // Windows
    "exe", "msi", "msix", "appx", "bat", "cmd", "com", "scr", "pif", "cpl", "msc", "ps1", "psm1", "vbs", "vbe",
    "js", "jse", "wsf", "wsh", "hta", "lnk", "reg", "jar", "appref-ms",
    // macOS
    "app", "command", "pkg", "dmg", "workflow",
    // Linux / Unix
    "sh", "bash", "run", "bin", "appimage", "desktop", "deb", "rpm",
];

pub fn is_executable(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| EXECUTABLE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Normalize separators the UI joined with `/` so Explorer accepts the path.
pub fn native_path(path: &str) -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(path.replace('/', "\\"))
    }
    #[cfg(not(windows))]
    {
        PathBuf::from(path)
    }
}

/// Which check failed before anything is launched.
pub fn check_openable_file(path: &Path, allow_executable: bool) -> Result<(), String> {
    if !path.exists() {
        return Err("not_found".into());
    }
    if !path.is_file() {
        return Err("not_a_file".into());
    }
    if is_executable(path) && !allow_executable {
        return Err("executable".into());
    }
    Ok(())
}

pub fn open_file(path: &Path, allow_executable: bool) -> Result<(), String> {
    check_openable_file(path, allow_executable)?;
    opener::open(path).map_err(|e| format!("open_failed: {e}"))
}

pub fn reveal(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("not_found".into());
    }
    opener::reveal(path).map_err(|e| format!("open_failed: {e}"))
}

/// Open a folder, creating it first (download folders may not exist yet).
pub fn open_folder(path: &Path) -> Result<(), String> {
    let folder = if path.is_file() { path.parent().unwrap_or(path).to_path_buf() } else { path.to_path_buf() };
    if !folder.exists() {
        std::fs::create_dir_all(&folder).map_err(|e| format!("open_failed: {e}"))?;
    }
    opener::open(&folder).map_err(|e| format!("open_failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executables_are_recognized_case_insensitively() {
        for name in ["setup.EXE", "run.bat", "x.ps1", "a.AppImage", "b.sh", "c.lnk", "d.msi"] {
            assert!(is_executable(Path::new(name)), "{name}");
        }
        for name in ["movie.mkv", "doc.pdf", "archive.zip", "noext", "exe"] {
            assert!(!is_executable(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn checks_before_launching() {
        let dir = std::env::temp_dir().join(format!("fdownly-open-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        // Names that broke `cmd /C start`.
        let odd = dir.join("R&D 100% ^final (1) é.txt");
        std::fs::write(&odd, b"x").unwrap();
        assert_eq!(check_openable_file(&odd, false), Ok(()));

        let exe = dir.join("tool.exe");
        std::fs::write(&exe, b"x").unwrap();
        assert_eq!(check_openable_file(&exe, false), Err("executable".into()));
        assert_eq!(check_openable_file(&exe, true), Ok(()));

        assert_eq!(check_openable_file(&dir.join("gone.txt"), false), Err("not_found".into()));
        assert_eq!(check_openable_file(&dir, false), Err("not_a_file".into()));
        assert_eq!(reveal(&dir.join("gone.txt")), Err("not_found".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn forward_slashes_become_backslashes() {
        assert_eq!(native_path("C:/Users/me/Downloads/a b.zip"), PathBuf::from(r"C:\Users\me\Downloads\a b.zip"));
    }
}
