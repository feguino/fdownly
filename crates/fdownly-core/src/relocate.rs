//! Rename a download or move it to another folder, keeping it in the list.
//!
//! What is on disk depends on the download:
//! - a regular download: `destination/filename`;
//! - a multi-file torrent: the folder `destination/filename` (librqbit writes
//!   the files inside it), so renaming it renames the folder;
//! - a single-file torrent: `destination/<the file's path in the torrent>`,
//!   or the name the user gave it (`TorrentInfo::file_name`), which
//!   [`crate::torrent_storage`] makes librqbit use.
//!
//! A torrent in the session leaves it while its files move and comes back at
//! the new place ([`crate::FDownlyCore::relocate`]), so it keeps sharing.

use std::io;
use std::path::Path;

use fdownly_types::Download;

use crate::FDownlyError;

/// A single-file torrent's file: its index and its path in the torrent.
pub(crate) fn single_file_torrent(download: &Download) -> Option<(usize, &str)> {
    let torrent = download.torrent.as_ref()?;
    match torrent.files.as_slice() {
        [only] if !only.path.contains('/') => Some((only.index, &only.path)),
        _ => None,
    }
}

/// A single-file torrent whose file the user renamed: its index and the
/// name on disk, for [`crate::torrent_storage`].
pub(crate) fn renamed_single_file(download: &Download) -> Option<(usize, &str)> {
    let (index, _) = single_file_torrent(download)?;
    let name = download.torrent.as_ref()?.file_name.as_deref()?;
    Some((index, name))
}

/// The name of the file or folder in `destination` that holds the download.
pub(crate) fn name_on_disk(download: &Download) -> &str {
    if let Some((_, name)) = renamed_single_file(download) {
        return name;
    }
    single_file_torrent(download).map(|(_, path)| path).unwrap_or(&download.filename)
}

/// A new name as typed, checked: one path component that files can have.
pub fn checked_name(raw: &str) -> Result<String, FDownlyError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(FDownlyError::InvalidOperation("Enter a name".into()));
    }
    match crate::filename::sanitize_filename(name) {
        Some(clean) if clean == name => Ok(clean),
        _ => Err(FDownlyError::InvalidOperation(
            "A name cannot contain \\ / : * ? \" < > |, end with a dot or a space, or be a reserved name".into(),
        )),
    }
}

/// Whether two paths name the same file, as a rename that only changes the
/// letter case does on Windows and macOS.
pub(crate) fn same_entry(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Move a file or folder. Across drives it is copied, then the source is
/// removed; a copy that fails is taken away again and the source is kept.
pub(crate) fn move_path(source: &Path, target: &Path) -> io::Result<()> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::rename(source, target) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            if let Err(e) = copy_tree(source, target) {
                let _ = remove_tree(target);
                return Err(e);
            }
            if let Err(e) = remove_tree(source) {
                // The copy is complete; only the old one is left behind.
                tracing::warn!("Moved {:?} but could not remove the original: {}", source, e);
            }
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn copy_tree(source: &Path, target: &Path) -> io::Result<()> {
    if source.is_dir() {
        std::fs::create_dir(target)?;
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            copy_tree(&entry.path(), &target.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(source, target).map(|_| ())
    }
}

fn remove_tree(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdownly_types::{TorrentFile, TorrentInfo};
    use std::path::PathBuf;
    use uuid::Uuid;

    fn torrent(paths: &[&str]) -> Download {
        let mut d = Download::new("magnet:?xt=urn:btih:x".into(), PathBuf::from("dl"), Uuid::new_v4());
        d.filename = "Name".into();
        d.torrent = Some(TorrentInfo {
            info_hash: "a".repeat(40),
            name: "Name".into(),
            files: paths
                .iter()
                .enumerate()
                .map(|(index, p)| TorrentFile { index, path: p.to_string(), size: 1, selected: true, downloaded: 0 })
                .collect(),
            uploaded: 0,
            seeding: false,
            share_queued: false,
            peers: 0,
            upload_speed: 0,
            file_name: None,
        });
        d
    }

    #[test]
    fn names_on_disk() {
        assert_eq!(name_on_disk(&torrent(&["movie.mkv"])), "movie.mkv");
        let mut renamed = torrent(&["movie.mkv"]);
        renamed.torrent.as_mut().unwrap().file_name = Some("Holiday.mkv".into());
        assert_eq!(name_on_disk(&renamed), "Holiday.mkv");
        assert_eq!(renamed_single_file(&renamed), Some((0, "Holiday.mkv")));
        assert_eq!(name_on_disk(&torrent(&["a.txt", "b.txt"])), "Name");
        assert_eq!(name_on_disk(&torrent(&["sub/a.txt"])), "Name");
        let mut plain = torrent(&[]);
        plain.torrent = None;
        plain.filename = "file.zip".into();
        assert_eq!(name_on_disk(&plain), "file.zip");
    }

    #[test]
    fn checks_names() {
        assert_eq!(checked_name("  report final.pdf ").unwrap(), "report final.pdf");
        for bad in ["", "   ", "a/b", "a\\b", "a:b", "what?", "..", "name."] {
            assert!(checked_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn moves_folders_and_files() {
        let root = std::env::temp_dir().join(format!("fdownly-relocate-{}", Uuid::new_v4()));
        let folder = root.join("a").join("Album");
        std::fs::create_dir_all(folder.join("disc 1")).unwrap();
        std::fs::write(folder.join("disc 1").join("01.flac"), b"x").unwrap();
        let moved = root.join("b").join("Album renamed");
        move_path(&folder, &moved).unwrap();
        assert!(!folder.exists());
        assert_eq!(std::fs::read(moved.join("disc 1").join("01.flac")).unwrap(), b"x");

        let file = root.join("one.bin");
        std::fs::write(&file, b"y").unwrap();
        let target = root.join("c").join("two.bin");
        move_path(&file, &target).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"y");

        // Copying across drives, as the fallback does.
        let copy = root.join("copy");
        copy_tree(&moved, &copy).unwrap();
        assert_eq!(std::fs::read(copy.join("disc 1").join("01.flac")).unwrap(), b"x");
        let _ = std::fs::remove_dir_all(&root);
    }
}
