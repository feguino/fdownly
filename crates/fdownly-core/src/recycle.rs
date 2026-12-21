//! Moving deleted files to the Recycle Bin (Windows) or Trash (macOS, Linux).
//!
//! A file that cannot go there, such as one on a network drive, is left where
//! it is and the reason returned: it is never deleted for good instead.

use crate::error::FDownlyError;
use std::path::{Path, PathBuf};

/// What happens to the files of a removed download.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileRemoval {
    Keep,
    Recycle,
    Permanent,
}

impl FileRemoval {
    pub fn new(delete_file: bool, permanently: bool) -> Self {
        match (delete_file, permanently) {
            (false, _) => Self::Keep,
            (true, false) => Self::Recycle,
            (true, true) => Self::Permanent,
        }
    }
}

/// Move files or whole folders to the bin. Missing ones are skipped.
pub async fn recycle(paths: Vec<PathBuf>) -> Result<(), FDownlyError> {
    tokio::task::spawn_blocking(move || {
        for path in paths.iter().filter(|p| p.symlink_metadata().is_ok()) {
            move_to_bin(path).map_err(|reason| FDownlyError::Recycle {
                file: path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned(),
                reason,
            })?;
        }
        Ok(())
    })
    .await
    .map_err(|e| FDownlyError::Unknown(e.to_string()))?
}

#[cfg(not(test))]
fn move_to_bin(path: &Path) -> Result<(), String> {
    #[allow(unused_mut)]
    let mut bin = trash::TrashContext::new();
    // The default asks Finder to do it, which needs a permission.
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        bin.set_delete_method(DeleteMethod::NsFileManager);
    }
    bin.delete(path).map_err(|e| match e {
        trash::Error::Os { description, .. } | trash::Error::Unknown { description } => description,
        e => e.to_string(),
    })
}

/// Tests keep out of the real bin: files go to `.test-bin` next to them. One
/// named `locked` cannot be moved.
#[cfg(test)]
fn move_to_bin(path: &Path) -> Result<(), String> {
    let name = path.file_name().unwrap();
    if name.to_string_lossy().contains("locked") {
        return Err("the Recycle Bin is not available on this drive".into());
    }
    let bin = path.with_file_name(".test-bin");
    std::fs::create_dir_all(&bin).and_then(|_| std::fs::rename(path, bin.join(name))).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{secrets::MemoryStore, FDownlyCore};
    use fdownly_types::DownloadStatus;
    use std::sync::Arc;
    use uuid::Uuid;

    async fn completed(core: &FDownlyCore, dir: &Path, name: &str) -> (Uuid, PathBuf) {
        let url = format!("http://files.test/{name}");
        let mut d = core.add_download(&url, dir.to_path_buf(), Uuid::nil(), None, None, false).await.unwrap();
        d.filename = name.into();
        d.status = DownloadStatus::Completed;
        core.download_manager.db().upsert_download(&d).await.unwrap();
        let file = dir.join(name);
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(&file, "data").unwrap();
        (d.id, file)
    }

    #[tokio::test]
    async fn deleted_files_go_to_the_bin_unless_asked_otherwise() {
        let root = std::env::temp_dir().join(format!("fdownly-bin-{}", Uuid::new_v4()));
        let core = FDownlyCore::with_secret_store(root.join("data"), Arc::new(MemoryStore::new())).await.unwrap();
        let out = root.join("out");
        let bin = out.join(".test-bin");

        let (id, file) = completed(&core, &out, "keep.bin").await;
        core.delete_download(id, false).await.unwrap();
        assert!(file.exists());

        let (id, file) = completed(&core, &out, "a.bin").await;
        core.delete_download(id, true).await.unwrap();
        assert!(!file.exists() && bin.join("a.bin").exists());
        assert!(core.get_download(id).await.is_err());

        // No bin for this file: nothing is lost, not even the list entry.
        let (id, file) = completed(&core, &out, "locked.bin").await;
        let error = core.delete_download(id, true).await.unwrap_err();
        assert!(matches!(error, FDownlyError::Recycle { .. }), "{error}");
        assert!(file.exists());
        assert_eq!(core.get_download(id).await.unwrap().status, DownloadStatus::Completed);

        // Already gone: only the entry is removed.
        let (gone, file) = completed(&core, &out, "gone.bin").await;
        std::fs::remove_file(&file).unwrap();
        core.delete_download(gone, true).await.unwrap();

        let mut settings = core.get_settings().await;
        settings.delete_permanently = true;
        core.update_settings(settings).await.unwrap();
        assert!(core.download_manager.db().load_settings().await.unwrap().delete_permanently);
        core.delete_download(id, true).await.unwrap();
        assert!(!out.join("locked.bin").exists() && !bin.join("locked.bin").exists());
        let _ = std::fs::remove_dir_all(root);
    }
}
