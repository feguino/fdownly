//! Tauri commands for the desktop application

use crate::state::AppState;
use fdownly_types::{ArchiveSet, ConflictPolicy, Download, DownloadScheduling, ExtractionConflict, ExtractionPolicy, ExtractionTask, LinkInfo, Package, PackageOptions, Priority, Queue, QueueOptions, Settings, SiteCredential};
use std::path::PathBuf;
use tauri::{Manager, State};
use uuid::Uuid;

// ============================================================================
// Download Commands
// ============================================================================

/// Optional pre-probed info from batch import
#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub struct ProbedInfo {
    pub filename: Option<String>,
    pub size: Option<u64>,
    pub final_url: Option<String>,
}

/// What the New Download dialog picked.
fn download_target(
    destination: String,
    queue_id: &str,
    category_id: Option<String>,
) -> Result<fdownly_core::DownloadTarget, String> {
    let uuid = |s: &str| Uuid::parse_str(s).map_err(|e| e.to_string());
    Ok(fdownly_core::DownloadTarget {
        destination: PathBuf::from(destination),
        queue_id: uuid(queue_id)?,
        category_id: category_id.as_deref().map(uuid).transpose()?,
    })
}

/// Start a download that was just added. If that fails it is still added, and
/// the list shows why.
async fn start_added(core: &fdownly_core::FDownlyCore, id: Uuid) {
    if let Err(e) = core.resume_download(id).await {
        tracing::warn!("Could not start added download {}: {}", id, e);
    }
}

/// Detect if a URL points to an HLS/DASH manifest.
fn is_streaming_url(url: &str) -> Option<&'static str> {
    // Check path component (ignore query params) for manifest extensions
    let path = url.split('?').next().unwrap_or(url).to_lowercase();
    if path.ends_with(".m3u8") || path.contains(".m3u8/") {
        Some("hls")
    } else if path.ends_with(".mpd") || path.contains(".mpd/") {
        Some("dash")
    } else {
        None
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn add_download(
    state: State<'_, AppState>,
    url: String,
    destination: String,
    queue_id: String,
    category_id: Option<String>,
    probed_info: Option<ProbedInfo>,
    start_later: Option<bool>,
    cookies: Option<String>,
    referrer: Option<String>,
    checksum: Option<String>,
    mirrors: Option<Vec<String>>,
) -> Result<Download, String> {
    tracing::info!("[add_download] URL={} start_later={:?}", &url, start_later);
    // Reject a malformed hash before anything is added (DL-004).
    let checksum = checksum.filter(|c| !c.trim().is_empty());
    if let Some(text) = &checksum {
        fdownly_types::Checksum::parse(text, None)?;
    }
    let target = download_target(destination, &queue_id, category_id)?;

    // Auto-detect HLS/DASH streaming URLs and route to the streaming pipeline.
    if let Some(_protocol) = is_streaming_url(&url) {
        let filename = probed_info.as_ref().and_then(|p| p.filename.clone());
        let auto_start = !start_later.unwrap_or(false);
        return state
            .with_core_async(|core| async move {
                core.download_hls_stream(
                    &url,
                    target,
                    None,
                    filename,
                    None,
                    cookies.clone(),
                    None,
                    auto_start,
                )
                .await
            })
            .await;
    }

    let auto_start = !start_later.unwrap_or(false);

    state
        .with_core_async(|core| async move { 
            // Start only after everything is stored, so a small file cannot
            // finish before its name, hash and mirrors are known.
            let mut download = core.add_download(&url, target.destination, target.queue_id, target.category_id, cookies.clone(), false).await?;
            let id = download.id;
            if let Some(referrer) = &referrer {
                download = core.set_download_referrer(id, referrer).await?;
            }
            if checksum.is_some() {
                download = core.set_download_checksum(id, checksum).await?;
            }
            let mirrors = mirrors.unwrap_or_default();
            if mirrors.iter().any(|m| !m.trim().is_empty()) {
                core.add_mirrors(id, mirrors).await?;
            }
            if let Some(info) = probed_info {
                download = core.apply_probed_info(id, info.filename.as_deref(), info.size, info.final_url.as_deref()).await?;
            }
            if auto_start {
                start_added(&core, id).await;
            }
            
            Ok(download)
        })
        .await
}

/// Set or clear a download's expected hash (`sha256:…`, or hex alone: the
/// algorithm follows from the length). A completed download is checked now.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_download_checksum(
    state: State<'_, AppState>,
    id: String,
    checksum: Option<String>,
) -> Result<Download, String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.set_download_checksum(uuid, checksum).await })
        .await
}

/// Add the files of a Metalink document (`.meta4`, `.metalink`), with their
/// mirrors and checksums (DL-019).
#[tauri::command(rename_all = "snake_case")]
pub async fn import_metalink(
    state: State<'_, AppState>,
    path: String,
    destination: String,
    queue_id: String,
    start: bool,
) -> Result<Vec<Download>, String> {
    const MAX: u64 = 8 * 1024 * 1024;
    let len = tokio::fs::metadata(&path).await.map_err(|e| e.to_string())?.len();
    if len > MAX {
        return Err("The Metalink file is too large".into());
    }
    let xml = tokio::fs::read_to_string(&path).await.map_err(|e| e.to_string())?;
    let queue = Uuid::parse_str(&queue_id).map_err(|e| e.to_string())?;
    let dest = PathBuf::from(destination);
    state
        .with_core_async(|core| async move { core.import_metalink(&xml, dest, queue, start).await })
        .await
}

/// A download's mirrors, strategy and active source (issue #23).
#[tauri::command(rename_all = "snake_case")]
pub async fn get_mirrors(state: State<'_, AppState>, download_id: String) -> Result<fdownly_types::MirrorSet, String> {
    let id = Uuid::parse_str(&download_id).map_err(|e| e.to_string())?;
    state.with_core_async(|core| async move { core.get_mirrors(id).await }).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn add_mirrors(
    state: State<'_, AppState>,
    download_id: String,
    urls: Vec<String>,
) -> Result<fdownly_types::MirrorSet, String> {
    let id = Uuid::parse_str(&download_id).map_err(|e| e.to_string())?;
    state.with_core_async(|core| async move { core.add_mirrors(id, urls).await }).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn update_mirror(
    state: State<'_, AppState>,
    mirror_id: String,
    patch: fdownly_core::mirrors::MirrorPatch,
) -> Result<fdownly_types::MirrorSet, String> {
    let id = Uuid::parse_str(&mirror_id).map_err(|e| e.to_string())?;
    state.with_core_async(|core| async move { core.update_mirror(id, patch).await }).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn remove_mirror(state: State<'_, AppState>, mirror_id: String) -> Result<fdownly_types::MirrorSet, String> {
    let id = Uuid::parse_str(&mirror_id).map_err(|e| e.to_string())?;
    state.with_core_async(|core| async move { core.remove_mirror(id).await }).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_mirror_strategy(
    state: State<'_, AppState>,
    download_id: String,
    strategy: fdownly_types::MirrorStrategy,
) -> Result<fdownly_types::MirrorSet, String> {
    let id = Uuid::parse_str(&download_id).map_err(|e| e.to_string())?;
    state.with_core_async(|core| async move { core.set_mirror_strategy(id, strategy).await }).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn test_mirrors(
    state: State<'_, AppState>,
    download_id: String,
    mirror_id: Option<String>,
) -> Result<fdownly_types::MirrorSet, String> {
    let id = Uuid::parse_str(&download_id).map_err(|e| e.to_string())?;
    let mirror = mirror_id.map(|m| Uuid::parse_str(&m)).transpose().map_err(|e| e.to_string())?;
    state.with_core_async(|core| async move { core.test_mirrors(id, mirror).await }).await
}

/// Hash a completed download again and compare it with the expected hash.
#[tauri::command]
pub async fn verify_download_checksum(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.verify_download_checksum(uuid).await.map(|_| ()) })
        .await
}

/// Request for batch adding downloads
#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BatchDownloadRequest {
    pub url: String,
    pub probed_info: Option<ProbedInfo>,
}

/// Add multiple downloads at once (batch import)
#[tauri::command(rename_all = "snake_case")]
pub async fn add_downloads_batch(
    state: State<'_, AppState>,
    downloads: Vec<BatchDownloadRequest>,
    destination: String,
    queue_id: String,
    category_id: Option<String>,
    start_immediately: Option<bool>,
) -> Result<Vec<Download>, String> {
    let queue_uuid = Uuid::parse_str(&queue_id).map_err(|e| e.to_string())?;
    let category_uuid = category_id.map(|s| Uuid::parse_str(&s).map_err(|e| e.to_string())).transpose()?;
    let dest_path = PathBuf::from(destination);
    let should_start = start_immediately.unwrap_or(false);

    state
        .with_core_async(|core| async move {
            let mut results = Vec::with_capacity(downloads.len());
            
            for req in downloads {
                let add_result = core.add_download(&req.url, dest_path.clone(), queue_uuid, category_uuid, None, should_start && is_streaming_url(&req.url).is_some()).await;
                
                match add_result {
                    Ok(mut download) => {
                        // Streams name themselves and may be running already.
                        if is_streaming_url(&req.url).is_none() {
                            if let Some(info) = req.probed_info {
                                download = core.apply_probed_info(download.id, info.filename.as_deref(), info.size, info.final_url.as_deref()).await?;
                            }
                            if should_start {
                                start_added(&core, download.id).await;
                            }
                        }
                        results.push(download);
                    }
                    Err(e) => {
                        tracing::warn!("Failed to add download {}: {}", req.url, e);
                        // Continue with other downloads
                    }
                }
            }
            
            Ok(results)
        })
        .await
}

#[tauri::command]
pub async fn pause_download(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.pause_download(uuid).await })
        .await
}

#[tauri::command]
pub async fn resume_download(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.resume_download(uuid).await })
        .await
}

#[tauri::command]
pub async fn retry_download(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.retry_download(uuid).await })
        .await
}

/// Stop recording a live stream and keep the file.
#[tauri::command]
pub async fn finish_recording(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.finish_recording(uuid).await })
        .await
}

#[tauri::command]
pub async fn cancel_download(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.cancel_download(uuid).await })
        .await
}

/// Start an HLS/DASH media download (called after user approves in dialog).
/// This is the second half of the unified pipeline:
/// 1. Extension sends media → server shows dialog (handle_media_download)
/// 2. User clicks Download → frontend calls this command
/// 3. This calls core.download_hls_stream() to begin segment downloading
#[tauri::command(rename_all = "snake_case")]
pub async fn start_media_download(
    state: State<'_, AppState>,
    master_url: String,
    protocol: String,
    destination: String,
    queue_id: String,
    category_id: Option<String>,
    variant_index: Option<usize>,
    filename: Option<String>,
    page_title: Option<String>,
    cookies: Option<String>,
    referrer: Option<String>,
    start_later: Option<bool>,
) -> Result<fdownly_types::Download, String> {
    tracing::info!(
        "[start_media_download] protocol={} variant={:?} start_later={:?}",
        protocol, variant_index, start_later,
    );
    if protocol != "hls" && protocol != "dash" {
        return Err(format!("Unsupported media protocol: {}", protocol));
    }
    let target = download_target(destination, &queue_id, category_id)?;
    let auto_start = !start_later.unwrap_or(false);
    state
        .with_core_async(|core| async move {
            core.download_hls_stream(
                &master_url,
                target,
                variant_index,
                filename,
                page_title,
                cookies,
                referrer,
                auto_start,
            )
            .await
        })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_download(
    state: State<'_, AppState>,
    id: String,
    delete_file: bool,
) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.delete_download(uuid, delete_file).await })
        .await
}

/// `null` means "clear this" and a missing field means "leave it". Serde's
/// default reads both as `None`.
fn nullable<'de, T, D>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    T: serde::Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    serde::Deserialize::deserialize(d).map(Some)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DownloadUpdates {
    #[serde(default, deserialize_with = "nullable")]
    pub speed_limit: Option<Option<u64>>,
    #[serde(default, deserialize_with = "nullable")]
    pub category_id: Option<Option<String>>,
    pub destination: Option<String>,
}

#[tauri::command]
pub async fn update_download(
    state: State<'_, AppState>,
    id: String,
    updates: DownloadUpdates,
) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move {
            // Update speed limit for running downloads
            if let Some(speed_limit) = updates.speed_limit {
                core.update_download_speed_limit(uuid, speed_limit).await?;
            }

            let db = core.download_manager.db();
            if let Some(category_id) = updates.category_id {
                let category_id = category_id.and_then(|s| Uuid::parse_str(&s).ok());
                db.set_category(uuid, category_id).await?;
            }
            if let Some(destination) = updates.destination {
                db.set_destination(uuid, &PathBuf::from(destination)).await?;
            }
            Ok(())
        })
        .await
}

#[tauri::command]
pub async fn get_downloads(state: State<'_, AppState>) -> Result<Vec<Download>, String> {
    state
        .with_core_async(|core| async move { core.get_all_downloads().await })
        .await
}

/// Probe the link of the New Download dialog, with the browser's session for it
/// when the extension sent one.
#[tauri::command]
pub async fn probe_link(
    state: State<'_, AppState>,
    url: String,
    cookies: Option<String>,
    referrer: Option<String>,
) -> Result<LinkInfo, String> {
    state
        .with_core_async(|core| async move {
            Ok(core.probe_link(&url, cookies.as_deref(), referrer.as_deref()).await)
        })
        .await
}

#[tauri::command]
pub async fn probe_links(
    state: State<'_, AppState>,
    urls: Vec<String>,
) -> Result<Vec<LinkInfo>, String> {
    state
        .with_core_async(|core| async move { Ok(core.probe_links(urls).await) })
        .await
}

// ============================================================================
// Package Commands (logical grouping; never moves files)
// ============================================================================

fn parse_ids(ids: &[String]) -> Result<Vec<Uuid>, String> {
    ids.iter().map(|id| Uuid::parse_str(id).map_err(|e| e.to_string())).collect()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_packages(state: State<'_, AppState>) -> Result<Vec<Package>, String> {
    state
        .with_core_async(|core| async move { core.get_packages().await })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn create_package(
    state: State<'_, AppState>,
    options: PackageOptions,
    member_ids: Vec<String>,
) -> Result<Package, String> {
    let ids = parse_ids(&member_ids)?;
    state
        .with_core_async(|core| async move { core.create_package(options, ids).await })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn update_package(
    state: State<'_, AppState>,
    id: String,
    options: PackageOptions,
) -> Result<Package, String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.update_package(uuid, options).await })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_package(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.delete_package(uuid).await })
        .await
}

/// Assign downloads to a package, or make them standalone when `package_id` is null.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_package_membership(
    state: State<'_, AppState>,
    download_ids: Vec<String>,
    package_id: Option<String>,
) -> Result<Vec<Package>, String> {
    let ids = parse_ids(&download_ids)?;
    let pkg = package_id
        .map(|id| Uuid::parse_str(&id).map_err(|e| e.to_string()))
        .transpose()?;
    state
        .with_core_async(|core| async move { core.set_package_membership(ids, pkg).await })
        .await
}

// ============================================================================
// Scheduling Commands (priority, manual order, queue membership)
// ============================================================================

#[tauri::command(rename_all = "snake_case")]
pub async fn get_scheduling(state: State<'_, AppState>) -> Result<Vec<DownloadScheduling>, String> {
    state
        .with_core_async(|core| async move { core.get_scheduling().await })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_download_priority(
    state: State<'_, AppState>,
    download_ids: Vec<String>,
    priority: Priority,
) -> Result<Vec<DownloadScheduling>, String> {
    let ids = parse_ids(&download_ids)?;
    state
        .with_core_async(|core| async move { core.set_download_priority(ids, priority).await })
        .await
}

/// Persist a queue's full manual order (every download in the queue, once).
#[tauri::command(rename_all = "snake_case")]
pub async fn reorder_queue(
    state: State<'_, AppState>,
    queue_id: String,
    ordered_ids: Vec<String>,
) -> Result<Vec<DownloadScheduling>, String> {
    let queue = Uuid::parse_str(&queue_id).map_err(|e| e.to_string())?;
    let ids = parse_ids(&ordered_ids)?;
    state
        .with_core_async(|core| async move { core.reorder_queue(queue, ids).await })
        .await
}

/// Move downloads to another queue (persisted; previously frontend-only).
#[tauri::command(rename_all = "snake_case")]
pub async fn move_downloads(
    state: State<'_, AppState>,
    download_ids: Vec<String>,
    queue_id: String,
) -> Result<(), String> {
    let queue = Uuid::parse_str(&queue_id).map_err(|e| e.to_string())?;
    let ids = parse_ids(&download_ids)?;
    state
        .with_core_async(|core| async move { core.move_downloads(ids, queue).await })
        .await
}

// ============================================================================
// Archive Extraction Commands (design.md §11)
// ============================================================================

/// Detect archive sets among downloads (also the "rescan" action).
#[tauri::command(rename_all = "snake_case")]
pub async fn get_archive_sets(state: State<'_, AppState>) -> Result<Vec<ArchiveSet>, String> {
    state
        .with_core_async(|core| async move { core.get_archive_sets().await })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_extraction_tasks(state: State<'_, AppState>) -> Result<Vec<ExtractionTask>, String> {
    state.with_core(|core| core.get_extraction_tasks()).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn get_extraction_policy(state: State<'_, AppState>) -> Result<ExtractionPolicy, String> {
    state.with_core(|core| core.get_extraction_policy()).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_extraction_policy(
    state: State<'_, AppState>,
    policy: ExtractionPolicy,
) -> Result<ExtractionPolicy, String> {
    state
        .with_core_async(|core| async move { core.set_extraction_policy(policy).await })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn preview_extract_destination(state: State<'_, AppState>, archive_key: String) -> Result<PathBuf, String> {
    state
        .with_core_async(|core| async move { core.preview_extract_destination(&archive_key).await })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn extract_archive(
    state: State<'_, AppState>,
    archive_key: String,
    force: bool,
) -> Result<ExtractionTask, String> {
    state
        .with_core_async(|core| async move { core.extract_archive(&archive_key, force).await })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn retry_extraction(state: State<'_, AppState>, task_id: String) -> Result<ExtractionTask, String> {
    let id = Uuid::parse_str(&task_id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.retry_extraction(id).await })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn cancel_extraction(state: State<'_, AppState>, task_id: String) -> Result<ExtractionTask, String> {
    let id = Uuid::parse_str(&task_id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.cancel_extraction(id).await })
        .await
}

/// Files a paused extraction would write over (status `needs_decision`).
#[tauri::command(rename_all = "snake_case")]
pub async fn get_extraction_conflicts(state: State<'_, AppState>, task_id: String) -> Result<Vec<ExtractionConflict>, String> {
    let id = Uuid::parse_str(&task_id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.get_extraction_conflicts(id) })
        .await
}

/// One decision per conflict, in the order `get_extraction_conflicts` gave them.
#[tauri::command(rename_all = "snake_case")]
pub async fn resolve_extraction_conflicts(
    state: State<'_, AppState>,
    task_id: String,
    decisions: Vec<ConflictPolicy>,
) -> Result<(), String> {
    let id = Uuid::parse_str(&task_id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.resolve_extraction_conflicts(id, decisions) })
        .await
}

/// Archive password for this session; `remember` also keeps it in the OS
/// credential store. `None` forgets it (both). Never logged.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_archive_password(
    state: State<'_, AppState>,
    archive_key: String,
    password: Option<String>,
    remember: Option<bool>,
) -> Result<(), String> {
    let remember = remember.unwrap_or(false);
    state
        .with_core_async(|core| async move { core.set_archive_password(&archive_key, password, remember).await })
        .await
}

#[derive(serde::Serialize)]
pub struct RememberedArchivePassword {
    pub key: String,
    pub name: String,
}

/// Archive passwords kept in the OS credential store (names only).
#[tauri::command]
pub async fn get_remembered_archive_passwords(state: State<'_, AppState>) -> Result<Vec<RememberedArchivePassword>, String> {
    state
        .with_core_async(|core| async move {
            Ok(core
                .remembered_archive_passwords()
                .await?
                .into_iter()
                .map(|(key, name)| RememberedArchivePassword { key, name })
                .collect())
        })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn forget_archive_password(state: State<'_, AppState>, archive_key: String) -> Result<(), String> {
    state
        .with_core_async(|core| async move { core.forget_archive_password(&archive_key).await })
        .await
}

/// Add a saved archive password (no key) or edit one. An empty password on
/// edit keeps the saved value. Never logged.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_archive_password(
    state: State<'_, AppState>,
    archive_key: Option<String>,
    name: String,
    password: Option<String>,
) -> Result<String, String> {
    state
        .with_core_async(|core| async move { core.save_archive_password(archive_key, &name, password).await })
        .await
}

/// One saved archive password in clear text, when the user asks to see it.
#[tauri::command(rename_all = "snake_case")]
pub async fn reveal_archive_password(state: State<'_, AppState>, archive_key: String) -> Result<String, String> {
    state
        .with_core_async(|core| async move { core.reveal_archive_password(&archive_key).await })
        .await
}

/// Remove finished task records; returns the ids actually removed.
#[tauri::command(rename_all = "snake_case")]
pub async fn clear_extraction_tasks(state: State<'_, AppState>, task_ids: Vec<String>) -> Result<Vec<Uuid>, String> {
    let ids = parse_ids(&task_ids)?;
    state
        .with_core_async(|core| async move { core.clear_extraction_tasks(&ids).await })
        .await
}

// ============================================================================
// Queue Commands
// ============================================================================

#[tauri::command]
pub async fn get_queues(state: State<'_, AppState>) -> Result<Vec<Queue>, String> {
    state
        .with_core_async(|core| async move { Ok(core.get_queues().await) })
        .await
}

#[tauri::command]
pub async fn create_queue(
    state: State<'_, AppState>,
    name: String,
    options: QueueOptions,
) -> Result<Queue, String> {
    state
        .with_core_async(|core| async move { core.create_queue(&name, options).await })
        .await
}

#[tauri::command]
pub async fn update_queue(
    state: State<'_, AppState>,
    id: String,
    options: QueueOptions,
) -> Result<Queue, String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.update_queue(uuid, options).await })
        .await
}

#[tauri::command]
pub async fn delete_queue(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.delete_queue(uuid).await })
        .await
}

#[tauri::command]
pub async fn start_queue(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.start_queue(uuid).await })
        .await
}

#[tauri::command]
pub async fn stop_queue(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.stop_queue(uuid).await })
        .await
}

/// Queue info with schedule timing
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueScheduleInfo {
    pub queue_id: String,
    pub seconds_until_start: Option<u64>,
}

/// Get schedule info for all queues with time until next start
#[tauri::command]
pub async fn get_queue_schedules(state: State<'_, AppState>) -> Result<Vec<QueueScheduleInfo>, String> {
    state
        .with_core_async(|core| async move {
            let queues = core.get_queues().await;
            Ok(queues.iter().map(|q| QueueScheduleInfo {
                queue_id: q.id.to_string(),
                seconds_until_start: core.get_time_until_next_start(q),
            }).collect())
        })
        .await
}

// ============================================================================
// Settings Commands
// ============================================================================

/// The last `days` days, or everything.
#[tauri::command]
pub async fn get_statistics(state: State<'_, AppState>, days: Option<u32>) -> Result<fdownly_types::Statistics, String> {
    state.with_core_async(|core| async move { core.get_statistics(days).await }).await
}

#[tauri::command]
pub async fn clear_statistics(state: State<'_, AppState>) -> Result<(), String> {
    state.with_core_async(|core| async move { core.clear_statistics().await }).await
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    let portable = state.portable;
    state
        .with_core_async(|core| async move {
            let mut settings = core.get_settings().await;
            if portable {
                settings.start_on_boot = false;
            }
            Ok(settings)
        })
        .await
}

/// Save settings. `start_on_boot` is registered with the OS first, and the
/// saved (and returned) value is what the OS actually has.
#[tauri::command]
pub async fn update_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    mut settings: Settings,
) -> Result<Settings, String> {
    tracing::info!("update_settings called with default_segments={}", settings.default_segments);
    if state.portable {
        settings.start_on_boot = false;
    } else if crate::startup::is_registered(&app) != Some(settings.start_on_boot) {
        settings.start_on_boot = crate::startup::apply(&app, settings.start_on_boot);
    }
    let saved = settings.clone();
    state
        .with_core_async(|core| async move { core.update_settings(settings).await })
        .await?;
    crate::keep_awake::settings_changed();
    Ok(saved)
}

// ============================================================================
// Credentials Commands
// ============================================================================

/// Whether passwords go to the OS credential store on this system.
#[tauri::command]
pub async fn secret_store_available(state: State<'_, AppState>) -> Result<bool, String> {
    state
        .with_core_async(|core| async move { Ok(core.secret_store_available().await) })
        .await
}

#[tauri::command]
pub async fn get_credentials(state: State<'_, AppState>) -> Result<Vec<SiteCredential>, String> {
    state
        .with_core_async(|core| async move { core.get_all_credentials().await })
        .await
}

#[tauri::command]
pub async fn add_credential(
    state: State<'_, AppState>,
    credential: SiteCredential,
) -> Result<SiteCredential, String> {
    state
        .with_core_async(|core| async move { core.upsert_credential(credential).await })
        .await
}

#[tauri::command]
pub async fn update_credential(
    state: State<'_, AppState>,
    credential: SiteCredential,
) -> Result<SiteCredential, String> {
    state
        .with_core_async(|core| async move { core.upsert_credential(credential).await })
        .await
}

#[tauri::command]
pub async fn delete_credential(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.delete_credential(uuid).await })
        .await
}

// ============================================================================
// Data Commands
// ============================================================================

#[tauri::command]
pub async fn export_data(state: State<'_, AppState>) -> Result<String, String> {
    state
        .with_core_async(|core| async move { core.export_data().await })
        .await
}

#[tauri::command]
pub async fn import_data(state: State<'_, AppState>, data: String) -> Result<(), String> {
    // Nobody is asked here, so commands in the file are left out.
    state
        .with_core_async(|core| async move { core.import_data(&data, false).await.map(|_| ()) })
        .await
}

// ============================================================================
// File System Commands
// ============================================================================

/// Select the file in the system file manager. `not_found` if it is gone.
#[tauri::command(rename_all = "snake_case")]
pub async fn show_in_folder(path: String) -> Result<(), String> {
    crate::file_actions::reveal(&crate::file_actions::native_path(&path))
}

/// Free space on the volume holding `path` (status bar). `None` if unknown.
#[tauri::command(rename_all = "snake_case")]
pub async fn get_disk_space(path: String) -> Result<Option<fdownly_core::disk::DiskSpace>, String> {
    tauri::async_runtime::spawn_blocking(move || fdownly_core::disk::disk_space(std::path::Path::new(&path)))
        .await
        .map_err(|e| e.to_string())
}

// ============================================================================
// Browser extension pairing
// ============================================================================

#[tauri::command(rename_all = "snake_case")]
pub fn browser_pairing_status(state: State<'_, AppState>) -> crate::pairing::PairingStatus {
    state.pairing.status()
}

/// A one-time code to type into the extension. The token itself never
/// reaches the UI.
#[tauri::command(rename_all = "snake_case")]
pub fn browser_pairing_start(state: State<'_, AppState>) -> crate::pairing::PairingCode {
    state.pairing.start_code()
}

/// Link Collector clipboard watching (DL-011): on or off. The frontend keeps
/// the choice and sends it at startup.
#[tauri::command]
pub fn set_clipboard_watch(app: tauri::AppHandle, state: State<'_, AppState>, enabled: bool) {
    state.clipboard.set_enabled(&app, enabled);
}

const MAX_LINK_FILE: u64 = 4 * 1024 * 1024;

fn link_file_extension_ok(path: &std::path::Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("txt" | "csv" | "lst" | "list")
    )
}

/// Read a link list for the Link Collector (DL-010): .txt/.csv/.lst, 4 MiB at most.
#[tauri::command]
pub async fn read_link_file(path: String) -> Result<String, String> {
    let path = PathBuf::from(path);
    if !link_file_extension_ok(&path) {
        return Err("Choose a .txt, .csv or .lst file".into());
    }
    let len = tokio::fs::metadata(&path).await.map_err(|e| e.to_string())?.len();
    if len > MAX_LINK_FILE {
        return Err("The file is too large (4 MiB at most)".into());
    }
    let bytes = tokio::fs::read(&path).await.map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Write an exported link list (DL-010): only .txt or .csv.
#[tauri::command]
pub async fn write_link_file(path: String, contents: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
    if !matches!(ext.as_deref(), Some("txt" | "csv")) {
        return Err("Export to a .txt or .csv file".into());
    }
    tokio::fs::write(&path, contents).await.map_err(|e| e.to_string())
}

/// Settings → Browser integration (issue #20): server and extension status.
#[tauri::command]
pub fn browser_integration_status(state: State<'_, AppState>) -> crate::integration::IntegrationStatus {
    state.integration.status(state.pairing.status().paired)
}

#[tauri::command(rename_all = "snake_case")]
pub fn browser_pairing_cancel(state: State<'_, AppState>) {
    state.pairing.cancel_code();
}

/// Disconnect every paired browser (new token).
#[tauri::command(rename_all = "snake_case")]
pub fn browser_pairing_revoke(state: State<'_, AppState>) -> crate::pairing::PairingStatus {
    state.pairing.revoke();
    state.integration.reset_contact();
    tracing::info!("Browser extension pairing revoked");
    state.pairing.status()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn open_folder(path: String) -> Result<(), String> {
    crate::file_actions::open_folder(&crate::file_actions::native_path(&path))
}

/// Open a file with its default app. Executables are refused with
/// `executable` until the user confirms (`allow_executable`).
#[tauri::command(rename_all = "snake_case")]
pub async fn open_file(path: String, allow_executable: Option<bool>) -> Result<(), String> {
    crate::file_actions::open_file(&crate::file_actions::native_path(&path), allow_executable.unwrap_or(false))
}

#[tauri::command]
pub async fn delete_file_only(path: String) -> Result<(), String> {
    let path = PathBuf::from(&path);
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn file_exists(path: String) -> Result<bool, String> {
    let path = PathBuf::from(&path);
    Ok(path.exists())
}

/// The command as typed, for the system's shell.
fn shell_command(command: &str) -> std::process::Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut shell = std::process::Command::new("cmd");
        // cmd does not know the \" that arg() makes of a quote. With /S it
        // removes the outer quotes and runs the rest unchanged.
        shell.args(["/S", "/C"]).raw_arg(format!("\"{command}\""));
        shell
    }
    #[cfg(not(target_os = "windows"))]
    {
        let mut shell = std::process::Command::new("sh");
        shell.args(["-c", command]);
        shell
    }
}

#[cfg(test)]
mod shell_command_tests {
    #[test]
    fn runs_commands_with_quotes_and_spaces() {
        let dir = std::env::temp_dir().join(format!("fdownly run {}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let (script, body) = if cfg!(windows) {
            (dir.join("a script.cmd"), "@echo got %~1")
        } else {
            (dir.join("a script.sh"), "echo got $1")
        };
        std::fs::write(&script, body).unwrap();
        let shell = if cfg!(windows) { "" } else { "sh " };
        let command = format!(r#"{shell}"{}" "two words" && echo done"#, script.display());
        let output = super::shell_command(&command).output().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let text = String::from_utf8_lossy(&output.stdout).replace('\r', "");
        assert_eq!(text.lines().map(str::trim).collect::<Vec<_>>(), ["got two words", "done"], "{output:?}");
    }
}

/// Execute a post-download action (shutdown, sleep, hibernate, run_command)
#[tauri::command]
pub async fn execute_post_action(action: String, command: Option<String>) -> Result<(), String> {
    match action.as_str() {
        "none" => Ok(()),
        "notify" => Ok(()), // Handled on frontend via notifications
        // Same commands as Settings ▸ General ▸ Sleep ▸ When all downloads finish.
        // The app now sends these through run_power_action after a countdown.
        "sleep" | "shutdown" | "hibernate" => {
            let power = match action.as_str() {
                "sleep" => crate::power::PowerAction::Sleep,
                "shutdown" => crate::power::PowerAction::Shutdown,
                _ => crate::power::PowerAction::Hibernate,
            };
            tokio::task::spawn_blocking(move || crate::power::run(power)).await.map_err(|e| e.to_string())?
        }
        "run_command" => {
            if let Some(cmd) = command {
                shell_command(&cmd).spawn().map(|_| ()).map_err(|e| format!("Failed to run command: {}", e))
            } else {
                Err("No command provided".to_string())
            }
        }
        _ => Err(format!("Unknown action: {}", action)),
    }
}

/// Move a completed download file to a new destination. A file with the same
/// name there is kept.
#[tauri::command(rename_all = "snake_case")]
pub async fn move_download_file(
    state: State<'_, AppState>,
    id: String,
    new_destination: String,
) -> Result<(), String> {
    let download_uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move {
            core.move_file(download_uuid, PathBuf::from(new_destination)).await.map(|_| ())
        })
        .await
}

/// Rename a download's file (a multi-file torrent's folder). A torrent that is
/// sharing keeps sharing under the new name.
#[tauri::command]
pub async fn rename_download(state: State<'_, AppState>, id: String, name: String) -> Result<Download, String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move { core.rename_download(uuid, &name).await })
        .await
}

// ============================================================================
// Window Commands
// ============================================================================

/// Show the add download popup window (for browser extension integration)
#[tauri::command]
pub async fn show_add_download_popup(
    app_handle: tauri::AppHandle,
    state: State<'_, AppState>,
    url: Option<String>,
) -> Result<(), String> {
    state.window_manager.show_add_download_popup(&app_handle, url)
}

/// Open DevTools for the main window (dev mode only)
#[cfg(any(debug_assertions, feature = "devtools"))]
#[tauri::command]
pub async fn open_devtools(app_handle: tauri::AppHandle) -> Result<(), String> {
    if let Some(window) = app_handle.get_webview_window("main") {
        window.open_devtools();
        Ok(())
    } else {
        Err("Main window not found".to_string())
    }
}

/// Stub for release builds without devtools
#[cfg(not(any(debug_assertions, feature = "devtools")))]
#[tauri::command]
pub async fn open_devtools(_app_handle: tauri::AppHandle) -> Result<(), String> {
    Err("DevTools not available in release builds".to_string())
}

/// Clear all downloads from the database (dev mode reset)
#[tauri::command]
pub async fn clear_all_downloads(state: State<'_, AppState>) -> Result<(), String> {
    state
        .with_core_async(|core| async move {
            // Get all downloads and delete them
            let downloads = core.get_all_downloads().await?;
            for download in downloads {
                core.download_manager.db().delete_download(download.id).await?;
            }
            Ok(())
        })
        .await
}

// ============================================================================
// Torrents
// ============================================================================

/// The largest .torrent file read (real ones are well under 10 MB).
const MAX_TORRENT_FILE: u64 = 32 * 1024 * 1024;

/// Read a magnet link or a .torrent file and list its files. For a magnet
/// link this asks peers for the details, which can take a while.
#[tauri::command(rename_all = "snake_case")]
pub async fn inspect_torrent(
    state: State<'_, AppState>,
    magnet: Option<String>,
    file_path: Option<String>,
) -> Result<fdownly_types::TorrentPreview, String> {
    let source = match (magnet, file_path) {
        (Some(link), _) => fdownly_core::torrent::TorrentSource::magnet(&link).map_err(|e| e.to_string())?,
        (None, Some(path)) => {
            let len = tokio::fs::metadata(&path).await.map_err(|e| e.to_string())?.len();
            if len > MAX_TORRENT_FILE {
                return Err("This file is too large to be a .torrent file.".into());
            }
            fdownly_core::torrent::TorrentSource::File(tokio::fs::read(&path).await.map_err(|e| e.to_string())?)
        }
        (None, None) => return Err("Give a magnet link or a .torrent file.".into()),
    };
    state.with_core_async(|core| async move { core.inspect_torrent(source).await }).await
}

/// Add a torrent read by `inspect_torrent`. `selected` lists file indexes.
#[tauri::command(rename_all = "snake_case")]
pub async fn add_torrent(
    state: State<'_, AppState>,
    preview: fdownly_types::TorrentPreview,
    selected: Vec<usize>,
    magnet: Option<String>,
    destination: String,
    queue_id: String,
    category_id: Option<String>,
    start_later: Option<bool>,
) -> Result<Download, String> {
    if selected.is_empty() {
        return Err("Select at least one file.".into());
    }
    let queue_uuid = Uuid::parse_str(&queue_id).map_err(|e| e.to_string())?;
    let category_uuid = category_id.map(|s| Uuid::parse_str(&s).map_err(|e| e.to_string())).transpose()?;
    let dest_path = PathBuf::from(destination);
    let auto_start = !start_later.unwrap_or(false);
    state
        .with_core_async(|core| async move {
            core.add_torrent(&preview, &selected, magnet, dest_path, queue_uuid, category_uuid, auto_start)
                .await
                .map_err(|e| match e {
                    fdownly_core::FDownlyError::AlreadyExists(_) => fdownly_core::FDownlyError::InvalidOperation(
                        "This torrent is already in the download list.".into(),
                    ),
                    other => other,
                })
        })
        .await
}

#[derive(serde::Serialize)]
pub struct TorrentEngineStatus {
    /// The port peers connect to, once the engine has started.
    listen_port: Option<u16>,
    /// Port, DHT or UPnP changes wait for an app restart.
    restart_needed: bool,
}

#[tauri::command]
pub async fn torrent_engine_status(state: State<'_, AppState>) -> Result<TorrentEngineStatus, String> {
    state
        .with_core_async(|core| async move {
            Ok(TorrentEngineStatus {
                listen_port: core.torrents.listen_addr().map(|a| a.port()),
                restart_needed: core.torrents.restart_needed(),
            })
        })
        .await
}

/// Trackers and connected peers of a torrent (inspector).
#[tauri::command(rename_all = "snake_case")]
pub async fn torrent_details(state: State<'_, AppState>, id: String) -> Result<fdownly_core::torrent::TorrentDetails, String> {
    let uuid = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state.with_core_async(|core| async move { core.torrent_details(uuid).await }).await
}
