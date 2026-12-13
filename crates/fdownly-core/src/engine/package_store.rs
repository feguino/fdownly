//! SQLite storage for packages (design.md §8).
//!
//! Membership lives in `package_members`, not on the `downloads` row, so the
//! engine's frequent `upsert_download` calls (with possibly stale in-memory
//! copies) can never clobber it.

use super::DownloadDatabase;
use crate::error::FDownlyError;
use chrono::{DateTime, Utc};
use fdownly_types::Package;
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use std::path::PathBuf;
use uuid::Uuid;

pub(crate) async fn create_package_tables(pool: &SqlitePool) -> Result<(), FDownlyError> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS packages (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            parent_path TEXT,
            create_subfolder INTEGER NOT NULL DEFAULT 1,
            folder_name TEXT NOT NULL,
            default_queue_id TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS package_members (
            download_id TEXT PRIMARY KEY REFERENCES downloads(id) ON DELETE CASCADE,
            package_id TEXT NOT NULL REFERENCES packages(id) ON DELETE CASCADE,
            position INTEGER NOT NULL DEFAULT 0
        );

        CREATE INDEX IF NOT EXISTS idx_package_members_package ON package_members(package_id);
        "#,
    )
    .execute(pool)
    .await?;
    Ok(())
}

fn parse_uuid(s: &str) -> Result<Uuid, FDownlyError> {
    Uuid::parse_str(s).map_err(|e| FDownlyError::Unknown(e.to_string()))
}

fn parse_time(s: &str) -> Result<DateTime<Utc>, FDownlyError> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|e| FDownlyError::Unknown(e.to_string()))
}

impl DownloadDatabase {
    /// Load all packages with their member ids (in member order).
    pub async fn load_packages(&self) -> Result<Vec<Package>, FDownlyError> {
        let rows = sqlx::query("SELECT * FROM packages ORDER BY created_at ASC")
            .fetch_all(self.pool())
            .await?;
        // Inner join drops members whose download row no longer exists.
        let member_rows = sqlx::query(
            "SELECT m.download_id, m.package_id FROM package_members m \
             JOIN downloads d ON d.id = m.download_id \
             ORDER BY m.package_id, m.position, d.created_at",
        )
        .fetch_all(self.pool())
        .await?;

        let mut members: HashMap<String, Vec<Uuid>> = HashMap::new();
        for row in member_rows {
            let pkg: String = row.get("package_id");
            members
                .entry(pkg)
                .or_default()
                .push(parse_uuid(row.get::<String, _>("download_id").as_str())?);
        }

        rows.into_iter()
            .map(|row| {
                let id: String = row.get("id");
                Ok(Package {
                    id: parse_uuid(&id)?,
                    name: row.get("name"),
                    parent_path: row.get::<Option<String>, _>("parent_path").map(PathBuf::from),
                    create_subfolder: row.get::<i64, _>("create_subfolder") != 0,
                    folder_name: row.get("folder_name"),
                    default_queue_id: row
                        .get::<Option<String>, _>("default_queue_id")
                        .and_then(|s| Uuid::parse_str(&s).ok()),
                    created_at: parse_time(row.get::<String, _>("created_at").as_str())?,
                    updated_at: parse_time(row.get::<String, _>("updated_at").as_str())?,
                    member_ids: members.remove(&id).unwrap_or_default(),
                })
            })
            .collect()
    }

    /// Insert or update a package's own fields (not its membership).
    pub async fn upsert_package(&self, package: &Package) -> Result<(), FDownlyError> {
        sqlx::query(
            r#"
            INSERT INTO packages (id, name, parent_path, create_subfolder, folder_name,
                                  default_queue_id, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                parent_path = excluded.parent_path,
                create_subfolder = excluded.create_subfolder,
                folder_name = excluded.folder_name,
                default_queue_id = excluded.default_queue_id,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(package.id.to_string())
        .bind(&package.name)
        .bind(package.parent_path.as_ref().map(|p| p.to_string_lossy().to_string()))
        .bind(package.create_subfolder as i64)
        .bind(&package.folder_name)
        .bind(package.default_queue_id.map(|id| id.to_string()))
        .bind(package.created_at.to_rfc3339())
        .bind(package.updated_at.to_rfc3339())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Delete a package. Its downloads become standalone; no files are touched.
    pub async fn delete_package(&self, id: Uuid) -> Result<(), FDownlyError> {
        let mut tx = self.pool().begin().await?;
        sqlx::query("DELETE FROM package_members WHERE package_id = ?")
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM packages WHERE id = ?")
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Assign downloads to `package_id` (appended in the given order), or make
    /// them standalone when `None`. Atomic: either every id moves or none do.
    pub async fn set_package_membership(
        &self,
        download_ids: &[Uuid],
        package_id: Option<Uuid>,
    ) -> Result<(), FDownlyError> {
        let mut tx = self.pool().begin().await?;

        let mut next_position: i64 = match package_id {
            Some(pkg) => sqlx::query(
                "SELECT COALESCE(MAX(position), -1) + 1 AS next FROM package_members WHERE package_id = ?",
            )
            .bind(pkg.to_string())
            .fetch_one(&mut *tx)
            .await?
            .get("next"),
            None => 0,
        };

        for id in download_ids {
            sqlx::query("DELETE FROM package_members WHERE download_id = ?")
                .bind(id.to_string())
                .execute(&mut *tx)
                .await?;
            if let Some(pkg) = package_id {
                sqlx::query(
                    "INSERT INTO package_members (download_id, package_id, position) VALUES (?, ?, ?)",
                )
                .bind(id.to_string())
                .bind(pkg.to_string())
                .bind(next_position)
                .execute(&mut *tx)
                .await?;
                next_position += 1;
            }
        }

        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdownly_types::Download;

    async fn temp_db() -> (DownloadDatabase, PathBuf) {
        let path = std::env::temp_dir().join(format!("fdownly-pkg-test-{}.db", Uuid::new_v4()));
        (DownloadDatabase::new(&path).await.unwrap(), path)
    }

    fn package(name: &str) -> Package {
        let now = Utc::now();
        Package {
            id: Uuid::new_v4(),
            name: name.into(),
            parent_path: None,
            create_subfolder: true,
            folder_name: name.into(),
            default_queue_id: None,
            created_at: now,
            updated_at: now,
            member_ids: vec![],
        }
    }

    async fn add_download(db: &DownloadDatabase) -> Uuid {
        let d = Download::new("https://example.com/f.bin".into(), PathBuf::from("/tmp"), Uuid::nil());
        db.upsert_download(&d).await.unwrap();
        d.id
    }

    #[tokio::test]
    async fn membership_roundtrip_and_survives_download_upsert() {
        let (db, path) = temp_db().await;
        let pkg = package("Pkg");
        db.upsert_package(&pkg).await.unwrap();
        let a = add_download(&db).await;
        let b = add_download(&db).await;

        db.set_package_membership(&[b, a], Some(pkg.id)).await.unwrap();
        let loaded = db.load_packages().await.unwrap();
        assert_eq!(loaded[0].member_ids, vec![b, a]);

        // Engine-style upsert of a download must not drop membership.
        let d = db.load_download(a).await.unwrap().unwrap();
        db.upsert_download(&d).await.unwrap();
        assert_eq!(db.load_packages().await.unwrap()[0].member_ids.len(), 2);

        // Remove one from the package; deleting the other download drops it too.
        db.set_package_membership(&[a], None).await.unwrap();
        db.delete_download(b).await.unwrap();
        assert!(db.load_packages().await.unwrap()[0].member_ids.is_empty());

        let _ = std::fs::remove_file(path);
    }

    #[tokio::test]
    async fn moving_between_packages_and_deleting_package_keeps_downloads() {
        let (db, path) = temp_db().await;
        let p1 = package("One");
        let p2 = package("Two");
        db.upsert_package(&p1).await.unwrap();
        db.upsert_package(&p2).await.unwrap();
        let a = add_download(&db).await;

        db.set_package_membership(&[a], Some(p1.id)).await.unwrap();
        db.set_package_membership(&[a], Some(p2.id)).await.unwrap();
        let loaded = db.load_packages().await.unwrap();
        let find = |id: Uuid| loaded.iter().find(|p| p.id == id).unwrap().member_ids.clone();
        assert!(find(p1.id).is_empty());
        assert_eq!(find(p2.id), vec![a]);

        db.delete_package(p2.id).await.unwrap();
        assert_eq!(db.load_packages().await.unwrap().len(), 1);
        assert!(db.load_download(a).await.unwrap().is_some());

        let _ = std::fs::remove_file(path);
    }
}
