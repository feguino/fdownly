//! The Files window: what a page of files, a release or a repository offers.
use crate::state::AppState;
use fdownly_core::folders::{FolderFile, FolderListing};
use std::path::PathBuf;
use tauri::State;
use uuid::Uuid;

#[tauri::command]
pub async fn is_folder_link(state: State<'_, AppState>, url: String) -> Result<bool, String> {
    state.with_core_async(|core| async move { Ok(core.is_folder_link(&url).await) }).await
}

/// `deep` looks into the folders below as well.
#[tauri::command]
pub async fn look_up_folder(state: State<'_, AppState>, url: String, deep: bool) -> Result<FolderListing, String> {
    state.with_core_async(|core| async move { core.look_up_folder(&url, deep).await }).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn add_folder(
    state: State<'_, AppState>,
    title: String,
    files: Vec<FolderFile>,
    destination: String,
    queue_id: String,
    start_later: bool,
) -> Result<usize, String> {
    let queue = Uuid::parse_str(&queue_id).map_err(|e| e.to_string())?;
    state
        .with_core_async(|core| async move {
            let added = core.add_folder(&title, &files, PathBuf::from(destination), queue, !start_later).await?;
            Ok(added.len())
        })
        .await
}
