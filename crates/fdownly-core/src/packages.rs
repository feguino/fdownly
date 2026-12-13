//! Package operations (design.md §8). Membership is logical: nothing here moves files.

use crate::filename::sanitize_filename;
use crate::{FDownlyCore, FDownlyError};
use chrono::Utc;
use fdownly_types::{Package, PackageOptions};
use std::path::{Path, PathBuf};
use uuid::Uuid;

const MAX_NAME_LEN: usize = 200;

/// Turn a display name into a safe single folder component.
/// Separators are replaced (not used as a split point) so "a/b" stays recognisable.
pub fn sanitize_folder_name(raw: &str) -> Option<String> {
    let flattened: String = raw.chars().map(|c| if c == '/' || c == '\\' { '_' } else { c }).collect();
    sanitize_filename(&flattened)
}

/// Effective folder for new members of `package`. Appends the subfolder exactly once.
pub fn resolve_package_folder(package: &Package, default_download_path: &Path) -> PathBuf {
    let parent = package
        .parent_path
        .clone()
        .unwrap_or_else(|| default_download_path.to_path_buf());
    if package.create_subfolder {
        parent.join(&package.folder_name)
    } else {
        parent
    }
}

fn validate_name(name: &str) -> Result<String, FDownlyError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(FDownlyError::InvalidOperation("Package name cannot be empty".into()));
    }
    if trimmed.chars().count() > MAX_NAME_LEN {
        return Err(FDownlyError::InvalidOperation(format!(
            "Package name is longer than {MAX_NAME_LEN} characters"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_folder(raw: &str) -> Result<String, FDownlyError> {
    sanitize_folder_name(raw)
        .ok_or_else(|| FDownlyError::InvalidOperation("Folder name is not valid".into()))
}

fn validate_parent(path: Option<PathBuf>) -> Result<Option<PathBuf>, FDownlyError> {
    match path {
        Some(p) if p.as_os_str().is_empty() => Ok(None),
        Some(p) if !p.is_absolute() => Err(FDownlyError::InvalidOperation(
            "Download path must be an absolute folder".into(),
        )),
        other => Ok(other),
    }
}

impl FDownlyCore {
    pub async fn get_packages(&self) -> Result<Vec<Package>, FDownlyError> {
        self.download_manager.db().load_packages().await
    }

    async fn get_package(&self, id: Uuid) -> Result<Package, FDownlyError> {
        self.get_packages()
            .await?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or(FDownlyError::NotFound(id))
    }

    /// Create a package, optionally taking ownership of `member_ids`
    /// (removing them from any other package).
    pub async fn create_package(
        &self,
        options: PackageOptions,
        member_ids: Vec<Uuid>,
    ) -> Result<Package, FDownlyError> {
        let name = validate_name(options.name.as_deref().unwrap_or_default())?;
        let folder_name = validate_folder(options.folder_name.as_deref().unwrap_or(&name))?;
        let now = Utc::now();
        let package = Package {
            id: Uuid::new_v4(),
            name,
            parent_path: validate_parent(options.parent_path.flatten())?,
            create_subfolder: options.create_subfolder.unwrap_or(true),
            folder_name,
            default_queue_id: options.default_queue_id.flatten(),
            created_at: now,
            updated_at: now,
            member_ids: Vec::new(),
        };
        let db = self.download_manager.db();
        db.upsert_package(&package).await?;
        if !member_ids.is_empty() {
            db.set_package_membership(&member_ids, Some(package.id)).await?;
        }
        self.get_package(package.id).await
    }

    /// Edit package fields. Renaming never renames the folder on disk.
    pub async fn update_package(&self, id: Uuid, options: PackageOptions) -> Result<Package, FDownlyError> {
        let mut package = self.get_package(id).await?;
        if let Some(name) = options.name {
            package.name = validate_name(&name)?;
        }
        if let Some(folder) = options.folder_name {
            package.folder_name = validate_folder(&folder)?;
        }
        if let Some(parent) = options.parent_path {
            package.parent_path = validate_parent(parent)?;
        }
        if let Some(sub) = options.create_subfolder {
            package.create_subfolder = sub;
        }
        if let Some(queue) = options.default_queue_id {
            package.default_queue_id = queue;
        }
        package.updated_at = Utc::now();
        self.download_manager.db().upsert_package(&package).await?;
        self.get_package(id).await
    }

    /// Delete a package; members become standalone downloads.
    pub async fn delete_package(&self, id: Uuid) -> Result<(), FDownlyError> {
        self.download_manager.db().delete_package(id).await
    }

    /// Assign downloads to a package (`Some`) or make them standalone (`None`).
    pub async fn set_package_membership(
        &self,
        download_ids: Vec<Uuid>,
        package_id: Option<Uuid>,
    ) -> Result<Vec<Package>, FDownlyError> {
        if let Some(pkg) = package_id {
            self.get_package(pkg).await?;
        }
        self.download_manager
            .db()
            .set_package_membership(&download_ids, package_id)
            .await?;
        self.get_packages().await
    }

    /// Where a new download added to `package_id` should be saved.
    pub async fn package_destination(&self, package_id: Uuid) -> Result<PathBuf, FDownlyError> {
        let package = self.get_package(package_id).await?;
        let settings = self.get_settings().await;
        Ok(resolve_package_folder(&package, &settings.default_download_path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkg(parent: Option<&str>, sub: bool) -> Package {
        Package {
            id: Uuid::nil(),
            name: "Android development".into(),
            parent_path: parent.map(PathBuf::from),
            create_subfolder: sub,
            folder_name: "Android development".into(),
            default_queue_id: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            member_ids: vec![],
        }
    }

    #[test]
    fn resolves_subfolder_once_and_respects_toggle() {
        let default = Path::new("/home/u/Downloads");
        assert_eq!(
            resolve_package_folder(&pkg(Some("/data"), true), default),
            PathBuf::from("/data/Android development")
        );
        assert_eq!(resolve_package_folder(&pkg(Some("/data"), false), default), PathBuf::from("/data"));
        assert_eq!(
            resolve_package_folder(&pkg(None, true), default),
            PathBuf::from("/home/u/Downloads/Android development")
        );
    }

    #[test]
    fn folder_names_are_sanitized() {
        assert_eq!(sanitize_folder_name("a/b\\c").as_deref(), Some("a_b_c"));
        assert_eq!(sanitize_folder_name(".."), None);
        assert_eq!(sanitize_folder_name("CON").as_deref(), Some("_CON"));
        assert_eq!(sanitize_folder_name("  "), None);
        assert_eq!(sanitize_folder_name("name. ").as_deref(), Some("name"));
    }

    #[test]
    fn rejects_relative_parent_and_empty_name() {
        assert!(validate_parent(Some(PathBuf::from("relative/dir"))).is_err());
        assert_eq!(validate_parent(Some(PathBuf::new())).unwrap(), None);
        assert!(validate_name("   ").is_err());
    }
}
