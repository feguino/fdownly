//! Running from an MSIX package (the Microsoft Store build).
//!
//! The Store build uses the same `.exe` as the installers; it only differs
//! in how it is packaged (see `packaging/msix`). At runtime the app checks
//! for package identity and adapts:
//!
//! - Start at sign-in goes through the manifest's `StartupTask`, because a
//!   packaged app's writes to the registry Run key are virtualized and never
//!   reach Windows.
//! - The page is told (`window.__FDOWNLY_DISTRIBUTION__ = "msix"`) so it hides
//!   the GitHub update check: the Store delivers updates.

use tauri::{
    plugin::{Builder, TauriPlugin},
    Runtime,
};

/// Must match `TaskId` of the `uap5:StartupTask` in `AppxManifest.xml`.
#[cfg_attr(not(windows), allow(dead_code))]
pub const STARTUP_TASK_ID: &str = "FDownlyStartup";

/// Does this process have package identity (installed from an MSIX)?
pub fn is_packaged() -> bool {
    static PACKAGED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *PACKAGED.get_or_init(imp::is_packaged)
}

/// Was this launch started by the package's startup task (sign-in)?
pub fn launched_by_startup_task() -> bool {
    is_packaged() && imp::launched_by_startup_task()
}

/// Is the startup task enabled? Err if it cannot be read.
pub fn startup_task_enabled() -> Result<bool, String> {
    imp::startup_task_enabled()
}

/// Enable or disable the startup task. A user who turned it off in Task
/// Manager or Settings has the last word: enabling then leaves it off, and
/// the caller reads the real state back.
pub fn set_startup_task(enable: bool) -> Result<(), String> {
    imp::set_startup_task(enable)
}

/// Tells the page how it was distributed, before any of its scripts run.
pub fn distribution_plugin<R: Runtime>() -> TauriPlugin<R> {
    let kind = if is_packaged() { "msix" } else { "direct" };
    Builder::new("distribution")
        .js_init_script(format!("window.__FDOWNLY_DISTRIBUTION__ = {kind:?};"))
        .build()
}

#[cfg(windows)]
mod imp {
    use super::STARTUP_TASK_ID;
    use windows::core::HSTRING;
    use windows::ApplicationModel::Activation::ActivationKind;
    use windows::ApplicationModel::{AppInstance, Package, StartupTask, StartupTaskState};

    pub fn is_packaged() -> bool {
        // Throws (APPMODEL_ERROR_NO_PACKAGE) when the process has no identity.
        Package::Current().is_ok()
    }

    pub fn launched_by_startup_task() -> bool {
        AppInstance::GetActivatedEventArgs()
            .and_then(|args| args.Kind())
            .map(|kind| kind == ActivationKind::StartupTask)
            .unwrap_or(false)
    }

    fn task() -> Result<StartupTask, String> {
        StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK_ID))
            .and_then(|op| op.get())
            .map_err(|e| format!("startup task {STARTUP_TASK_ID}: {e}"))
    }

    fn is_on(state: StartupTaskState) -> bool {
        state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy
    }

    pub fn startup_task_enabled() -> Result<bool, String> {
        let state = task()?.State().map_err(|e| e.to_string())?;
        Ok(is_on(state))
    }

    pub fn set_startup_task(enable: bool) -> Result<(), String> {
        let task = task()?;
        if enable {
            task.RequestEnableAsync()
                .and_then(|op| op.get())
                .map(|_| ())
                .map_err(|e| e.to_string())
        } else {
            task.Disable().map_err(|e| e.to_string())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_packaged() -> bool {
        false
    }
    pub fn launched_by_startup_task() -> bool {
        false
    }
    pub fn startup_task_enabled() -> Result<bool, String> {
        Err("MSIX startup tasks exist only on Windows".into())
    }
    pub fn set_startup_task(_enable: bool) -> Result<(), String> {
        Err("MSIX startup tasks exist only on Windows".into())
    }
}
