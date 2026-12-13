//! SQLite storage for priority and manual order (design.md §9).
//!
//! Kept off the `downloads` row: active tasks re-save their own in-memory
//! `Download`, which would otherwise revert user changes.

use super::DownloadDatabase;
use crate::error::FDownlyError;
use fdownly_types::{DownloadScheduling, Priority};
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use uuid::Uuid;

pub(crate) async fn create_scheduling_tables(pool: &SqlitePool) -> Result<(), FDownlyError> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS download_scheduling (
            download_id TEXT PRIMARY KEY REFERENCES downloads(id) ON DELETE CASCADE,
            priority INTEGER NOT NULL DEFAULT 0,
            rank INTEGER
        )
        "#,
    )
    .execute(pool)
    .await?;
    Ok(())
}

impl DownloadDatabase {
    /// Scheduling metadata for every download that has any (others are Normal / unranked).
    pub async fn load_scheduling(&self) -> Result<HashMap<Uuid, DownloadScheduling>, FDownlyError> {
        let rows = sqlx::query(
            "SELECT s.download_id, s.priority, s.rank FROM download_scheduling s \
             JOIN downloads d ON d.id = s.download_id",
        )
        .fetch_all(self.pool())
        .await?;
        let mut out = HashMap::with_capacity(rows.len());
        for row in rows {
            let Ok(id) = Uuid::parse_str(row.get::<String, _>("download_id").as_str()) else {
                continue;
            };
            out.insert(
                id,
                DownloadScheduling {
                    download_id: id,
                    priority: Priority::from_i64(row.get("priority")),
                    rank: row.get("rank"),
                },
            );
        }
        Ok(out)
    }

    pub async fn set_priority(&self, ids: &[Uuid], priority: Priority) -> Result<(), FDownlyError> {
        let mut tx = self.pool().begin().await?;
        for id in ids {
            sqlx::query(
                "INSERT INTO download_scheduling (download_id, priority) VALUES (?, ?) \
                 ON CONFLICT(download_id) DO UPDATE SET priority = excluded.priority",
            )
            .bind(id.to_string())
            .bind(priority.as_i64())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Write ranks 0..n in the given order, atomically. Callers pass a whole queue
    /// so ranks stay unique and gap-free.
    pub async fn set_ranks(&self, ordered: &[Uuid]) -> Result<(), FDownlyError> {
        let mut tx = self.pool().begin().await?;
        for (rank, id) in ordered.iter().enumerate() {
            sqlx::query(
                "INSERT INTO download_scheduling (download_id, rank) VALUES (?, ?) \
                 ON CONFLICT(download_id) DO UPDATE SET rank = excluded.rank",
            )
            .bind(id.to_string())
            .bind(rank as i64)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Move downloads to another queue: the only path that changes `queue_id`.
    /// Their manual rank is cleared so they join the end of the new queue.
    pub async fn set_download_queue(&self, ids: &[Uuid], queue_id: Uuid) -> Result<(), FDownlyError> {
        let mut tx = self.pool().begin().await?;
        for id in ids {
            sqlx::query("UPDATE downloads SET queue_id = ? WHERE id = ?")
                .bind(queue_id.to_string())
                .bind(id.to_string())
                .execute(&mut *tx)
                .await?;
            sqlx::query("UPDATE download_scheduling SET rank = NULL WHERE download_id = ?")
                .bind(id.to_string())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdownly_types::Download;
    use std::path::PathBuf;

    #[tokio::test]
    async fn priority_rank_and_queue_survive_engine_upserts() {
        let path = std::env::temp_dir().join(format!("fdownly-sched-test-{}.db", Uuid::new_v4()));
        let db = DownloadDatabase::new(&path).await.unwrap();
        let mut a = Download::new("https://e.com/a".into(), PathBuf::from("/tmp"), Uuid::nil());
        let b = Download::new("https://e.com/b".into(), PathBuf::from("/tmp"), Uuid::nil());
        db.upsert_download(&a).await.unwrap();
        db.upsert_download(&b).await.unwrap();

        db.set_priority(&[a.id], Priority::High).await.unwrap();
        db.set_ranks(&[b.id, a.id]).await.unwrap();
        let s = db.load_scheduling().await.unwrap();
        assert_eq!(s[&a.id].priority, Priority::High);
        assert_eq!(s[&a.id].rank, Some(1));
        assert_eq!(s[&b.id].rank, Some(0));
        assert_eq!(s[&b.id].priority, Priority::Normal);

        // Queue move clears rank and is not reverted by a stale engine save.
        let q2 = Uuid::new_v4();
        db.set_download_queue(&[a.id], q2).await.unwrap();
        a.downloaded = 42; // stale copy still has the old queue_id
        db.upsert_download(&a).await.unwrap();
        let reloaded = db.load_download(a.id).await.unwrap().unwrap();
        assert_eq!(reloaded.queue_id, q2);
        assert_eq!(reloaded.downloaded, 42);
        assert_eq!(db.load_scheduling().await.unwrap()[&a.id].rank, None);

        db.delete_download(a.id).await.unwrap();
        assert!(!db.load_scheduling().await.unwrap().contains_key(&a.id));
        let _ = std::fs::remove_file(path);
    }
}
