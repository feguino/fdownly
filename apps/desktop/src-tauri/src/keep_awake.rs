//! Keep the computer awake while downloads run (Settings ▸ General ▸ Sleep).
//!
//! A task follows the core's events to know which downloads are running, and
//! every change (and every [`RECHECK`], for the power source) works out
//! whether sleep should be held off: `keep_awake` is on, something is
//! downloading, and the computer is on mains power or `keep_awake_on_battery`
//! is on. A dedicated thread owns the Windows request, because
//! `SetThreadExecutionState` belongs to the thread that calls it.
//!
//! Only Windows is supported; elsewhere [`is_supported`] is false and the
//! settings are hidden.

use std::collections::HashSet;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use fdownly_core::FDownlyCore;
use fdownly_types::{CoreEvent, DownloadStatus};
use tokio::sync::{broadcast::error::RecvError, Notify, RwLock};
use uuid::Uuid;

/// How often the power source is checked while nothing else changes.
const RECHECK: Duration = Duration::from_secs(30);

pub fn is_supported() -> bool {
    cfg!(target_os = "windows")
}

/// Settings ▸ General hides the Sleep options where this is false.
#[tauri::command]
pub fn keep_awake_supported() -> bool {
    is_supported()
}

/// Start following downloads and holding off sleep as the settings ask.
pub fn start(core: Arc<RwLock<Option<FDownlyCore>>>) {
    if !is_supported() {
        return;
    }
    let holder = Holder::spawn();
    tauri::async_runtime::spawn(async move {
        let mut rx = {
            let guard = core.read().await;
            let Some(core) = guard.as_ref() else { return };
            core.subscribe()
        };
        let mut active = running_downloads(&core).await;
        let mut ticker = tokio::time::interval(RECHECK);
        let changed = settings_notify();
        loop {
            let wanted = {
                let guard = core.read().await;
                let Some(c) = guard.as_ref() else { return };
                let settings = c.get_settings().await;
                settings.keep_awake
                    && !active.is_empty()
                    && (settings.keep_awake_on_battery || !on_battery())
            };
            holder.set(wanted);

            // Wait for something that can change the answer; progress
            // events and the like are skipped without a re-check.
            loop {
                tokio::select! {
                    _ = ticker.tick() => break,
                    _ = changed.notified() => break,
                    event = rx.recv() => match event {
                        Ok(CoreEvent::DownloadStatusChanged { id, status, .. }) => {
                            if status == DownloadStatus::Downloading {
                                active.insert(id);
                            } else {
                                active.remove(&id);
                            }
                            break;
                        }
                        Ok(CoreEvent::DownloadRemoved { id }) => {
                            active.remove(&id);
                            break;
                        }
                        Ok(_) => {}
                        // Missed events: read the truth again.
                        Err(RecvError::Lagged(_)) => {
                            active = running_downloads(&core).await;
                            break;
                        }
                        Err(RecvError::Closed) => {
                            holder.set(false);
                            return;
                        }
                    },
                }
            }
        }
    });
}

fn settings_notify() -> &'static Notify {
    static NOTIFY: OnceLock<Notify> = OnceLock::new();
    NOTIFY.get_or_init(Notify::new)
}

/// Called after settings are saved, so a change takes effect at once.
pub fn settings_changed() {
    settings_notify().notify_one();
}

async fn running_downloads(core: &Arc<RwLock<Option<FDownlyCore>>>) -> HashSet<Uuid> {
    let guard = core.read().await;
    let Some(core) = guard.as_ref() else { return HashSet::new() };
    match core.get_all_downloads().await {
        Ok(list) => list
            .into_iter()
            .filter(|d| d.status == DownloadStatus::Downloading)
            .map(|d| d.id)
            .collect(),
        Err(e) => {
            tracing::warn!("Keep awake: could not list downloads: {}", e);
            HashSet::new()
        }
    }
}

/// Owns the sleep request on its own thread; only changes are sent to it.
struct Holder {
    tx: std::sync::mpsc::Sender<bool>,
    last: std::sync::Mutex<Option<bool>>,
}

impl Holder {
    fn spawn() -> Self {
        let (tx, rx) = std::sync::mpsc::channel::<bool>();
        let spawned = std::thread::Builder::new().name("keep-awake".into()).spawn(move || {
            for hold in rx {
                set_system_required(hold);
            }
            set_system_required(false);
        });
        if let Err(e) = spawned {
            tracing::error!("Keep awake: could not start its thread: {}", e);
        }
        Self { tx, last: std::sync::Mutex::new(None) }
    }

    fn set(&self, hold: bool) {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if *last == Some(hold) {
            return;
        }
        *last = Some(hold);
        tracing::info!("Keep awake: {}", if hold { "holding off sleep" } else { "sleep allowed" });
        let _ = self.tx.send(hold);
    }
}

#[cfg(target_os = "windows")]
mod win {
    pub const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
    pub const ES_CONTINUOUS: u32 = 0x8000_0000;

    #[repr(C)]
    #[derive(Default)]
    pub struct SystemPowerStatus {
        pub ac_line_status: u8,
        pub battery_flag: u8,
        pub battery_life_percent: u8,
        pub system_status_flag: u8,
        pub battery_life_time: u32,
        pub battery_full_life_time: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn SetThreadExecutionState(flags: u32) -> u32;
        pub fn GetSystemPowerStatus(status: *mut SystemPowerStatus) -> i32;
    }
}

#[cfg(target_os = "windows")]
fn set_system_required(hold: bool) {
    let flags = if hold { win::ES_CONTINUOUS | win::ES_SYSTEM_REQUIRED } else { win::ES_CONTINUOUS };
    // SAFETY: plain Win32 call with a by-value argument.
    if unsafe { win::SetThreadExecutionState(flags) } == 0 {
        tracing::warn!("Keep awake: Windows refused the request");
    }
}

#[cfg(not(target_os = "windows"))]
fn set_system_required(_hold: bool) {}

/// True only when Windows says the computer runs on battery; unknown counts
/// as mains power so a desktop without a battery is never treated as one.
#[cfg(target_os = "windows")]
fn on_battery() -> bool {
    let mut status = win::SystemPowerStatus::default();
    // SAFETY: `status` is a valid, writable SYSTEM_POWER_STATUS.
    let ok = unsafe { win::GetSystemPowerStatus(&mut status) } != 0;
    ok && status.ac_line_status == 0
}

#[cfg(not(target_os = "windows"))]
fn on_battery() -> bool {
    false
}
