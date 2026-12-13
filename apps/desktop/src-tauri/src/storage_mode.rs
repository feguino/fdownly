use std::{io, path::PathBuf};

/// A marker next to the Windows executable opts in to a separate profile.
/// Failure to access the marker or data directory must never select the installed profile.
pub fn portable_data_dir() -> io::Result<Option<PathBuf>> {
    #[cfg(target_os = "windows")]
    {
        let exe = std::env::current_exe()?;
        let folder = exe
            .parent()
            .ok_or_else(|| io::Error::other("No executable directory"))?;
        let marker = folder.join("portable.flag");
        match marker.metadata() {
            Ok(metadata) if metadata.is_file() => {
                let data = folder.join("data");
                std::fs::create_dir_all(&data)?;
                Ok(Some(data))
            }
            Ok(_) => Err(io::Error::other("portable.flag must be a file")),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }
    #[cfg(not(target_os = "windows"))]
    Ok(None)
}
