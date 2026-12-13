//! SQLite storage for download mirrors (docs/multi-mirror.md §4).
//!
//! Additive: a `download_mirrors` table plus `downloads.mirror_strategy` and
//! `downloads.active_source`, which `upsert_download` never writes.

use super::DownloadDatabase;
use crate::error::FDownlyError;
use chrono::{DateTime, Utc};
use fdownly_types::{DownloadMirror, MirrorSet, MirrorStrategy, MirrorValidation};
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

pub(crate) async fn create_mirror_tables(pool: &SqlitePool) -> Result<(), FDownlyError> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS download_mirrors (
            id TEXT PRIMARY KEY,
            download_id TEXT NOT NULL,
            url TEXT NOT NULL,
            enabled INTEGER NOT NULL DEFAULT 1,
            priority INTEGER NOT NULL DEFAULT 0,
            max_connections INTEGER,
            validation TEXT NOT NULL DEFAULT 'pending',
            size INTEGER,
            last_error TEXT,
            checked_at TEXT,
            created_at TEXT NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_download_mirrors_download ON download_mirrors(download_id)")
        .execute(pool)
        .await?;
    for column in ["mirror_strategy", "active_source"] {
        sqlx::query(sqlx::AssertSqlSafe(format!("ALTER TABLE downloads ADD COLUMN {column} TEXT")))
            .execute(pool)
            .await
            .ok(); // already there
    }
    Ok(())
}

fn validation_str(v: MirrorValidation) -> &'static str {
    match v {
        MirrorValidation::Pending => "pending",
        MirrorValidation::Compatible => "compatible",
        MirrorValidation::NoRanges => "no_ranges",
        MirrorValidation::Incompatible => "incompatible",
        MirrorValidation::Failed => "failed",
        MirrorValidation::Unreachable => "unreachable",
    }
}

fn parse_validation(s: &str) -> MirrorValidation {
    match s {
        "compatible" => MirrorValidation::Compatible,
        "no_ranges" => MirrorValidation::NoRanges,
        "incompatible" => MirrorValidation::Incompatible,
        "failed" => MirrorValidation::Failed,
        "unreachable" => MirrorValidation::Unreachable,
        _ => MirrorValidation::Pending,
    }
}

fn parse_time(s: Option<String>) -> Option<DateTime<Utc>> {
    s.and_then(|s| DateTime::parse_from_rfc3339(&s).ok()).map(|t| t.with_timezone(&Utc))
}

fn row_to_mirror(row: &sqlx::sqlite::SqliteRow) -> Option<DownloadMirror> {
    Some(DownloadMirror {
        id: Uuid::parse_str(row.get::<String, _>("id").as_str()).ok()?,
        download_id: Uuid::parse_str(row.get::<String, _>("download_id").as_str()).ok()?,
        url: row.get("url"),
        enabled: row.get::<i64, _>("enabled") != 0,
        priority: row.get::<i64, _>("priority") as i32,
        max_connections: row.get::<Option<i64>, _>("max_connections").map(|n| n as u32),
        validation: parse_validation(row.get::<String, _>("validation").as_str()),
        size: row.get::<Option<i64>, _>("size").map(|n| n as u64),
        last_error: row.get("last_error"),
        checked_at: parse_time(row.get("checked_at")),
        created_at: parse_time(row.get("created_at")).unwrap_or_else(Utc::now),
    })
}

impl DownloadDatabase {
    /// A download's mirrors (by priority, then age), strategy and active source.
    pub async fn load_mirror_set(&self, download_id: Uuid) -> Result<MirrorSet, FDownlyError> {
        let rows = sqlx::query("SELECT * FROM download_mirrors WHERE download_id = ? ORDER BY priority, created_at")
            .bind(download_id.to_string())
            .fetch_all(self.pool())
            .await?;
        let mirrors = rows.iter().filter_map(row_to_mirror).collect();
        let row: Option<(Option<String>, Option<String>)> =
            sqlx::query_as("SELECT mirror_strategy, active_source FROM downloads WHERE id = ?")
                .bind(download_id.to_string())
                .fetch_optional(self.pool())
                .await?;
        let (strategy, active) = row.unwrap_or((None, None));
        Ok(MirrorSet {
            strategy: match strategy.as_deref() {
                Some("failover") => MirrorStrategy::Failover,
                _ => MirrorStrategy::Adaptive,
            },
            mirrors,
            active_source: active.and_then(|s| Uuid::parse_str(&s).ok()),
        })
    }

    pub async fn load_mirror(&self, mirror_id: Uuid) -> Result<Option<DownloadMirror>, FDownlyError> {
        let row = sqlx::query("SELECT * FROM download_mirrors WHERE id = ?")
            .bind(mirror_id.to_string())
            .fetch_optional(self.pool())
            .await?;
        Ok(row.as_ref().and_then(row_to_mirror))
    }

    /// Insert or replace a mirror.
    pub async fn save_mirror(&self, m: &DownloadMirror) -> Result<(), FDownlyError> {
        sqlx::query(
            r#"
            INSERT INTO download_mirrors
                (id, download_id, url, enabled, priority, max_connections, validation, size, last_error, checked_at, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                url = excluded.url, enabled = excluded.enabled, priority = excluded.priority,
                max_connections = excluded.max_connections, validation = excluded.validation,
                size = excluded.size, last_error = excluded.last_error, checked_at = excluded.checked_at
            "#,
        )
        .bind(m.id.to_string())
        .bind(m.download_id.to_string())
        .bind(&m.url)
        .bind(m.enabled as i64)
        .bind(m.priority as i64)
        .bind(m.max_connections.map(|n| n as i64))
        .bind(validation_str(m.validation))
        .bind(m.size.map(|n| n as i64))
        .bind(&m.last_error)
        .bind(m.checked_at.map(|t| t.to_rfc3339()))
        .bind(m.created_at.to_rfc3339())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Record a test result without touching the user's edits.
    pub async fn set_mirror_validation(
        &self,
        mirror_id: Uuid,
        validation: MirrorValidation,
        size: Option<u64>,
        error: Option<&str>,
    ) -> Result<(), FDownlyError> {
        sqlx::query("UPDATE download_mirrors SET validation = ?, size = ?, last_error = ?, checked_at = ? WHERE id = ?")
            .bind(validation_str(validation))
            .bind(size.map(|n| n as i64))
            .bind(error)
            .bind(Utc::now().to_rfc3339())
            .bind(mirror_id.to_string())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn delete_mirror(&self, mirror_id: Uuid) -> Result<(), FDownlyError> {
        sqlx::query("DELETE FROM download_mirrors WHERE id = ?")
            .bind(mirror_id.to_string())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn delete_mirrors_of(&self, download_id: Uuid) -> Result<(), FDownlyError> {
        sqlx::query("DELETE FROM download_mirrors WHERE download_id = ?")
            .bind(download_id.to_string())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn set_mirror_strategy(&self, download_id: Uuid, strategy: MirrorStrategy) -> Result<(), FDownlyError> {
        let value = match strategy {
            MirrorStrategy::Adaptive => "adaptive",
            MirrorStrategy::Failover => "failover",
        };
        sqlx::query("UPDATE downloads SET mirror_strategy = ? WHERE id = ?")
            .bind(value)
            .bind(download_id.to_string())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// The mirror an unverified download switched to (`None` = primary URL).
    pub async fn set_active_source(&self, download_id: Uuid, mirror_id: Option<Uuid>) -> Result<(), FDownlyError> {
        sqlx::query("UPDATE downloads SET active_source = ? WHERE id = ?")
            .bind(mirror_id.map(|m| m.to_string()))
            .bind(download_id.to_string())
            .execute(self.pool())
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdownly_types::Download;

    #[tokio::test]
    async fn mirrors_roundtrip_and_survive_upserts() {
        let dir = std::env::temp_dir().join(format!("fdownly-mirrors-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = DownloadDatabase::new(dir.join("db.sqlite")).await.unwrap();
        let d = Download::new("https://a.example/f.iso".into(), dir.clone(), Uuid::new_v4());
        db.upsert_download(&d).await.unwrap();
        let m = DownloadMirror {
            id: Uuid::new_v4(),
            download_id: d.id,
            url: "https://b.example/f.iso".into(),
            enabled: true,
            priority: 1,
            max_connections: Some(3),
            validation: MirrorValidation::Pending,
            size: None,
            last_error: None,
            checked_at: None,
            created_at: Utc::now(),
        };
        db.save_mirror(&m).await.unwrap();
        db.set_mirror_validation(m.id, MirrorValidation::Compatible, Some(42), None).await.unwrap();
        db.set_mirror_strategy(d.id, MirrorStrategy::Failover).await.unwrap();
        db.set_active_source(d.id, Some(m.id)).await.unwrap();
        db.upsert_download(&d).await.unwrap(); // engine upsert must not reset them

        let set = db.load_mirror_set(d.id).await.unwrap();
        assert_eq!(set.strategy, MirrorStrategy::Failover);
        assert_eq!(set.active_source, Some(m.id));
        assert_eq!(set.mirrors.len(), 1);
        let got = &set.mirrors[0];
        assert_eq!((got.validation, got.size, got.max_connections), (MirrorValidation::Compatible, Some(42), Some(3)));
        assert!(got.checked_at.is_some());

        db.delete_download(d.id).await.unwrap();
        assert!(db.load_mirror_set(d.id).await.unwrap().mirrors.is_empty());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
