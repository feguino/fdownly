//! SQLite-based persistence layer for downloads and settings
//!
//! Stores downloads, segments, and settings in a relational database for atomic, transactional updates.
//! This is the SINGLE SOURCE OF TRUTH for all persistent data.

use crate::error::FDownlyError;
use chrono::{DateTime, Utc};
use fdownly_types::{Download, DownloadStatus, Segment, Settings, SiteCredential, Theme};
use sqlx::{sqlite::{SqliteConnectOptions, SqlitePool, SqliteSynchronous}, Row, SqlitePool as Pool};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Database connection pool for download persistence
#[derive(Clone, Debug)]
pub struct DownloadDatabase {
    pool: Pool,
}

impl DownloadDatabase {
    /// Create a new database connection
    pub async fn new<P: AsRef<Path>>(db_path: P) -> Result<Self, FDownlyError> {
        let path = db_path.as_ref();
        
        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        
        // Create connection options with create_if_missing
        // A slow disk (or a virus scanner) gets 30 s before a write gives up
        // with "database is locked" instead of SQLite's 5.
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(std::time::Duration::from_secs(30));
        
        let pool = SqlitePool::connect_with(options.clone()).await?;

        // WAL lets the window read while downloads save their progress. The
        // database keeps it once set. Not per connection: switching needs the
        // file to itself and SQLite won't wait for that, so another process
        // (the CLI next to the app) would get "database is locked" at once.
        // When it is busy, the next start tries again.
        sqlx::query("PRAGMA journal_mode = WAL").execute(&pool).await.ok();
        
        // Create tables
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS downloads (
                id TEXT PRIMARY KEY,
                url TEXT NOT NULL,
                final_url TEXT,
                filename TEXT NOT NULL,
                destination TEXT NOT NULL,
                size INTEGER,
                downloaded INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL,
                queue_id TEXT NOT NULL,
                category_id TEXT,
                color TEXT,
                error TEXT,
                speed_limit INTEGER,
                created_at TEXT NOT NULL,
                completed_at TEXT,
                retry_count INTEGER NOT NULL DEFAULT 0,
                etag TEXT,
                last_modified TEXT,
                supports_range INTEGER NOT NULL DEFAULT 0
            );
            
            CREATE TABLE IF NOT EXISTS segments (
                download_id TEXT NOT NULL,
                segment_index INTEGER NOT NULL,
                start_byte INTEGER NOT NULL,
                end_byte INTEGER NOT NULL,
                downloaded_bytes INTEGER NOT NULL DEFAULT 0,
                complete INTEGER NOT NULL DEFAULT 0,
                temp_file_path TEXT,
                PRIMARY KEY (download_id, segment_index),
                FOREIGN KEY (download_id) REFERENCES downloads(id) ON DELETE CASCADE
            );
            
            CREATE TABLE IF NOT EXISTS settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                default_download_path TEXT NOT NULL,
                max_concurrent_downloads INTEGER NOT NULL DEFAULT 4,
                default_segments INTEGER NOT NULL DEFAULT 4,
                global_speed_limit INTEGER,
                theme TEXT NOT NULL DEFAULT 'system',
                dev_mode INTEGER NOT NULL DEFAULT 0,
                minimize_to_tray INTEGER NOT NULL DEFAULT 1,
                start_on_boot INTEGER NOT NULL DEFAULT 0,
                browser_integration_port INTEGER NOT NULL DEFAULT 7899,
                remember_last_path INTEGER NOT NULL DEFAULT 1,
                max_retries INTEGER NOT NULL DEFAULT 5,
                retry_delay_seconds INTEGER NOT NULL DEFAULT 30,
                proxy_settings TEXT,
                language TEXT NOT NULL DEFAULT 'en',
                font TEXT,
                temp_storage TEXT
            );
            
            CREATE TABLE IF NOT EXISTS site_credentials (
                id TEXT PRIMARY KEY,
                domain TEXT NOT NULL,
                protocol TEXT NOT NULL DEFAULT 'any',
                username TEXT NOT NULL,
                password TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                last_used_at TEXT,
                notes TEXT
            );
            
            CREATE INDEX IF NOT EXISTS idx_downloads_status ON downloads(status);
            CREATE INDEX IF NOT EXISTS idx_downloads_queue ON downloads(queue_id);
            CREATE INDEX IF NOT EXISTS idx_segments_download ON segments(download_id);
            CREATE INDEX IF NOT EXISTS idx_site_credentials_domain ON site_credentials(domain);
            "#,
        )
        .execute(&pool)
        .await?;
        
        // Run migrations for existing databases
        Self::run_migrations(&pool).await?;

        // Start over with connections that know the final columns: one that
        // was open during the migrations can read a row with a column more
        // than it expects, which makes sqlx panic.
        pool.close().await;
        let pool = SqlitePool::connect_with(options).await?;

        Ok(Self { pool })
    }
    
    /// Run database migrations for schema updates
    async fn run_migrations(pool: &sqlx::SqlitePool) -> Result<(), FDownlyError> {
        // Migration: Add proxy_settings column if it doesn't exist
        sqlx::query(
            r#"
            ALTER TABLE settings ADD COLUMN proxy_settings TEXT
            "#,
        )
        .execute(pool)
        .await
        .ok(); // Ignore error if column already exists

        // Migration: Add UI language column (defaults to English)
        sqlx::query("ALTER TABLE settings ADD COLUMN language TEXT NOT NULL DEFAULT 'en'")
            .execute(pool)
            .await
            .ok();

        // Migration: Add UI font override column (NULL = follow language)
        sqlx::query("ALTER TABLE settings ADD COLUMN font TEXT")
            .execute(pool)
            .await
            .ok();

        // Migration: Add temp-storage policy column (JSON; NULL = default "auto")
        sqlx::query("ALTER TABLE settings ADD COLUMN temp_storage TEXT")
            .execute(pool)
            .await
            .ok();

        // Migration: BitTorrent options (JSON; NULL = defaults)
        sqlx::query("ALTER TABLE settings ADD COLUMN auto_install_tools INTEGER NOT NULL DEFAULT 0")
            .execute(pool).await.ok();
        sqlx::query("ALTER TABLE settings ADD COLUMN check_tool_updates INTEGER NOT NULL DEFAULT 0")
            .execute(pool).await.ok();
        sqlx::query("ALTER TABLE settings ADD COLUMN torrent_settings TEXT")
            .execute(pool)
            .await
            .ok();
        // Migration: connection caps (JSON; NULL = defaults), DL-008
        sqlx::query("ALTER TABLE settings ADD COLUMN connection_limits TEXT")
            .execute(pool)
            .await
            .ok();
        // Migration: start hidden at sign-in, keep the computer awake
        for statement in [
            "ALTER TABLE settings ADD COLUMN start_hidden INTEGER NOT NULL DEFAULT 1",
            "ALTER TABLE settings ADD COLUMN keep_awake INTEGER NOT NULL DEFAULT 1",
            "ALTER TABLE settings ADD COLUMN keep_awake_on_battery INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE settings ADD COLUMN delete_permanently INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE settings ADD COLUMN site_rules TEXT",
            "ALTER TABLE settings ADD COLUMN keep_statistics INTEGER NOT NULL DEFAULT 1",
            "ALTER TABLE settings ADD COLUMN network_adapter TEXT",
        ] {
            sqlx::query(statement)
                .execute(pool)
                .await
                .ok();
        }
        
        // Migration: Create site_credentials table if it doesn't exist
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS site_credentials (
                id TEXT PRIMARY KEY,
                domain TEXT NOT NULL,
                protocol TEXT NOT NULL DEFAULT 'any',
                username TEXT NOT NULL,
                password TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                last_used_at TEXT,
                notes TEXT
            )
            "#,
        )
        .execute(pool)
        .await
        .ok();
        
        sqlx::query(
            r#"
            CREATE INDEX IF NOT EXISTS idx_site_credentials_domain ON site_credentials(domain)
            "#,
        )
        .execute(pool)
        .await
        .ok();

        // Migration (issue #4): where the password lives. 'keyring' = the OS
        // credential store (the password column is then empty); 'db' = here.
        sqlx::query("ALTER TABLE site_credentials ADD COLUMN secret_location TEXT NOT NULL DEFAULT 'db'")
            .execute(pool)
            .await
            .ok();

        // Archive sets whose password is remembered in the OS store (the
        // store cannot list its entries, so the keys are kept here).
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS remembered_archive_passwords (archive_key TEXT PRIMARY KEY, name TEXT NOT NULL, created_at TEXT NOT NULL)",
        )
        .execute(pool)
        .await
        .ok();
        // 0 = remembered from the password prompt but not yet seen to work.
        sqlx::query("ALTER TABLE remembered_archive_passwords ADD COLUMN verified INTEGER NOT NULL DEFAULT 1")
            .execute(pool)
            .await
            .ok();
        
        // Migration: Add cookies column to downloads table if it doesn't exist
        sqlx::query(
            r#"
            ALTER TABLE downloads ADD COLUMN cookies TEXT
            "#,
        )
        .execute(pool)
        .await
        .ok(); // Ignore error if column already exists

        // Migration: expected hash + verification result (JSON, DL-004).
        // Written only by set_checksum, never by upsert_download.
        sqlx::query("ALTER TABLE downloads ADD COLUMN checksum TEXT")
            .execute(pool)
            .await
            .ok();

        // Migration: BitTorrent details (JSON). Written only by set_torrent.
        sqlx::query("ALTER TABLE downloads ADD COLUMN torrent TEXT")
            .execute(pool)
            .await
            .ok();

        // Migration: where a download's parts are. Written only by set_temp_dir.
        sqlx::query("ALTER TABLE downloads ADD COLUMN temp_dir TEXT")
            .execute(pool)
            .await
            .ok();

        // Migration: packages (v2.0). Additive only; existing downloads stay standalone.
        crate::engine::package_store::create_package_tables(pool).await?;
        // Migration: priority + manual order (v2.0).
        crate::engine::scheduling_store::create_scheduling_tables(pool).await?;
        // Migration: archive extraction tasks + policy (v2.0).
        crate::engine::extraction_store::create_extraction_tables(pool).await?;
        // Migration: mirrors (issue #23).
        crate::engine::mirror_store::create_mirror_tables(pool).await?;
        crate::statistics::create_statistics_table(pool).await?;
        for (column, migration) in [
            ("referrer", "ALTER TABLE downloads ADD COLUMN referrer TEXT"),
            ("social_audio", "ALTER TABLE downloads ADD COLUMN social_audio TEXT"),
            ("audio_convert", "ALTER TABLE downloads ADD COLUMN audio_convert TEXT"),
            ("social_request", "ALTER TABLE downloads ADD COLUMN social_request TEXT"),
            ("live", "ALTER TABLE downloads ADD COLUMN live INTEGER NOT NULL DEFAULT 0"),
        ] {
            let exists = || sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM pragma_table_info('downloads') WHERE name = ?",
            ).bind(column).fetch_one(pool);
            if exists().await? == 0 {
                if let Err(error) = sqlx::query(migration).execute(pool).await {
                    // Another CLI or desktop process may have added it after our check.
                    if exists().await? == 0 {
                        return Err(error.into());
                    }
                }
            }
        }
        // Migration: chosen quality and referrer of streaming downloads.
        crate::engine::stream_store::create_stream_column(pool).await;
        
        Ok(())
    }

    /// Shared pool for sibling storage modules (packages).
    pub(crate) fn pool(&self) -> &Pool {
        &self.pool
    }
    
    /// Remember the server's validators for a download's file (strong ETag,
    /// Last-Modified), to check on resume that it has not changed.
    pub async fn set_validators(
        &self,
        id: Uuid,
        etag: Option<&str>,
        last_modified: Option<&str>,
    ) -> Result<(), FDownlyError> {
        sqlx::query("UPDATE downloads SET etag = ?, last_modified = ? WHERE id = ?")
            .bind(etag)
            .bind(last_modified)
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Store a torrent download's details (live-only fields are saved as they are).
    pub async fn set_torrent(&self, id: Uuid, torrent: Option<&fdownly_types::TorrentInfo>) -> Result<(), FDownlyError> {
        let json = torrent
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| FDownlyError::Serialization(e.to_string()))?;
        sqlx::query("UPDATE downloads SET torrent = ? WHERE id = ?")
            .bind(json)
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Store a download's checksum (expected hash and result); `None` clears it.
    pub async fn set_checksum(&self, id: Uuid, checksum: Option<&fdownly_types::Checksum>) -> Result<(), FDownlyError> {
        let json = checksum
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| FDownlyError::Serialization(e.to_string()))?;
        sqlx::query("UPDATE downloads SET checksum = ? WHERE id = ?")
            .bind(json)
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// `(etag, last_modified)` saved by [`Self::set_validators`].
    pub async fn load_validators(&self, id: Uuid) -> Result<(Option<String>, Option<String>), FDownlyError> {
        let row: Option<(Option<String>, Option<String>)> =
            sqlx::query_as("SELECT etag, last_modified FROM downloads WHERE id = ?")
                .bind(id.to_string())
                .fetch_optional(&self.pool)
                .await?;
        Ok(row.unwrap_or((None, None)))
    }

    /// Set one column of a download, leaving the rest as it is now.
    async fn set_column<'q, T>(&self, id: Uuid, sql: &'static str, value: T) -> Result<(), FDownlyError>
    where
        T: 'q + Send + sqlx::Encode<'q, sqlx::Sqlite> + sqlx::Type<sqlx::Sqlite>,
    {
        sqlx::query(sql).bind(value).bind(id.to_string()).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn set_speed_limit(&self, id: Uuid, limit: Option<u64>) -> Result<(), FDownlyError> {
        self.set_column(id, "UPDATE downloads SET speed_limit = ? WHERE id = ?", limit.map(|l| l as i64)).await
    }

    pub async fn set_category(&self, id: Uuid, category: Option<Uuid>) -> Result<(), FDownlyError> {
        self.set_column(id, "UPDATE downloads SET category_id = ? WHERE id = ?", category.map(|c| c.to_string())).await
    }

    pub async fn set_destination(&self, id: Uuid, destination: &std::path::Path) -> Result<(), FDownlyError> {
        let destination = destination.to_string_lossy().to_string();
        self.set_column(id, "UPDATE downloads SET destination = ? WHERE id = ?", destination).await
    }

    pub async fn set_filename(&self, id: Uuid, filename: &str) -> Result<(), FDownlyError> {
        self.set_column(id, "UPDATE downloads SET filename = ? WHERE id = ?", filename.to_string()).await
    }

    /// Store what a probe found out; `None` keeps the saved value.
    pub async fn set_probed(
        &self,
        id: Uuid,
        filename: Option<&str>,
        size: Option<u64>,
        final_url: Option<&str>,
    ) -> Result<(), FDownlyError> {
        sqlx::query(
            "UPDATE downloads SET filename = COALESCE(?, filename), size = COALESCE(?, size),
             final_url = COALESCE(?, final_url) WHERE id = ?",
        )
        .bind(filename)
        .bind(size.map(|s| s as i64))
        .bind(final_url)
        .bind(id.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Remember the page a download came from, sent as its `Referer`.
    pub async fn set_referrer(&self, id: Uuid, referrer: &str) -> Result<(), FDownlyError> {
        sqlx::query("UPDATE downloads SET referrer = ? WHERE id = ?")
            .bind(referrer)
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Remember the folder a download's parts are in.
    pub async fn set_temp_dir(&self, id: Uuid, dir: &std::path::Path) -> Result<(), FDownlyError> {
        let dir = dir.to_string_lossy().to_string();
        self.set_column(id, "UPDATE downloads SET temp_dir = ? WHERE id = ?", dir).await
    }

    pub async fn load_temp_dir(&self, id: Uuid) -> Result<Option<PathBuf>, FDownlyError> {
        let row: Option<(Option<String>,)> = sqlx::query_as("SELECT temp_dir FROM downloads WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.and_then(|(dir,)| dir).map(PathBuf::from))
    }

    /// Save what a running download finds out: link, size, progress and
    /// segments. Its copy of everything else may be out of date, and a
    /// download deleted meanwhile stays deleted.
    pub async fn save_transfer(&self, download: &Download) -> Result<(), FDownlyError> {
        let mut tx = self.pool.begin().await?;
        let updated = sqlx::query("UPDATE downloads SET final_url = ?, size = ?, downloaded = ? WHERE id = ?")
            .bind(download.final_url.as_ref())
            .bind(download.size.map(|s| s as i64))
            .bind(download.downloaded as i64)
            .bind(download.id.to_string())
            .execute(&mut *tx)
            .await?;
        if updated.rows_affected() > 0 {
            save_segments(&mut tx, download).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Save or update a download
    pub async fn upsert_download(&self, download: &Download) -> Result<(), FDownlyError> {
        let mut tx = self.pool.begin().await?;
        
        // Upsert download
        sqlx::query(
            r#"
            INSERT INTO downloads (
                id, url, final_url, filename, destination, size, downloaded,
                status, queue_id, category_id, color, error, speed_limit,
                created_at, completed_at, retry_count, etag, last_modified, supports_range,
                cookies, referrer, social_audio, audio_convert, social_request, live
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                url = excluded.url,
                final_url = excluded.final_url,
                filename = excluded.filename,
                destination = excluded.destination,
                size = excluded.size,
                downloaded = excluded.downloaded,
                status = excluded.status,
                -- queue_id intentionally not updated: active tasks save stale copies.
                -- Queue changes go through set_download_queue.
                category_id = excluded.category_id,
                color = excluded.color,
                error = excluded.error,
                speed_limit = excluded.speed_limit,
                completed_at = excluded.completed_at,
                retry_count = excluded.retry_count,
                -- etag / last_modified: written only by set_validators.
                supports_range = excluded.supports_range,
                cookies = excluded.cookies,
                referrer = excluded.referrer,
                social_audio = excluded.social_audio,
                audio_convert = excluded.audio_convert,
                social_request = excluded.social_request,
                live = excluded.live
            "#,
        )
        .bind(download.id.to_string())
        .bind(&download.url)
        .bind(download.final_url.as_ref())
        .bind(&download.filename)
        .bind(download.destination.to_string_lossy().to_string())
        .bind(download.size.map(|s| s as i64))
        .bind(download.downloaded as i64)
        .bind(format!("{:?}", download.status).to_lowercase())
        .bind(download.queue_id.to_string())
        .bind(download.category_id.map(|id| id.to_string()))
        .bind(download.color.as_ref())
        .bind(download.error.as_ref())
        .bind(download.speed_limit.map(|s| s as i64))
        .bind(download.created_at.to_rfc3339())
        .bind(download.completed_at.map(|d| d.to_rfc3339()))
        .bind(download.retry_count as i64)
        .bind(None::<String>) // etag: set_validators
        .bind(None::<String>) // last_modified: set_validators
        .bind(0i64) // supports_range - will add later
        .bind(download.cookies.as_ref())
        .bind(download.referrer.as_ref())
        .bind(download.social_audio.as_ref())
        .bind(download.audio_convert.as_ref())
        .bind(download.social_request.as_ref().and_then(|r| serde_json::to_string(r).ok()))
        .bind(download.live)
        .execute(&mut *tx)
        .await?;
        
        save_segments(&mut tx, download).await?;
        
        tx.commit().await?;
        Ok(())
    }
    
    /// Load a download by ID
    pub async fn load_download(&self, id: Uuid) -> Result<Option<Download>, FDownlyError> {
        let row = sqlx::query(
            "SELECT * FROM downloads WHERE id = ?"
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        
        let Some(row) = row else {
            return Ok(None);
        };
        
        // Load segments
        let segments = self.load_segments(id).await?;
        
        Ok(Some(row_to_download(row, segments)?))
    }
    
    /// Load all downloads (optimized with single segments query)
    pub async fn load_all_downloads(&self) -> Result<Vec<Download>, FDownlyError> {
        // Load all downloads
        let download_rows = sqlx::query("SELECT * FROM downloads ORDER BY created_at DESC")
            .fetch_all(&self.pool)
            .await?;
        
        // Load all segments in one query
        let segment_rows = sqlx::query("SELECT * FROM segments ORDER BY download_id, segment_index")
            .fetch_all(&self.pool)
            .await?;
        
        // Group segments by download_id
        let mut segments_map: std::collections::HashMap<String, Vec<Segment>> = std::collections::HashMap::new();
        for row in segment_rows {
            let download_id: String = row.get("download_id");
            let segment = Segment {
                index: row.get::<i64, _>("segment_index") as u32,
                start: row.get::<i64, _>("start_byte") as u64,
                end: row.get::<i64, _>("end_byte") as u64,
                downloaded: row.get::<i64, _>("downloaded_bytes") as u64,
                complete: row.get::<i64, _>("complete") != 0,
            };
            segments_map.entry(download_id).or_default().push(segment);
        }
        
        // Build downloads with their segments
        let mut downloads = Vec::new();
        for row in download_rows {
            let id: String = row.get("id");
            let segments = segments_map.remove(&id).unwrap_or_default();
            downloads.push(row_to_download(row, segments)?);
        }
        
        Ok(downloads)
    }
    
    /// Load segments for a download
    async fn load_segments(&self, download_id: Uuid) -> Result<Vec<Segment>, FDownlyError> {
        let rows = sqlx::query(
            "SELECT * FROM segments WHERE download_id = ? ORDER BY segment_index"
        )
        .bind(download_id.to_string())
        .fetch_all(&self.pool)
        .await?;
        
        let segments = rows
            .into_iter()
            .map(|row| {
                Ok(Segment {
                    index: row.get::<i64, _>("segment_index") as u32,
                    start: row.get::<i64, _>("start_byte") as u64,
                    end: row.get::<i64, _>("end_byte") as u64,
                    downloaded: row.get::<i64, _>("downloaded_bytes") as u64,
                    complete: row.get::<i64, _>("complete") != 0,
                })
            })
            .collect::<Result<Vec<_>, FDownlyError>>()?;
        
        Ok(segments)
    }
    
    /// Update segment progress
    pub async fn update_segment_progress(
        &self,
        download_id: Uuid,
        segment_index: u32,
        downloaded_bytes: u64,
        complete: bool,
    ) -> Result<(), FDownlyError> {
        sqlx::query(
            r#"
            UPDATE segments
            SET downloaded_bytes = ?, complete = ?
            WHERE download_id = ? AND segment_index = ?
            "#,
        )
        .bind(downloaded_bytes as i64)
        .bind(if complete { 1i64 } else { 0i64 })
        .bind(download_id.to_string())
        .bind(segment_index as i64)
        .execute(&self.pool)
        .await?;
        
        Ok(())
    }
    
    /// Update download progress (sum of all segments)
    pub async fn update_download_progress(
        &self,
        download_id: Uuid,
        total_downloaded: u64,
    ) -> Result<(), FDownlyError> {
        sqlx::query("UPDATE downloads SET downloaded = ? WHERE id = ?")
            .bind(total_downloaded as i64)
            .bind(download_id.to_string())
            .execute(&self.pool)
            .await?;
        
        Ok(())
    }
    
    /// Update download status
    pub async fn update_download_status(
        &self,
        download_id: Uuid,
        status: DownloadStatus,
        error: Option<String>,
    ) -> Result<(), FDownlyError> {
        sqlx::query(
            r#"
            UPDATE downloads
            SET status = ?, error = ?, completed_at = CASE WHEN ? = 'completed' THEN ? ELSE completed_at END
            WHERE id = ?
            "#,
        )
        .bind(format!("{:?}", status).to_lowercase())
        .bind(error)
        .bind(format!("{:?}", status).to_lowercase())
        .bind(Utc::now().to_rfc3339())
        .bind(download_id.to_string())
        .execute(&self.pool)
        .await?;
        
        Ok(())
    }
    
    /// Delete a download and its segments
    pub async fn delete_download(&self, download_id: Uuid) -> Result<(), FDownlyError> {
        // Explicit delete keeps membership consistent even if the FK pragma is disabled.
        sqlx::query("DELETE FROM package_members WHERE download_id = ?")
            .bind(download_id.to_string())
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM download_scheduling WHERE download_id = ?")
            .bind(download_id.to_string())
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM download_mirrors WHERE download_id = ?")
            .bind(download_id.to_string())
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM downloads WHERE id = ?")
            .bind(download_id.to_string())
            .execute(&self.pool)
            .await?;
        
        Ok(())
    }
    
    /// Get downloads by queue ID (optimized with single segments query)
    pub async fn get_downloads_by_queue(&self, queue_id: Uuid) -> Result<Vec<Download>, FDownlyError> {
        // Load downloads for this queue
        let download_rows = sqlx::query(
            "SELECT * FROM downloads WHERE queue_id = ? ORDER BY created_at DESC"
        )
        .bind(queue_id.to_string())
        .fetch_all(&self.pool)
        .await?;
        
        if download_rows.is_empty() {
            return Ok(Vec::new());
        }
        
        // Collect download IDs
        let download_ids: Vec<String> = download_rows
            .iter()
            .map(|row| row.get::<String, _>("id"))
            .collect();
        
        // Load all segments for these downloads in one query
        // Build placeholders for IN clause
        let placeholders = download_ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
        let query = format!(
            "SELECT * FROM segments WHERE download_id IN ({}) ORDER BY download_id, segment_index",
            placeholders
        );
        
        let mut segment_query = sqlx::query(sqlx::AssertSqlSafe(query)); // only "?" is added
        for id in &download_ids {
            segment_query = segment_query.bind(id);
        }
        let segment_rows = segment_query.fetch_all(&self.pool).await?;
        
        // Group segments by download_id
        let mut segments_map: std::collections::HashMap<String, Vec<Segment>> = std::collections::HashMap::new();
        for row in segment_rows {
            let download_id: String = row.get("download_id");
            let segment = Segment {
                index: row.get::<i64, _>("segment_index") as u32,
                start: row.get::<i64, _>("start_byte") as u64,
                end: row.get::<i64, _>("end_byte") as u64,
                downloaded: row.get::<i64, _>("downloaded_bytes") as u64,
                complete: row.get::<i64, _>("complete") != 0,
            };
            segments_map.entry(download_id).or_default().push(segment);
        }
        
        // Build downloads with their segments
        let mut downloads = Vec::new();
        for row in download_rows {
            let id: String = row.get("id");
            let segments = segments_map.remove(&id).unwrap_or_default();
            downloads.push(row_to_download(row, segments)?);
        }
        
        Ok(downloads)
    }
    
    // ========================================================================
    // Settings CRUD - Single source of truth
    // ========================================================================
    
    /// Load settings from database (returns default if not exists)
    pub async fn load_settings(&self) -> Result<Settings, FDownlyError> {
        let row = sqlx::query("SELECT * FROM settings WHERE id = 1")
            .fetch_optional(&self.pool)
            .await?;
        
        match row {
            Some(row) => {
                let theme_str: String = row.get("theme");
                let theme = match theme_str.as_str() {
                    "light" => Theme::Light,
                    "dark" => Theme::Dark,
                    _ => Theme::System,
                };
                
                Ok(Settings {
                    default_download_path: PathBuf::from(row.get::<String, _>("default_download_path")),
                    max_concurrent_downloads: row.get::<i64, _>("max_concurrent_downloads") as u32,
                    default_segments: row.get::<i64, _>("default_segments") as u32,
                    global_speed_limit: row.get::<Option<i64>, _>("global_speed_limit").map(|v| v as u64),
                    theme,
                    dev_mode: row.get::<i64, _>("dev_mode") != 0,
                    minimize_to_tray: row.get::<i64, _>("minimize_to_tray") != 0,
                    start_on_boot: row.get::<i64, _>("start_on_boot") != 0,
                    start_hidden: row.try_get::<i64, _>("start_hidden").map(|v| v != 0).unwrap_or(true),
                    keep_awake: row.try_get::<i64, _>("keep_awake").map(|v| v != 0).unwrap_or(true),
                    keep_awake_on_battery: row.try_get::<i64, _>("keep_awake_on_battery").map(|v| v != 0).unwrap_or(false),
                    auto_install_tools: row.try_get("auto_install_tools").unwrap_or(false),
                    check_tool_updates: row.try_get("check_tool_updates").unwrap_or(false),
                    browser_integration_port: row.get::<i64, _>("browser_integration_port") as u16,
                    remember_last_path: row.get::<i64, _>("remember_last_path") != 0,
                    max_retries: row.get::<i64, _>("max_retries") as u32,
                    retry_delay_seconds: row.get::<i64, _>("retry_delay_seconds") as u32,
                    // Proxy settings loaded from JSON column or default
                    proxy: row.get::<Option<String>, _>("proxy_settings")
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_default(),
                    // Temp-storage policy loaded from JSON column or default ("auto")
                    temp_storage: row.try_get::<Option<String>, _>("temp_storage")
                        .ok()
                        .flatten()
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_default(),
                    language: row.try_get::<String, _>("language").unwrap_or_else(|_| "en".to_string()),
                    font: row.try_get::<Option<String>, _>("font").unwrap_or(None),
                    connection_limits: row.try_get::<Option<String>, _>("connection_limits")
                        .ok()
                        .flatten()
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_default(),
                    delete_permanently: row.try_get("delete_permanently").unwrap_or(false),
                    site_rules: row.try_get::<Option<String>, _>("site_rules")
                        .ok()
                        .flatten()
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_default(),
                    keep_statistics: row.try_get("keep_statistics").unwrap_or(true),
                    network_adapter: row.try_get::<Option<String>, _>("network_adapter").unwrap_or(None),
                    torrent: row.try_get::<Option<String>, _>("torrent_settings")
                        .ok()
                        .flatten()
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_default(),
                })
            }
            None => {
                // No settings in DB, insert defaults and return them
                let defaults = Settings::default();
                self.save_settings(&defaults).await?;
                Ok(defaults)
            }
        }
    }
    
    /// Save settings to database (upsert)
    pub async fn save_settings(&self, settings: &Settings) -> Result<(), FDownlyError> {
        let theme_str = match settings.theme {
            Theme::Light => "light",
            Theme::Dark => "dark",
            Theme::System => "system",
        };
        
        let proxy_json = serde_json::to_string(&settings.proxy)
            .unwrap_or_else(|_| "{}".to_string());

        let temp_storage_json = serde_json::to_string(&settings.temp_storage)
            .unwrap_or_else(|_| "{}".to_string());
        let connection_limits_json = serde_json::to_string(&settings.connection_limits)
            .unwrap_or_else(|_| "{}".to_string());
        let site_rules_json = serde_json::to_string(&settings.site_rules)
            .unwrap_or_else(|_| "[]".to_string());
        let torrent_json = serde_json::to_string(&settings.torrent)
            .unwrap_or_else(|_| "{}".to_string());

        sqlx::query(
            r#"
            INSERT INTO settings (
                id, default_download_path, max_concurrent_downloads, default_segments,
                global_speed_limit, theme, dev_mode, minimize_to_tray, start_on_boot,
                browser_integration_port, remember_last_path, max_retries, retry_delay_seconds,
                proxy_settings, language, font, temp_storage, connection_limits, torrent_settings,
                start_hidden, keep_awake, keep_awake_on_battery, auto_install_tools, check_tool_updates,
                delete_permanently, site_rules, keep_statistics, network_adapter
            ) VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                default_download_path = excluded.default_download_path,
                max_concurrent_downloads = excluded.max_concurrent_downloads,
                default_segments = excluded.default_segments,
                global_speed_limit = excluded.global_speed_limit,
                theme = excluded.theme,
                dev_mode = excluded.dev_mode,
                minimize_to_tray = excluded.minimize_to_tray,
                start_on_boot = excluded.start_on_boot,
                browser_integration_port = excluded.browser_integration_port,
                remember_last_path = excluded.remember_last_path,
                max_retries = excluded.max_retries,
                retry_delay_seconds = excluded.retry_delay_seconds,
                proxy_settings = excluded.proxy_settings,
                language = excluded.language,
                font = excluded.font,
                temp_storage = excluded.temp_storage,
                connection_limits = excluded.connection_limits,
                torrent_settings = excluded.torrent_settings,
                start_hidden = excluded.start_hidden,
                keep_awake = excluded.keep_awake,
                keep_awake_on_battery = excluded.keep_awake_on_battery,
                auto_install_tools = excluded.auto_install_tools,
                check_tool_updates = excluded.check_tool_updates,
                delete_permanently = excluded.delete_permanently,
                site_rules = excluded.site_rules,
                keep_statistics = excluded.keep_statistics,
                network_adapter = excluded.network_adapter
            "#,
        )
        .bind(settings.default_download_path.to_string_lossy().to_string())
        .bind(settings.max_concurrent_downloads as i64)
        .bind(settings.default_segments as i64)
        .bind(settings.global_speed_limit.map(|v| v as i64))
        .bind(theme_str)
        .bind(if settings.dev_mode { 1i64 } else { 0i64 })
        .bind(if settings.minimize_to_tray { 1i64 } else { 0i64 })
        .bind(if settings.start_on_boot { 1i64 } else { 0i64 })
        .bind(settings.browser_integration_port as i64)
        .bind(if settings.remember_last_path { 1i64 } else { 0i64 })
        .bind(settings.max_retries as i64)
        .bind(settings.retry_delay_seconds as i64)
        .bind(proxy_json)
        .bind(&settings.language)
        .bind(&settings.font)
        .bind(temp_storage_json)
        .bind(connection_limits_json)
        .bind(torrent_json)
        .bind(settings.start_hidden as i64)
        .bind(settings.keep_awake as i64)
        .bind(settings.keep_awake_on_battery as i64)
        .bind(settings.auto_install_tools)
        .bind(settings.check_tool_updates)
        .bind(settings.delete_permanently)
        .bind(site_rules_json)
        .bind(settings.keep_statistics)
        .bind(&settings.network_adapter)
        .execute(&self.pool)
        .await?;
        
        tracing::info!("Settings saved to database: default_segments={}", settings.default_segments);
        Ok(())
    }
    
    // ========================================================================
    // Site Credentials CRUD
    // ========================================================================
    
    /// Save or update a site credential
    pub async fn upsert_credential(&self, credential: &SiteCredential) -> Result<(), FDownlyError> {
        sqlx::query(
            r#"
            INSERT INTO site_credentials (
                id, domain, protocol, username, password, enabled,
                created_at, last_used_at, notes, secret_location
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                domain = excluded.domain,
                protocol = excluded.protocol,
                username = excluded.username,
                password = excluded.password,
                enabled = excluded.enabled,
                last_used_at = excluded.last_used_at,
                notes = excluded.notes,
                secret_location = excluded.secret_location
            "#,
        )
        .bind(credential.id.to_string())
        .bind(&credential.domain)
        .bind(&credential.protocol)
        .bind(&credential.username)
        .bind(&credential.password)
        .bind(if credential.enabled { 1i64 } else { 0i64 })
        .bind(credential.created_at.to_rfc3339())
        .bind(credential.last_used_at.map(|d| d.to_rfc3339()))
        .bind(credential.notes.as_ref())
        .bind(if credential.stored_securely { "keyring" } else { "db" })
        .execute(&self.pool)
        .await?;
        
        Ok(())
    }
    
    /// Load all site credentials
    pub async fn load_all_credentials(&self) -> Result<Vec<SiteCredential>, FDownlyError> {
        let rows = sqlx::query("SELECT * FROM site_credentials ORDER BY domain ASC")
            .fetch_all(&self.pool)
            .await?;
        
        let mut credentials = Vec::new();
        for row in rows {
            credentials.push(row_to_credential(row)?);
        }
        
        Ok(credentials)
    }
    
    /// Load a site credential by ID
    pub async fn load_credential(&self, id: Uuid) -> Result<Option<SiteCredential>, FDownlyError> {
        let row = sqlx::query("SELECT * FROM site_credentials WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.pool)
            .await?;
        
        match row {
            Some(r) => Ok(Some(row_to_credential(r)?)),
            None => Ok(None),
        }
    }
    
    /// Find credentials matching a URL
    pub async fn find_credentials_for_url(&self, url: &str) -> Result<Vec<SiteCredential>, FDownlyError> {
        let all = self.load_all_credentials().await?;
        let matching: Vec<SiteCredential> = all
            .into_iter()
            .filter(|c| c.matches_url(url))
            .collect();
        Ok(matching)
    }
    
    /// Update the last_used_at timestamp for a credential
    pub async fn touch_credential(&self, id: Uuid) -> Result<(), FDownlyError> {
        sqlx::query("UPDATE site_credentials SET last_used_at = ? WHERE id = ?")
            .bind(chrono::Utc::now().to_rfc3339())
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    
    /// Record a password kept in the OS store. `verified` is false until a
    /// password typed for an archive has opened it.
    pub async fn remember_archive_password(&self, archive_key: &str, name: &str, verified: bool) -> Result<(), FDownlyError> {
        sqlx::query(
            "INSERT INTO remembered_archive_passwords (archive_key, name, created_at, verified) VALUES (?, ?, ?, ?)
             ON CONFLICT(archive_key) DO UPDATE SET name = excluded.name, verified = excluded.verified",
        )
            .bind(archive_key)
            .bind(name)
            .bind(chrono::Utc::now().to_rfc3339())
            .bind(verified)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn forget_archive_password(&self, archive_key: &str) -> Result<(), FDownlyError> {
        sqlx::query("DELETE FROM remembered_archive_passwords WHERE archive_key = ?")
            .bind(archive_key)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn verify_archive_password(&self, archive_key: &str) -> Result<(), FDownlyError> {
        sqlx::query("UPDATE remembered_archive_passwords SET verified = 1 WHERE archive_key = ?")
            .bind(archive_key)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Whether this password was remembered but never seen to work.
    pub async fn archive_password_unverified(&self, archive_key: &str) -> Result<bool, FDownlyError> {
        let row = sqlx::query("SELECT 1 FROM remembered_archive_passwords WHERE archive_key = ? AND verified = 0")
            .bind(archive_key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.is_some())
    }

    /// (archive key, display name) of every remembered archive password.
    pub async fn remembered_archive_passwords(&self) -> Result<Vec<(String, String)>, FDownlyError> {
        let rows = sqlx::query("SELECT archive_key, name FROM remembered_archive_passwords ORDER BY created_at")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().map(|r| (r.get("archive_key"), r.get("name"))).collect())
    }

    /// Delete a site credential
    pub async fn delete_credential(&self, id: Uuid) -> Result<(), FDownlyError> {
        sqlx::query("DELETE FROM site_credentials WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

/// Convert a database row to a Download struct
fn row_to_download(row: sqlx::sqlite::SqliteRow, segments: Vec<Segment>) -> Result<Download, FDownlyError> {
    use std::path::PathBuf;
    
    let status_str: String = row.get("status");
    let status = match status_str.as_str() {
        "pending" => DownloadStatus::Pending,
        "downloading" => DownloadStatus::Downloading,
        "paused" => DownloadStatus::Paused,
        "completed" => DownloadStatus::Completed,
        "failed" => DownloadStatus::Failed,
        "queued" => DownloadStatus::Queued,
        "cancelled" => DownloadStatus::Cancelled,
        "deleted" => DownloadStatus::Deleted,
        _ => DownloadStatus::Pending,
    };
    
    Ok(Download {
        id: Uuid::parse_str(row.get::<String, _>("id").as_str())
            .map_err(|e| FDownlyError::Unknown(e.to_string()))?,
        url: row.get("url"),
        final_url: row.get("final_url"),
        filename: row.get("filename"),
        destination: PathBuf::from(row.get::<String, _>("destination")),
        size: row.get::<Option<i64>, _>("size").map(|s| s as u64),
        downloaded: row.get::<i64, _>("downloaded") as u64,
        status,
        segments,
        queue_id: Uuid::parse_str(row.get::<String, _>("queue_id").as_str())
            .map_err(|e| FDownlyError::Unknown(e.to_string()))?,
        category_id: row.get::<Option<String>, _>("category_id")
            .and_then(|s| Uuid::parse_str(&s).ok()),
        color: row.get("color"),
        error: row.get("error"),
        speed_limit: row.get::<Option<i64>, _>("speed_limit").map(|s| s as u64),
        created_at: DateTime::parse_from_rfc3339(row.get::<String, _>("created_at").as_str())
            .map_err(|e| FDownlyError::Unknown(e.to_string()))?
            .with_timezone(&Utc),
        completed_at: row.get::<Option<String>, _>("completed_at").and_then(|s| parse_date(&s)),
        retry_count: row.get::<i64, _>("retry_count") as u32,
        cookies: row.get("cookies"),
        social_audio: row.get("social_audio"),
        audio_convert: row.get("audio_convert"),
        social_request: row.get::<Option<String>, _>("social_request").and_then(|s| serde_json::from_str(&s).ok()),
        live: row.get("live"),
        referrer: row.try_get("referrer").ok().flatten(),
        checksum: row
            .try_get::<Option<String>, _>("checksum")
            .ok()
            .flatten()
            .and_then(|json| serde_json::from_str(&json).ok()),
        torrent: row
            .try_get::<Option<String>, _>("torrent")
            .ok()
            .flatten()
            .and_then(|json| serde_json::from_str::<fdownly_types::TorrentInfo>(&json).ok())
            .map(|mut t| {
                // Live values are meaningless after a restart.
                t.peers = 0;
                t.upload_speed = 0;
                t
            }),
    })
}

/// Convert a database row to a SiteCredential struct
fn row_to_credential(row: sqlx::sqlite::SqliteRow) -> Result<SiteCredential, FDownlyError> {
    
    Ok(SiteCredential {
        id: Uuid::parse_str(row.get::<String, _>("id").as_str())
            .map_err(|e| FDownlyError::Unknown(e.to_string()))?,
        domain: row.get("domain"),
        protocol: row.get("protocol"),
        username: row.get("username"),
        password: row.get("password"),
        enabled: row.get::<i64, _>("enabled") != 0,
        created_at: DateTime::parse_from_rfc3339(row.get::<String, _>("created_at").as_str())
            .map_err(|e| FDownlyError::Unknown(e.to_string()))?
            .with_timezone(&Utc),
        last_used_at: row.get::<Option<String>, _>("last_used_at")
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&Utc)),
        notes: row.get("notes"),
        stored_securely: row.try_get::<String, _>("secret_location").is_ok_and(|l| l == "keyring"),
    })
}

/// A saved date. Versions up to 1.13.0 wrote completion dates the way SQLite
/// does (`2026-12-06 10:00:00`, UTC).
fn parse_date(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text)
        .map(|date| date.with_timezone(&Utc))
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").map(|date| date.and_utc()))
        .ok()
}

/// Replace the saved segments of a download.
async fn save_segments(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, download: &Download) -> Result<(), FDownlyError> {
    sqlx::query("DELETE FROM segments WHERE download_id = ?")
        .bind(download.id.to_string())
        .execute(&mut **tx)
        .await?;
    for segment in &download.segments {
        sqlx::query(
            "INSERT INTO segments (download_id, segment_index, start_byte, end_byte, downloaded_bytes, complete)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(download.id.to_string())
        .bind(segment.index as i64)
        .bind(segment.start as i64)
        .bind(segment.end as i64)
        .bind(segment.downloaded as i64)
        .bind(if segment.complete { 1i64 } else { 0i64 })
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn reads_both_date_formats() {
    let date = parse_date("2026-12-06 10:00:00").unwrap();
    assert_eq!(parse_date(&date.to_rfc3339()), Some(date));
    assert_eq!(parse_date("soon"), None);
}

#[cfg(test)]
#[tokio::test]
async fn social_metadata_survives_reopen() {
    let file = std::env::temp_dir().join(format!("fdownly-{}.sqlite", Uuid::new_v4()));
    let mut d = Download::new("https://example.org/video".into(), PathBuf::from("downloads"), Uuid::nil());
    d.referrer = Some("https://www.tiktok.com/".into());
    d.social_audio = Some("https://example.org/audio".into());
    d.audio_convert = Some("mp3-320".into());
    let db = DownloadDatabase::new(&file).await.unwrap();
    db.upsert_download(&d).await.unwrap();
    db.pool.close().await;
    let db = DownloadDatabase::new(&file).await.unwrap();
    let saved = db.load_download(d.id).await.unwrap().unwrap();
    assert_eq!(saved.referrer, d.referrer);
    assert_eq!(saved.social_audio, d.social_audio);
    assert_eq!(saved.audio_convert, d.audio_convert);
    assert!(!serde_json::to_value(&saved).unwrap().as_object().unwrap().contains_key("social_audio"));
    db.pool.close().await;
    std::fs::remove_file(file).unwrap();
}
#[cfg(test)]
#[tokio::test]
async fn tool_preferences_are_opt_in_and_survive_restart() {
    let file = std::env::temp_dir().join(format!("fdownly-{}.sqlite", Uuid::new_v4()));
    let db = DownloadDatabase::new(&file).await.unwrap();
    let mut settings = db.load_settings().await.unwrap();
    assert!(!settings.auto_install_tools && !settings.check_tool_updates);
    settings.auto_install_tools = true;
    db.save_settings(&settings).await.unwrap();
    let saved = db.load_settings().await.unwrap();
    assert!(saved.auto_install_tools && !saved.check_tool_updates);
    settings.check_tool_updates = true;
    db.save_settings(&settings).await.unwrap();
    db.pool.close().await;
    let db = DownloadDatabase::new(&file).await.unwrap();
    let saved = db.load_settings().await.unwrap();
    assert!(saved.auto_install_tools && saved.check_tool_updates);
    db.pool.close().await;
    std::fs::remove_file(file).unwrap();
}
