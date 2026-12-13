//! Power off, sleep or hibernate the computer when all downloads have
//! finished (Settings ▸ General ▸ Sleep ▸ When all downloads finish). The app shows
//! a countdown the user can cancel before it calls [`run_power_action`].

use serde::Deserialize;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PowerAction {
    Shutdown,
    Sleep,
    Hibernate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Os {
    Windows,
    MacOs,
    Linux,
}

const CURRENT_OS: Os = if cfg!(target_os = "windows") {
    Os::Windows
} else if cfg!(target_os = "macos") {
    Os::MacOs
} else {
    Os::Linux
};

/// The program and arguments that carry out `action`, or `None` when the
/// system has no such command. Windows sleep is a system call instead.
fn power_command(action: PowerAction, os: Os) -> Option<(&'static str, &'static [&'static str])> {
    match (os, action) {
        // Without /f, Windows still lets apps with unsaved work stop it.
        (Os::Windows, PowerAction::Shutdown) => Some(("shutdown", &["/s", "/t", "0"])),
        (Os::Windows, PowerAction::Hibernate) => Some(("shutdown", &["/h"])),
        (Os::Windows, PowerAction::Sleep) => None,
        (Os::MacOs, PowerAction::Shutdown) => Some(("osascript", &["-e", "tell application \"System Events\" to shut down"])),
        (Os::MacOs, PowerAction::Sleep) => Some(("pmset", &["sleepnow"])),
        // macOS hibernates on its own from sleep; there is no command for it.
        (Os::MacOs, PowerAction::Hibernate) => None,
        (Os::Linux, PowerAction::Shutdown) => Some(("systemctl", &["poweroff"])),
        (Os::Linux, PowerAction::Sleep) => Some(("systemctl", &["suspend"])),
        (Os::Linux, PowerAction::Hibernate) => Some(("systemctl", &["hibernate"])),
    }
}

/// Whether this system can carry out `action` (Settings hides the others).
pub fn is_supported(action: PowerAction) -> bool {
    CURRENT_OS == Os::Windows && action == PowerAction::Sleep || power_command(action, CURRENT_OS).is_some()
}

#[cfg(target_os = "windows")]
fn windows_sleep() -> Result<(), String> {
    #[link(name = "powrprof")]
    extern "system" {
        fn SetSuspendState(hibernate: u8, force: u8, wakeup_events_disabled: u8) -> u8;
    }
    // SAFETY: plain Win32 call with by-value arguments.
    let ok = unsafe { SetSuspendState(0, 0, 0) } != 0;
    if ok {
        Ok(())
    } else {
        Err(format!("Windows did not go to sleep: {}", std::io::Error::last_os_error()))
    }
}

#[cfg(not(target_os = "windows"))]
fn windows_sleep() -> Result<(), String> {
    Err("Not available on this system.".into())
}

pub fn run(action: PowerAction) -> Result<(), String> {
    if CURRENT_OS == Os::Windows && action == PowerAction::Sleep {
        return windows_sleep();
    }
    let (program, args) = power_command(action, CURRENT_OS).ok_or("Not available on this system.")?;
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().map_err(|e| format!("Could not run {program}: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if message.is_empty() { format!("{program} failed ({})", output.status) } else { message })
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn run_power_action(action: PowerAction) -> Result<(), String> {
    tracing::info!("All downloads finished: running power action {action:?}");
    tokio::task::spawn_blocking(move || run(action)).await.map_err(|e| e.to_string())?
}

/// The actions this system supports, for the Settings list.
#[tauri::command]
pub fn supported_power_actions() -> Vec<&'static str> {
    [(PowerAction::Shutdown, "shutdown"), (PowerAction::Sleep, "sleep"), (PowerAction::Hibernate, "hibernate")]
        .into_iter()
        .filter(|(a, _)| is_supported(*a))
        .map(|(_, name)| name)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_shuts_down_without_forcing_apps_closed() {
        let (program, args) = power_command(PowerAction::Shutdown, Os::Windows).unwrap();
        assert_eq!(program, "shutdown");
        assert_eq!(args, &["/s", "/t", "0"]);
        assert!(!args.contains(&"/f"));
        assert_eq!(power_command(PowerAction::Hibernate, Os::Windows), Some(("shutdown", &["/h"][..])));
        // Sleep goes through SetSuspendState, not a command.
        assert_eq!(power_command(PowerAction::Sleep, Os::Windows), None);
    }

    #[test]
    fn linux_and_macos_commands() {
        assert_eq!(power_command(PowerAction::Sleep, Os::Linux), Some(("systemctl", &["suspend"][..])));
        assert_eq!(power_command(PowerAction::Hibernate, Os::Linux), Some(("systemctl", &["hibernate"][..])));
        assert_eq!(power_command(PowerAction::Shutdown, Os::Linux), Some(("systemctl", &["poweroff"][..])));
        assert_eq!(power_command(PowerAction::Sleep, Os::MacOs), Some(("pmset", &["sleepnow"][..])));
        assert_eq!(power_command(PowerAction::Hibernate, Os::MacOs), None);
    }

    #[test]
    fn only_known_actions_deserialize() {
        assert_eq!(serde_json::from_str::<PowerAction>("\"hibernate\"").unwrap(), PowerAction::Hibernate);
        assert!(serde_json::from_str::<PowerAction>("\"none\"").is_err());
        assert!(serde_json::from_str::<PowerAction>("\"run_command\"").is_err());
    }
}
