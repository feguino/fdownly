//! A lock on the data folder, held by a command-line process while it
//! downloads.
//!
//! Starting the core marks downloads left `Downloading` by a crash as paused.
//! The lock tells a second process that they are really running elsewhere, and
//! stops two processes from writing the same part files.

use std::fs::{File, OpenOptions};
use std::path::Path;
use std::time::Duration;

/// Held until dropped; the system releases it if the process dies.
pub struct TransferLock(#[allow(dead_code)] File);

fn open(data_dir: &Path) -> std::io::Result<File> {
    OpenOptions::new().create(true).truncate(false).write(true).read(true).open(data_dir.join("transfers.lock"))
}

impl TransferLock {
    /// `exclusive`: no other process may be downloading. Otherwise several can
    /// hold it together. `None` when another process is in the way.
    pub async fn acquire(data_dir: &Path, exclusive: bool) -> std::io::Result<Option<Self>> {
        let file = open(data_dir)?;
        // Another process takes it for an instant while starting up.
        for _ in 0..20 {
            let got = if exclusive { file.try_lock() } else { file.try_lock_shared() };
            match got {
                Ok(()) => return Ok(Some(Self(file))),
                Err(std::fs::TryLockError::WouldBlock) => tokio::time::sleep(Duration::from_millis(50)).await,
                Err(std::fs::TryLockError::Error(e)) => return Err(e),
            }
        }
        Ok(None)
    }

    /// For start-up: take it if nobody is downloading. An unusable lock file
    /// counts as free, so a crash is still recovered.
    pub(crate) fn busy(data_dir: &Path) -> bool {
        match open(data_dir) {
            Ok(file) => matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock)),
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{secrets::MemoryStore, FDownlyCore};
    use fdownly_types::{Download, DownloadStatus};
    use std::sync::Arc;
    use uuid::Uuid;

    #[tokio::test]
    async fn downloads_running_in_another_process_are_not_marked_paused() {
        let dir = std::env::temp_dir().join(format!("fdownly-lock-{}", Uuid::new_v4()));
        let open_core = || FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new()));
        let core = open_core().await.unwrap();
        let mut d = Download::new("https://example.com/a".into(), dir.clone(), Uuid::nil());
        d.status = DownloadStatus::Downloading;
        core.download_manager.db().upsert_download(&d).await.unwrap();

        let lock = TransferLock::acquire(&dir, false).await.unwrap().expect("free");
        assert!(TransferLock::acquire(&dir, false).await.unwrap().is_some(), "shared");
        assert!(TransferLock::acquire(&dir, true).await.unwrap().is_none(), "exclusive has to wait");
        let other = open_core().await.unwrap();
        assert_eq!(other.get_download(d.id).await.unwrap().status, DownloadStatus::Downloading);

        drop(lock);
        let after_crash = open_core().await.unwrap();
        assert_eq!(after_crash.get_download(d.id).await.unwrap().status, DownloadStatus::Paused);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
