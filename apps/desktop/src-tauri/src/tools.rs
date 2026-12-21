//! Shared jobs for the settings pane and paired browser. Only managed tools are updated.
use crate::{msix, state::AppState};
use fdownly_core::{
    dependencies::{Manager, Status, Tool},
    social::{id_needs_ffmpeg, is_quality, site_of, Site},
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager as _};

const TOOLS: [Tool; 2] = [Tool::YtDlp, Tool::Ffmpeg];
#[derive(Default, Clone, Serialize)]
struct Job {
    action: Option<&'static str>,
    progress: Option<u8>,
    error: Option<String>,
}
#[derive(Default)]
pub(crate) struct Jobs([Mutex<Job>; 2]);
impl Jobs {
    pub(crate) fn attach(core: &fdownly_core::FDownlyCore) -> Arc<Self> {
        let jobs = Arc::new(Self::default());
        if supported(Tool::Ffmpeg) {
            let shared = jobs.clone();
            core.set_ffmpeg_installer(move || {
                let shared = shared.clone();
                Box::pin(async move { shared.ensure_ffmpeg().await })
            });
        }
        jobs
    }

    // A second video waits for the same installer, never a second download.
    fn begin(&self, t: Tool, action: &'static str) -> Result<bool, String> {
        let mut job = self.for_tool(t);
        if job.action == Some("install") && action == "install" {
            return Ok(false);
        }
        if job.action.is_some() {
            return Err("Tool is busy".into());
        }
        *job = Job {
            action: Some(action),
            ..Default::default()
        };
        Ok(true)
    }
    fn finish(&self, t: Tool, error: Option<String>) {
        *self.for_tool(t) = Job {
            error,
            ..Default::default()
        };
    }
    async fn ensure_ffmpeg(self: Arc<Self>) -> Result<(), String> {
        let tool = Tool::Ffmpeg;
        if self.begin(tool, "install")? {
            // Keep the installation alive even when its initiating stream is cancelled.
            let jobs = self.clone();
            tokio::spawn(async move {
                let result = jobs.install(tool, false).await;
                jobs.finish(tool, result.err());
            });
        }
        loop {
            let job = self.for_tool(tool).clone();
            if job.action.is_none() {
                return job.error.map_or(Ok(()), Err);
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }
    async fn install(&self, t: Tool, update: bool) -> Result<(), String> {
        Manager::new()
            .map_err(err)?
            .install(t, update, |received, total| {
                self.for_tool(t).progress = Some((received * 100 / total.max(1)) as u8);
            })
            .await
            .map_err(err)?;
        Ok(())
    }

    fn for_tool(&self, t: Tool) -> std::sync::MutexGuard<'_, Job> {
        self.0[usize::from(t == Tool::Ffmpeg)]
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }
}
#[derive(Serialize)]
pub struct Entry {
    #[serde(flatten)]
    status: Status,
    #[serde(flatten)]
    job: Job,
    checked: bool,
    available: Option<String>,
    rollback: bool,
    supported: bool,
}
#[derive(Serialize, Deserialize, Default)]
struct Check {
    at: u64,
    installed: String,
    available: Option<String>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn cache_path(app: &AppHandle, t: Tool) -> std::path::PathBuf {
    app.state::<AppState>()
        .data_dir
        .join(format!("{}-update.json", t.name()))
}
fn last_check(app: &AppHandle, t: Tool, status: &Status) -> Check {
    std::fs::read(cache_path(app, t))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Check>(&bytes).ok())
        .filter(|c| status.version.as_ref() == Some(&c.installed))
        .unwrap_or_default()
}
fn supported(t: Tool) -> bool {
    !msix::is_packaged()
        && cfg!(any(target_arch = "x86_64", target_arch = "aarch64"))
        && (cfg!(any(windows, target_os = "linux"))
            || (cfg!(target_os = "macos") && t == Tool::YtDlp))
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
pub async fn media_tools(app: AppHandle) -> Result<Vec<Entry>, String> {
    let manager = Manager::new().map_err(err)?;
    TOOLS
        .into_iter()
        .map(|t| {
            let status = manager.status(t).map_err(err)?;
            let check = last_check(&app, t, &status);
            Ok(Entry {
                checked: check.at > 0,
                available: check.available,
                rollback: manager.can_rollback(t).map_err(err)?,
                supported: supported(t),
                status,
                job: app.state::<AppState>().tool_jobs.for_tool(t).clone(),
            })
        })
        .collect()
}
fn action_name(action: &str) -> Result<&'static str, String> {
    match action {
        "install" => Ok("install"),
        "update" => Ok("update"),
        "check" => Ok("check"),
        "remove" => Ok("remove"),
        "rollback" => Ok("rollback"),
        _ => Err("Unknown tool action".into()),
    }
}
#[tauri::command]
pub async fn manage_media_tool(app: AppHandle, tool: String, action: String) -> Result<(), String> {
    let t = TOOLS
        .into_iter()
        .find(|t| t.name() == tool)
        .ok_or("Unknown media tool")?;
    launch(&app, t, action_name(&action)?)
}
fn launch(app: &AppHandle, t: Tool, action: &'static str) -> Result<(), String> {
    if !supported(t) {
        return Err("Managed downloads are unavailable in this build".into());
    }
    let jobs = app.state::<AppState>().tool_jobs.clone();
    if !jobs.begin(t, action)? {
        return Ok(());
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = execute(&app, t, action).await;
        jobs.finish(t, result.err());
    });
    Ok(())
}
async fn execute(app: &AppHandle, t: Tool, action: &str) -> Result<(), String> {
    let manager = Manager::new().map_err(err)?;
    let path = cache_path(app, t);
    match action {
        "check" => {
            let Some(installed) = manager.status(t).map_err(err)?.version else {
                return Ok(());
            };
            let available = manager.available_update(t).await.map_err(err)?;
            let cache = Check {
                at: now(),
                installed,
                available,
            };
            std::fs::write(path, serde_json::to_vec(&cache).map_err(err)?).map_err(err)?;
            if let Some(version) = cache.available {
                let _ = app.emit("media-tool-update", (t.name(), version));
            }
            return Ok(());
        }
        "remove" => {
            manager.remove(t).map_err(err)?;
        }
        "rollback" => {
            manager.rollback(t).map_err(err)?;
        }
        "install" | "update" => {
            let jobs = app.state::<AppState>().tool_jobs.clone();
            jobs.install(t, action == "update").await?;
        }
        _ => return Err("Unknown tool action".into()),
    }
    let _ = std::fs::remove_file(path);
    Ok(())
}

fn due(t: Tool, elapsed: u64) -> bool {
    elapsed >= 86400 * if t == Tool::YtDlp { 1 } else { 30 }
}

pub fn start(app: &AppHandle) {
    if msix::is_packaged() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut attempted = [0u64; 2];
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let core = app.state::<AppState>().core.clone();
            let Some(core) = core.read().await.clone() else {
                continue;
            };
            if !core.get_settings().await.check_tool_updates {
                continue;
            }
            let Ok(manager) = Manager::new() else {
                continue;
            };
            for (i, t) in TOOLS.into_iter().enumerate() {
                if !supported(t) || now().saturating_sub(attempted[i]) < 3600 {
                    continue;
                }
                let Ok(status) = manager.status(t) else {
                    continue;
                };
                if status.source == "managed"
                    && due(t, now().saturating_sub(last_check(&app, t, &status).at))
                {
                    if launch(&app, t, "check").is_ok() {
                        attempted[i] = now()
                    }
                }
            }
        }
    });
}

// Only a split quality, MP3 or Opus requires FFmpeg, and a wish such as "1080"
// may end in one. Public Facebook pages use the built-in resolver. Never
// install from an arbitrary URL.
fn required(page: &str, format: Option<&str>) -> Option<Tool> {
    let site = site_of(&page.parse().ok()?)?;
    match (site, format) {
        (Site::YouTube | Site::TikTok | Site::Other, None) => Some(Tool::YtDlp),
        (Site::YouTube | Site::Other, Some(id)) if id_needs_ffmpeg(id) || (is_quality(id) && id != "m4a") => {
            Some(Tool::Ffmpeg)
        }
        _ => None,
    }
}

fn missing(t: Tool) -> bool {
    fdownly_core::dependencies::find_tool(t.name()).is_none()
}

/// A tool FDownly could install here that is on this computer in no form.
pub fn any_missing() -> bool {
    TOOLS.into_iter().any(|t| supported(t) && missing(t))
}

/// Would looking this page up have to install something first?
pub fn lookup_tool_missing(page: &str) -> bool {
    required(page, None).is_some_and(missing)
}

/// The extension polls until ready so large installs outlive one HTTP request.
pub fn prepare(app: &AppHandle, page: &str, format: Option<&str>) -> Option<serde_json::Value> {
    let t = required(page, format)?;
    if !supported(t) || !missing(t) {
        return None;
    }
    let job = app.state::<AppState>().tool_jobs.for_tool(t).clone();
    if let Some(error) = job.error {
        return Some(
            serde_json::json!({"success":false,"error":format!("{}: {error}. Retry in Settings → Dependencies.",t.name())}),
        );
    }
    if job.action.is_none() {
        if let Err(e) = launch(app, t, "install") {
            return Some(serde_json::json!({"success":false,"error":e}));
        }
    }
    Some(serde_json::json!({"pending":t.name(),"progress":job.progress}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_supported_requests_trigger_installs() {
        let yt = "https://youtube.com/watch?v=abcdefghijk";
        assert_eq!(required(yt, None), Some(Tool::YtDlp));
        assert_eq!(required(yt, Some("yt-v137")), Some(Tool::Ffmpeg));
        assert_eq!(required(yt, Some("yt-mp3-320")), Some(Tool::Ffmpeg));
        assert_eq!(required(yt, Some("yt-opus251")), Some(Tool::Ffmpeg));
        assert_eq!(required(yt, Some("yt-m18")), None);
        assert_eq!(required(yt, Some("yt-a140")), None);
        assert_eq!(required("https://youtube.com.invalid/", None), None);
        assert_eq!(required("https://facebook.com/watch/", None), None);
        let vimeo = "https://vimeo.com/76979871";
        assert_eq!(required(vimeo, None), Some(Tool::YtDlp));
        assert_eq!(required(vimeo, Some("ot-j1080")), Some(Tool::Ffmpeg));
        assert_eq!(required(vimeo, Some("ot-d720")), None);
        assert_eq!(required(vimeo, Some("sub-en")), None);
        assert_eq!(required(yt, Some("1080")), Some(Tool::Ffmpeg));
        assert_eq!(required(yt, Some("m4a")), None);
        assert_eq!(
            required("https://tiktok.com/@creator/video/123", None),
            Some(Tool::YtDlp)
        );
    }
    #[test]
    fn overlapping_requests_share_an_install() {
        let jobs = Jobs::default();
        assert!(jobs.begin(Tool::Ffmpeg, "install").unwrap());
        assert!(!jobs.begin(Tool::Ffmpeg, "install").unwrap());
        assert!(jobs.begin(Tool::Ffmpeg, "remove").is_err());
        assert!(jobs.begin(Tool::YtDlp, "install").unwrap());
        jobs.finish(Tool::Ffmpeg, Some("offline".into()));
        assert_eq!(
            jobs.for_tool(Tool::Ffmpeg).error.as_deref(),
            Some("offline")
        );
        assert!(jobs.begin(Tool::Ffmpeg, "install").unwrap());
        assert!(jobs.for_tool(Tool::Ffmpeg).error.is_none());
    }
    #[test]
    fn check_intervals() {
        assert!(!due(Tool::YtDlp, 86399));
        assert!(due(Tool::YtDlp, 86400));
        assert!(!due(Tool::Ffmpeg, 29 * 86400));
        assert!(due(Tool::Ffmpeg, 30 * 86400));
    }
}
