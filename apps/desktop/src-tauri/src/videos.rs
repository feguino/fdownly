//! The Video window: what a video page or playlist offers, and downloading it.
//!
//! A lookup or download that needs a tool first installs it, when the user
//! allows that. The answer is then `{"pending": …}` and the window asks again.
use crate::{state::AppState, tools};
use fdownly_core::social::{link_kind, LinkKind, PlaylistEntry};
use fdownly_types::Download;
use serde_json::{json, Value};
use std::path::PathBuf;
use tauri::{AppHandle, State};
use uuid::Uuid;

/// `None` when everything is there, or nothing may be installed: the core then
/// says what is missing.
async fn waiting_for_tool(app: &AppHandle, state: &AppState, page: &str, format: Option<&str>) -> Result<Option<Value>, String> {
    let allowed = state.with_core_async(|core| async move { Ok(core.get_settings().await.auto_install_tools) }).await?;
    let Some(reply) = allowed.then(|| tools::prepare(app, page, format)).flatten() else { return Ok(None) };
    match reply.get("error").and_then(Value::as_str) {
        Some(error) => Err(error.into()),
        None => Ok(Some(reply)),
    }
}

#[tauri::command]
pub fn video_link_kind(url: String) -> Option<LinkKind> {
    link_kind(&url)
}

/// `{"video": …}` with the formats and subtitles, or `{"playlist": …}`.
#[tauri::command]
pub async fn look_up_video(app: AppHandle, state: State<'_, AppState>, page: String, playlist: bool) -> Result<Value, String> {
    if let Some(pending) = waiting_for_tool(&app, &state, &page, None).await? {
        return Ok(pending);
    }
    state
        .with_core_async(|core| async move {
            Ok(if playlist {
                json!({ "playlist": core.look_up_playlist(&page).await? })
            } else {
                json!({ "video": core.look_up_video(&page).await? })
            })
        })
        .await
}

fn added(downloads: Vec<Download>) -> Value {
    json!({ "added": downloads.len() })
}

#[tauri::command(rename_all = "snake_case")]
pub async fn add_video(
    app: AppHandle,
    state: State<'_, AppState>,
    page: String,
    picks: Vec<String>,
    destination: String,
    queue_id: String,
    start_later: bool,
) -> Result<Value, String> {
    let queue = Uuid::parse_str(&queue_id).map_err(|e| e.to_string())?;
    for pick in &picks {
        if let Some(pending) = waiting_for_tool(&app, &state, &page, Some(pick)).await? {
            return Ok(pending);
        }
    }
    state
        .with_core_async(|core| async move {
            core.add_video(&page, &picks, PathBuf::from(destination), queue, !start_later).await.map(added)
        })
        .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn add_playlist(
    app: AppHandle,
    state: State<'_, AppState>,
    title: String,
    entries: Vec<PlaylistEntry>,
    quality: String,
    destination: String,
    queue_id: String,
    start_later: bool,
) -> Result<Value, String> {
    let queue = Uuid::parse_str(&queue_id).map_err(|e| e.to_string())?;
    let Some(first) = entries.first() else { return Err("Select at least one video.".into()) };
    if let Some(pending) = waiting_for_tool(&app, &state, &first.page, Some(&quality)).await? {
        return Ok(pending);
    }
    state
        .with_core_async(|core| async move {
            core.add_playlist(&title, &entries, &quality, PathBuf::from(destination), queue, !start_later).await.map(added)
        })
        .await
}
