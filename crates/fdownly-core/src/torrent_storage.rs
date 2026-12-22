//! Torrent storage that writes some files under names of the user's choosing.
//!
//! librqbit's filesystem storage puts every file at `output folder / its path
//! in the torrent`. A single-file torrent the user renamed has its file
//! elsewhere, so it gets this storage instead: the same files, opened at the
//! names in `names` (by file index), read and written with librqbit's own
//! positional I/O. Other torrents keep librqbit's storage.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::IoSlice;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use librqbit::storage::filesystem::OurFileExt;
use librqbit::storage::{BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage};
use librqbit::{ManagedTorrentShared, TorrentMetadata};
use parking_lot::RwLock;

#[derive(Clone)]
pub(crate) struct RenamedFilesFactory {
    output_folder: PathBuf,
    /// File index -> path relative to the output folder.
    names: Arc<HashMap<usize, PathBuf>>,
}

impl RenamedFilesFactory {
    pub(crate) fn boxed(output_folder: PathBuf, names: HashMap<usize, PathBuf>) -> BoxStorageFactory {
        Self { output_folder, names: Arc::new(names) }.boxed()
    }
}

impl StorageFactory for RenamedFilesFactory {
    type Storage = RenamedFilesStorage;

    fn create(&self, _shared: &ManagedTorrentShared, _metadata: &TorrentMetadata) -> anyhow::Result<Self::Storage> {
        Ok(RenamedFilesStorage {
            output_folder: self.output_folder.clone(),
            names: self.names.clone(),
            files: Vec::new(),
        })
    }

    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }
}

pub(crate) struct RenamedFilesStorage {
    output_folder: PathBuf,
    names: Arc<HashMap<usize, PathBuf>>,
    /// One per file in the torrent; `None` for padding files and after `take`.
    files: Vec<RwLock<Option<File>>>,
}

impl RenamedFilesStorage {
    fn path_of(&self, file_id: usize, in_torrent: &Path) -> PathBuf {
        self.output_folder.join(self.names.get(&file_id).map(PathBuf::as_path).unwrap_or(in_torrent))
    }

    fn with_file<R>(&self, file_id: usize, f: impl FnOnce(&File) -> anyhow::Result<R>) -> anyhow::Result<R> {
        let slot = self.files.get(file_id).context("no such file")?.read();
        f(slot.as_ref().context("the file is closed")?)
    }
}

impl TorrentStorage for RenamedFilesStorage {
    fn init(&mut self, _shared: &ManagedTorrentShared, metadata: &TorrentMetadata) -> anyhow::Result<()> {
        let mut files = Vec::with_capacity(metadata.file_infos.len());
        for (id, info) in metadata.file_infos.iter().enumerate() {
            if info.attrs.padding {
                files.push(RwLock::new(None));
                continue;
            }
            let path = self.path_of(id, &info.relative_filename);
            std::fs::create_dir_all(path.parent().context("no parent folder")?)?;
            // As librqbit's storage with `overwrite`: continue into what is there.
            let file = OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(&path)
                .with_context(|| format!("error opening {path:?}"))?;
            mark_sparse(&file);
            files.push(RwLock::new(Some(file)));
        }
        self.files = files;
        Ok(())
    }

    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        self.with_file(file_id, |f| f.pread_exact(offset, buf))
    }

    fn pwrite_all(&self, file_id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        self.with_file(file_id, |f| f.pwrite_all(offset, buf))
    }

    fn pwrite_all_vectored(&self, file_id: usize, offset: u64, bufs: [IoSlice<'_>; 2]) -> anyhow::Result<usize> {
        self.with_file(file_id, |f| f.pwrite_all_vectored(offset, bufs))
    }

    fn remove_file(&self, file_id: usize, filename: &Path) -> anyhow::Result<()> {
        Ok(std::fs::remove_file(self.path_of(file_id, filename))?)
    }

    fn remove_directory_if_empty(&self, path: &Path) -> anyhow::Result<()> {
        let path = self.output_folder.join(path);
        if !path.is_dir() {
            anyhow::bail!("cannot remove dir: {path:?} is not a directory")
        }
        if std::fs::read_dir(&path)?.next().is_none() {
            std::fs::remove_dir(&path).with_context(|| format!("error removing {path:?}"))?;
        }
        Ok(())
    }

    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        self.with_file(file_id, |f| Ok(f.set_len(length)?))
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(Self {
            output_folder: self.output_folder.clone(),
            names: self.names.clone(),
            files: self.files.iter().map(|f| RwLock::new(f.write().take())).collect(),
        }))
    }
}

/// Let Windows leave the parts not written yet unallocated, as librqbit does:
/// otherwise a write far into a new file first fills everything before it.
#[cfg(windows)]
fn mark_sparse(file: &File) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Ioctl::FSCTL_SET_SPARSE;
    use windows::Win32::System::IO::DeviceIoControl;
    // SAFETY: the handle is the open file's, valid for this call; the control
    // code takes no buffers.
    let marked = unsafe { DeviceIoControl(HANDLE(file.as_raw_handle()), FSCTL_SET_SPARSE, None, 0, None, 0, None, None) };
    if let Err(e) = marked {
        tracing::debug!("Could not mark a torrent file sparse: {e}");
    }
}

#[cfg(not(windows))]
fn mark_sparse(_file: &File) {}
