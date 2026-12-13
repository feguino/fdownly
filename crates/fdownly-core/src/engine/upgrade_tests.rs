//! Upgrade regression (design.md §18): a v1.11 database, which has none of the
//! v2.0 tables, must open with every download intact and the new features at
//! their defaults; migrations must be idempotent.

use super::DownloadDatabase;
use fdownly_types::{Download, DownloadStatus, Priority};
use std::path::PathBuf;
use uuid::Uuid;

const V2_TABLES: &[&str] = &[
    "package_members",
    "packages",
    "download_scheduling",
    "extraction_tasks",
    "extraction_policy",
];

#[tokio::test]
async fn v1_database_upgrades_without_data_loss() {
    let path = std::env::temp_dir().join(format!("fdownly-upgrade-{}.db", Uuid::new_v4()));
    let queue = Uuid::new_v4();

    // Build a database, then strip it back to the v1.11 table set.
    let db = DownloadDatabase::new(&path).await.unwrap();
    let mut done = Download::new("https://e.com/done.zip".into(), PathBuf::from("/dl"), queue);
    done.filename = "done.zip".into();
    done.status = DownloadStatus::Completed;
    done.size = Some(1234);
    done.downloaded = 1234;
    let mut waiting = Download::new("https://e.com/next.bin?token=x".into(), PathBuf::from("/dl"), queue);
    waiting.status = DownloadStatus::Queued;
    db.upsert_download(&done).await.unwrap();
    db.upsert_download(&waiting).await.unwrap();
    for table in V2_TABLES {
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP TABLE {table}"))).execute(db.pool()).await.unwrap();
    }
    db.pool().close().await;

    // Open with the current code (runs migrations), twice to prove idempotence.
    for _ in 0..2 {
        let db = DownloadDatabase::new(&path).await.unwrap();
        let mut all = db.load_all_downloads().await.unwrap();
        all.sort_by_key(|d| d.created_at);
        assert_eq!(all.len(), 2);
        let d = all.iter().find(|d| d.id == done.id).unwrap();
        assert_eq!(d.status, DownloadStatus::Completed);
        assert_eq!(d.queue_id, queue);
        assert_eq!(d.downloaded, 1234);
        let w = all.iter().find(|d| d.id == waiting.id).unwrap();
        assert_eq!(w.status, DownloadStatus::Queued);
        assert_eq!(w.url, waiting.url);

        // New features start empty / at defaults.
        assert!(db.load_packages().await.unwrap().is_empty());
        assert!(db.load_scheduling().await.unwrap().is_empty());
        assert!(db.load_extraction_tasks().await.unwrap().is_empty());
        assert!(!db.load_extraction_policy().await.unwrap().auto_extract);
        db.pool().close().await;
    }

    // And the new tables work on the upgraded file.
    let db = DownloadDatabase::new(&path).await.unwrap();
    db.set_priority(&[waiting.id], Priority::High).await.unwrap();
    assert_eq!(db.load_scheduling().await.unwrap()[&waiting.id].priority, Priority::High);
    db.pool().close().await;
    let _ = std::fs::remove_file(&path);
}
