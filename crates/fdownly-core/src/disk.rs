//! Free-space lookup for the status bar (design.md §14).

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct DiskSpace {
    /// The existing folder that was measured (the path itself or its nearest existing ancestor).
    pub path: PathBuf,
    pub available: u64,
    pub total: u64,
}

/// Free/total bytes for the volume holding `path`. A destination that does
/// not exist yet is measured at its nearest existing ancestor. `None` when
/// nothing on the path exists or the platform call fails.
pub fn disk_space(path: &Path) -> Option<DiskSpace> {
    let existing = path.ancestors().find(|p| !p.as_os_str().is_empty() && p.exists())?;
    Some(DiskSpace {
        path: existing.to_path_buf(),
        available: fs2::available_space(existing).ok()?,
        total: fs2::total_space(existing).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_nearest_existing_ancestor() {
        let base = std::env::temp_dir();
        let missing = base.join("fdownly-no-such-dir").join("nested");
        let space = disk_space(&missing).expect("temp dir volume");
        assert_eq!(space.path, base);
        assert!(space.total >= space.available);
    }
}
