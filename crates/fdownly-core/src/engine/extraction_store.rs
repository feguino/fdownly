//! SQLite storage for extraction tasks and the extraction policy (design.md §11).
//!
//! Passwords are never stored here: they live only in session memory.

use super::DownloadDatabase;
use crate::error::FDownlyError;
use chrono::{DateTime, Utc};
use fdownly_types::{ArchiveFormat, ConflictPolicy, ExtractionPolicy, ExtractionStatus, ExtractionTask};
use sqlx::{Row, SqlitePool};
use std::path::PathBuf;
use uuid::Uuid;

pub(crate) async fn create_extraction_tables(pool: &SqlitePool) -> Result<(), FDownlyError> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS extraction_tasks (
            id TEXT PRIMARY KEY,
            archive_key TEXT NOT NULL,
            name TEXT NOT NULL,
            format TEXT NOT NULL,
            package_id TEXT,
            part_paths TEXT NOT NULL,
            destination TEXT NOT NULL,
            conflict_policy TEXT NOT NULL,
            status TEXT NOT NULL,
            total_bytes INTEGER,
            extracted_bytes INTEGER NOT NULL DEFAULT 0,
            total_entries INTEGER,
            extracted_entries INTEGER NOT NULL DEFAULT 0,
            skipped_entries INTEGER NOT NULL DEFAULT 0,
            error TEXT,
            created_at TEXT NOT NULL,
            started_at TEXT,
            finished_at TEXT
        )
        "#,
    )
    .execute(pool)
    .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_extraction_tasks_key ON extraction_tasks(archive_key)")
        .execute(pool)
        .await?;
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS extraction_policy (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL)",
    )
    .execute(pool)
    .await?;
    Ok(())
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, FDownlyError> {
    serde_json::to_string(v).map_err(|e| FDownlyError::Serialization(e.to_string()))
}

/// Serialize a unit enum to its serde string (e.g. `ConflictPolicy::Rename` → "rename").
fn enum_str<T: serde::Serialize>(v: &T) -> Result<String, FDownlyError> {
    Ok(to_json(v)?.trim_matches('"').to_string())
}

fn parse_enum<T: serde::de::DeserializeOwned>(s: &str) -> Option<T> {
    serde_json::from_str(&format!("\"{s}\"")).ok()
}

fn parse_time(s: Option<String>) -> Option<DateTime<Utc>> {
    s.and_then(|s| DateTime::parse_from_rfc3339(&s).ok()).map(|t| t.with_timezone(&Utc))
}

impl DownloadDatabase {
    pub async fn load_extraction_tasks(&self) -> Result<Vec<ExtractionTask>, FDownlyError> {
        let rows = sqlx::query("SELECT * FROM extraction_tasks ORDER BY created_at")
            .fetch_all(self.pool())
            .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let Ok(id) = Uuid::parse_str(row.get::<String, _>("id").as_str()) else {
                continue;
            };
            let Some(format) = parse_enum::<ArchiveFormat>(row.get::<String, _>("format").as_str()) else {
                continue;
            };
            let part_paths: Vec<PathBuf> =
                serde_json::from_str(row.get::<String, _>("part_paths").as_str()).unwrap_or_default();
            out.push(ExtractionTask {
                id,
                archive_key: row.get("archive_key"),
                name: row.get("name"),
                format,
                package_id: row
                    .get::<Option<String>, _>("package_id")
                    .and_then(|s| Uuid::parse_str(&s).ok()),
                part_paths,
                destination: PathBuf::from(row.get::<String, _>("destination")),
                conflict_policy: parse_enum(row.get::<String, _>("conflict_policy").as_str())
                    .unwrap_or(ConflictPolicy::Rename),
                status: ExtractionStatus::parse(row.get::<String, _>("status").as_str()),
                total_bytes: row.get::<Option<i64>, _>("total_bytes").map(|v| v as u64),
                extracted_bytes: row.get::<i64, _>("extracted_bytes") as u64,
                total_entries: row.get::<Option<i64>, _>("total_entries").map(|v| v as u64),
                extracted_entries: row.get::<i64, _>("extracted_entries") as u64,
                skipped_entries: row.get::<i64, _>("skipped_entries") as u64,
                error: row.get("error"),
                created_at: parse_time(Some(row.get("created_at"))).unwrap_or_else(Utc::now),
                started_at: parse_time(row.get("started_at")),
                finished_at: parse_time(row.get("finished_at")),
            });
        }
        Ok(out)
    }

    pub async fn upsert_extraction_task(&self, t: &ExtractionTask) -> Result<(), FDownlyError> {
        sqlx::query(
            r#"
            INSERT INTO extraction_tasks (
                id, archive_key, name, format, package_id, part_paths, destination, conflict_policy,
                status, total_bytes, extracted_bytes, total_entries, extracted_entries, skipped_entries,
                error, created_at, started_at, finished_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                part_paths = excluded.part_paths,
                destination = excluded.destination,
                conflict_policy = excluded.conflict_policy,
                status = excluded.status,
                total_bytes = excluded.total_bytes,
                extracted_bytes = excluded.extracted_bytes,
                total_entries = excluded.total_entries,
                extracted_entries = excluded.extracted_entries,
                skipped_entries = excluded.skipped_entries,
                error = excluded.error,
                started_at = excluded.started_at,
                finished_at = excluded.finished_at
            "#,
        )
        .bind(t.id.to_string())
        .bind(&t.archive_key)
        .bind(&t.name)
        .bind(enum_str(&t.format)?)
        .bind(t.package_id.map(|id| id.to_string()))
        .bind(to_json(&t.part_paths)?)
        .bind(t.destination.to_string_lossy().to_string())
        .bind(enum_str(&t.conflict_policy)?)
        .bind(t.status.as_str())
        .bind(t.total_bytes.map(|v| v as i64))
        .bind(t.extracted_bytes as i64)
        .bind(t.total_entries.map(|v| v as i64))
        .bind(t.extracted_entries as i64)
        .bind(t.skipped_entries as i64)
        .bind(&t.error)
        .bind(t.created_at.to_rfc3339())
        .bind(t.started_at.map(|t| t.to_rfc3339()))
        .bind(t.finished_at.map(|t| t.to_rfc3339()))
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn delete_extraction_tasks(&self, ids: &[Uuid]) -> Result<(), FDownlyError> {
        let mut tx = self.pool().begin().await?;
        for id in ids {
            sqlx::query("DELETE FROM extraction_tasks WHERE id = ?")
                .bind(id.to_string())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn load_extraction_policy(&self) -> Result<ExtractionPolicy, FDownlyError> {
        let row = sqlx::query("SELECT json FROM extraction_policy WHERE id = 1")
            .fetch_optional(self.pool())
            .await?;
        Ok(row
            .and_then(|r| serde_json::from_str(r.get::<String, _>("json").as_str()).ok())
            .unwrap_or_default())
    }

    pub async fn save_extraction_policy(&self, policy: &ExtractionPolicy) -> Result<(), FDownlyError> {
        sqlx::query(
            "INSERT INTO extraction_policy (id, json) VALUES (1, ?) \
             ON CONFLICT(id) DO UPDATE SET json = excluded.json",
        )
        .bind(to_json(policy)?)
        .execute(self.pool())
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn temp_db() -> (DownloadDatabase, PathBuf) {
        let dir = std::env::temp_dir().join(format!("fdownly-extract-store-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = DownloadDatabase::new(dir.join("test.db")).await.unwrap();
        (db, dir)
    }

    #[tokio::test]
    async fn task_and_policy_roundtrip() {
        let (db, dir) = temp_db().await;
        let mut task = ExtractionTask {
            id: Uuid::new_v4(),
            archive_key: "k".into(),
            name: "movie.7z".into(),
            format: ArchiveFormat::SevenZip,
            package_id: None,
            part_paths: vec![PathBuf::from("/a/movie.7z.001"), PathBuf::from("/a/movie.7z.002")],
            destination: PathBuf::from("/a/movie"),
            conflict_policy: ConflictPolicy::Skip,
            status: ExtractionStatus::Queued,
            total_bytes: None,
            extracted_bytes: 0,
            total_entries: None,
            extracted_entries: 0,
            skipped_entries: 0,
            error: None,
            created_at: Utc::now(),
            started_at: None,
            finished_at: None,
        };
        db.upsert_extraction_task(&task).await.unwrap();
        task.status = ExtractionStatus::NeedsPassword;
        task.error = Some("Password required".into());
        db.upsert_extraction_task(&task).await.unwrap();

        let loaded = db.load_extraction_tasks().await.unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].format, ArchiveFormat::SevenZip);
        assert_eq!(loaded[0].status, ExtractionStatus::NeedsPassword);
        assert_eq!(loaded[0].conflict_policy, ConflictPolicy::Skip);
        assert_eq!(loaded[0].part_paths.len(), 2);

        assert!(!db.load_extraction_policy().await.unwrap().auto_extract);
        let policy = ExtractionPolicy { auto_extract: true, ..Default::default() };
        db.save_extraction_policy(&policy).await.unwrap();
        assert!(db.load_extraction_policy().await.unwrap().auto_extract);

        db.delete_extraction_tasks(&[task.id]).await.unwrap();
        assert!(db.load_extraction_tasks().await.unwrap().is_empty());
        drop(db);
        let _ = std::fs::remove_dir_all(dir);
    }
}
