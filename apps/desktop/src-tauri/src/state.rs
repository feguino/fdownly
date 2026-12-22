//! Application state management

use crate::browser_server::BrowserServer;
use crate::integration::IntegrationMonitor;
use crate::pairing::Pairing;
use crate::window_manager::WindowManager;
use fdownly_core::FDownlyCore;
use fdownly_types::CoreEvent;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::sync::RwLock;

/// Application state managed by Tauri
pub struct AppState {
    pub core: Arc<RwLock<Option<FDownlyCore>>>,
    pub window_manager: Arc<WindowManager>,
    /// Browser extension pairing token (see `pairing.rs`).
    pub pairing: Arc<Pairing>,
    /// Server and extension status for Settings → Browser integration.
    pub integration: Arc<IntegrationMonitor>,
    /// Opt-in clipboard watching for the Link Collector (DL-011).
    pub clipboard: Arc<crate::clipboard_watch::ClipboardWatch>,
    #[allow(dead_code)]
    pub data_dir: PathBuf,
    pub portable: bool,
    pub(crate) tool_jobs: Arc<crate::tools::Jobs>,
}

impl AppState {
    pub async fn new(data_dir: PathBuf, portable: bool) -> Result<Self, fdownly_core::FDownlyError> {
        let core = FDownlyCore::new(data_dir.clone()).await?;
        let pairing = Arc::new(Pairing::load(&data_dir));
        let tool_jobs = crate::tools::Jobs::attach(&core);

        Ok(Self {
            tool_jobs,
            core: Arc::new(RwLock::new(Some(core))),
            window_manager: Arc::new(WindowManager::new()),
            pairing,
            integration: Arc::new(IntegrationMonitor::default()),
            clipboard: Arc::new(Default::default()),
            data_dir,
            portable,
        })
    }

    /// Start the browser integration server
    pub fn start_browser_server(&self, app_handle: AppHandle) {
        let core = self.core.clone();
        let pairing = self.pairing.clone();
        let monitor = self.integration.clone();
        let data_dir = self.data_dir.clone();

        tauri::async_runtime::spawn(async move {
            let guard = core.read().await;
            if let Some(core) = guard.as_ref() {
                let settings = core.get_settings().await;
                let port = settings.browser_integration_port;
                // For the native messaging host, which pairs without a code.
                let note = serde_json::json!({ "port": port }).to_string();
                if let Err(e) = crate::pairing::write_private(&data_dir.join(crate::native_host::PORT_FILE), note.as_bytes()) {
                    tracing::warn!("Could not note the browser integration port: {e}");
                }
                let core_clone = core.clone();
                drop(guard); // Release lock before starting server
                
                let mut server = BrowserServer::new(core_clone, app_handle, pairing, monitor.clone(), port);
                if let Err(e) = server.start().await {
                    tracing::error!("Failed to start browser integration server: {}", e);
                    monitor.failed(e.to_string());
                }
            }
        });
    }

    /// Start forwarding core events to the Tauri frontend
    pub fn start_event_forwarding(&self, app_handle: AppHandle) {
        let core = self.core.clone();
        
        tauri::async_runtime::spawn(async move {
            let guard = core.read().await;
            if let Some(core) = guard.as_ref() {
                let mut rx = core.subscribe();
                drop(guard); // Release lock before loop
                
                loop {
                    match rx.recv().await {
                        Ok(event) => {
                            // Forward event to frontend based on type
                            let event_name = match &event {
                                CoreEvent::DownloadProgress { .. } => "download-progress",
                                CoreEvent::SegmentProgress { .. } => "segment-progress",
                                CoreEvent::DownloadStatusChanged { .. } => "download-status",
                                CoreEvent::DownloadAdded { .. } => "download-added",
                                CoreEvent::DownloadUpdated { .. } => "download-updated",
                                CoreEvent::DownloadRemoved { .. } => "download-removed",
                                CoreEvent::QueueStarted { .. } => "queue-started",
                                CoreEvent::QueueCompleted { .. } => "queue-completed",
                                CoreEvent::CredentialRequired { .. } => "credential-required",
                                CoreEvent::MirrorsChanged { .. } => "mirrors-changed",
                                CoreEvent::MirrorActivity { .. } => "mirror-activity",
                                CoreEvent::ExtractionUpdated { .. } => "extraction-updated",
                                CoreEvent::ExtractionRemoved { .. } => "extraction-removed",
                                CoreEvent::Error { .. } => "core-error",
                            };
                            
                            // Wrap in the expected format
                            let payload = match &event {
                                CoreEvent::DownloadProgress { id, downloaded, total, speed, eta } => {
                                    serde_json::json!({
                                        "type": "DownloadProgress",
                                        "payload": {
                                            "id": id.to_string(),
                                            "downloaded": downloaded,
                                            "total": total,
                                            "speed": speed,
                                            "eta": eta
                                        }
                                    })
                                }
                                CoreEvent::SegmentProgress { download_id, segment_index, downloaded } => {
                                    serde_json::json!({
                                        "type": "SegmentProgress",
                                        "payload": {
                                            "downloadId": download_id.to_string(),
                                            "segmentIndex": segment_index,
                                            "downloaded": downloaded
                                        }
                                    })
                                }
                                CoreEvent::DownloadStatusChanged { id, status, error } => {
                                    serde_json::json!({
                                        "type": "DownloadStatusChanged",
                                        "payload": {
                                            "id": id.to_string(),
                                            "status": status,
                                            "error": error
                                        }
                                    })
                                }
                                CoreEvent::DownloadAdded { download } => {
                                    serde_json::json!({
                                        "type": "DownloadAdded",
                                        "payload": {
                                            "download": download
                                        }
                                    })
                                }
                                CoreEvent::DownloadUpdated { download } => {
                                    serde_json::json!({
                                        "type": "DownloadUpdated",
                                        "payload": {
                                            "download": download
                                        }
                                    })
                                }
                                CoreEvent::DownloadRemoved { id } => {
                                    serde_json::json!({
                                        "type": "DownloadRemoved",
                                        "payload": {
                                            "id": id.to_string()
                                        }
                                    })
                                }
                                CoreEvent::QueueStarted { id } => {
                                    serde_json::json!({
                                        "type": "QueueStarted",
                                        "payload": { "id": id.to_string() }
                                    })
                                }
                                CoreEvent::QueueCompleted { id } => {
                                    serde_json::json!({
                                        "type": "QueueCompleted",
                                        "payload": { "id": id.to_string() }
                                    })
                                }
                                CoreEvent::Error { message, context } => {
                                    serde_json::json!({
                                        "type": "Error",
                                        "payload": {
                                            "message": message,
                                            "context": context
                                        }
                                    })
                                }
                                CoreEvent::CredentialRequired { download_id, domain, url, status_code } => {
                                    serde_json::json!({
                                        "type": "CredentialRequired",
                                        "payload": {
                                            "downloadId": download_id.to_string(),
                                            "domain": domain,
                                            "url": url,
                                            "statusCode": status_code
                                        }
                                    })
                                }
                                CoreEvent::MirrorsChanged { download_id, set } => {
                                    serde_json::json!({
                                        "type": "MirrorsChanged",
                                        "payload": { "downloadId": download_id.to_string(), "set": set }
                                    })
                                }
                                CoreEvent::MirrorActivity { download_id, sources } => {
                                    serde_json::json!({
                                        "type": "MirrorActivity",
                                        "payload": { "downloadId": download_id.to_string(), "sources": sources }
                                    })
                                }
                                CoreEvent::ExtractionUpdated { task } => {
                                    serde_json::json!({
                                        "type": "ExtractionUpdated",
                                        "payload": { "task": task }
                                    })
                                }
                                CoreEvent::ExtractionRemoved { id } => {
                                    serde_json::json!({
                                        "type": "ExtractionRemoved",
                                        "payload": { "id": id.to_string() }
                                    })
                                }
                            };
                            
                            if let Err(e) = app_handle.emit(event_name, payload) {
                                tracing::warn!("Failed to emit event {}: {}", event_name, e);
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                            tracing::warn!("Event receiver lagged by {} messages", n);
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                            tracing::info!("Event channel closed, stopping forwarding");
                            break;
                        }
                    }
                }
            }
        });
    }

    #[allow(dead_code)]
    pub async fn with_core<F, R>(&self, f: F) -> Result<R, String>
    where
        F: FnOnce(&FDownlyCore) -> R,
    {
        let guard = self.core.read().await;
        guard
            .as_ref()
            .map(f)
            .ok_or_else(|| "Core not initialized".to_string())
    }

    pub async fn with_core_async<F, Fut, R>(&self, f: F) -> Result<R, String>
    where
        F: FnOnce(FDownlyCore) -> Fut,
        Fut: std::future::Future<Output = Result<R, fdownly_core::FDownlyError>>,
    {
        let guard = self.core.read().await;
        match guard.as_ref() {
            Some(core) => f(core.clone()).await.map_err(|e| e.to_string()),
            None => Err("Core not initialized".to_string()),
        }
    }
}
