//! Export and import of downloads, queues and settings as one JSON file.
//!
//! The file is plain text, so it leaves out cookies, the proxy sign-in and any
//! user name or password written inside a URL. Importing a file over existing
//! data keeps the ones already here, but only for the same site or proxy: a
//! file must not be able to send them somewhere else.

use crate::engine::same_origin;
use crate::{FDownlyCore, FDownlyError};
use fdownly_types::{Download, DownloadStatus, PostAction, ProxySettings, Queue, Settings, SiteRule};

/// `https://user:pw@host/x` becomes `https://host/x`.
fn strip_url_login(url: &str) -> String {
    match url::Url::parse(url) {
        Ok(mut u) if !u.username().is_empty() || u.password().is_some() => {
            let _ = u.set_username("");
            let _ = u.set_password(None);
            u.to_string()
        }
        _ => url.to_string(),
    }
}

/// Like [`strip_url_login`], for a proxy address, which may have no scheme
/// (`user:pw@host:8080`) or a password with unescaped characters.
pub(crate) fn strip_proxy_login(address: &str) -> String {
    let Some((login, host)) = address.rsplit_once('@') else {
        return address.to_string();
    };
    match login.split_once("://") {
        Some((scheme, _)) => format!("{scheme}://{host}"),
        None => host.to_string(),
    }
}

/// A copy that can be shown or written to a plain file.
pub fn download_without_secrets(download: &Download) -> Download {
    let mut d = download.clone();
    d.cookies = None;
    d.url = strip_url_login(&download.url);
    d.final_url = download.final_url.as_deref().map(strip_url_login);
    if let Some(error) = d.error.as_mut() {
        for (with, without) in [(Some(&download.url), Some(&d.url)), (download.final_url.as_ref(), d.final_url.as_ref())] {
            if let (Some(with), Some(without)) = (with, without) {
                *error = error.replace(with.as_str(), without);
            }
        }
    }
    d
}

/// A copy that can be shown or written to a plain file.
pub fn settings_without_secrets(settings: &Settings) -> Settings {
    let mut s = settings.clone();
    strip_proxy(&mut s.proxy);
    for rule in &mut s.site_rules {
        // A header can hold a key, whatever its name.
        rule.headers.clear();
        rule.proxy.iter_mut().for_each(strip_proxy);
    }
    s
}

fn strip_proxy(proxy: &mut ProxySettings) {
    proxy.username = None;
    proxy.password = None;
    proxy.http_proxy = proxy.http_proxy.as_deref().map(strip_proxy_login);
    proxy.https_proxy = proxy.https_proxy.as_deref().map(strip_proxy_login);
}

/// Put back the headers and proxy sign-ins of the rules for the same sites.
fn keep_rule_secrets(imported: &mut [SiteRule], current: &[SiteRule]) {
    for rule in imported {
        let Some(old) = current.iter().find(|r| r.site == rule.site) else { continue };
        if rule.headers.is_empty() {
            rule.headers = old.headers.clone();
        }
        if let (Some(new), Some(old)) = (&mut rule.proxy, &old.proxy) {
            keep_proxy_secrets(new, old);
        }
    }
}

/// Put back what the export left out, from the download already here.
fn keep_download_secrets(imported: &mut Download, current: &Download) {
    if imported.url == strip_url_login(&current.url) {
        imported.url = current.url.clone();
    }
    if let (Some(new), Some(old)) = (&imported.final_url, &current.final_url) {
        if *new == strip_url_login(old) {
            imported.final_url = Some(old.clone());
        }
    }
    if imported.cookies.is_none() && same_origin(&imported.url, &current.url) {
        imported.cookies = current.cookies.clone();
    }
}

/// Put back the proxy sign-in, if the file names the same proxy.
fn keep_proxy_secrets(imported: &mut ProxySettings, current: &ProxySettings) {
    let bare = |address: &Option<String>| strip_proxy_login(address.as_deref().unwrap_or_default());
    let same = bare(&imported.http_proxy) == bare(&current.http_proxy)
        && bare(&imported.https_proxy) == bare(&current.https_proxy);
    if !same || imported.username.is_some() || imported.password.is_some() {
        return;
    }
    imported.username = current.username.clone();
    imported.password = current.password.clone();
    for (new, old) in [
        (&mut imported.http_proxy, &current.http_proxy),
        (&mut imported.https_proxy, &current.https_proxy),
    ] {
        // An address that brought its own sign-in keeps it.
        if !new.as_deref().unwrap_or_default().contains('@') {
            *new = old.clone();
        }
    }
}

/// What [`FDownlyCore::import_data`] did.
#[derive(Debug, Default)]
pub struct ImportReport {
    pub downloads: usize,
    pub queues: usize,
    /// Queues of the file that run a command when they are done (name and
    /// command). Unless allowed, they were imported without it.
    pub commands: Vec<(String, String)>,
}

impl FDownlyCore {
    /// All downloads, queues and settings as JSON, without passwords or cookies.
    pub async fn export_data(&self) -> Result<String, FDownlyError> {
        let downloads: Vec<Download> =
            self.get_all_downloads().await?.iter().map(download_without_secrets).collect();
        let data = serde_json::json!({
            "version": 2,
            "downloads": downloads,
            "queues": self.get_queues().await,
            "settings": settings_without_secrets(&self.get_settings().await),
        });
        serde_json::to_string_pretty(&data).map_err(|e| FDownlyError::Serialization(e.to_string()))
    }

    /// Import a file written by [`Self::export_data`], also by older versions
    /// (those hold cookies and the proxy sign-in, which are then used).
    ///
    /// A queue can run a command when it is done. One from a file is only
    /// kept with `allow_commands`, or when the queue here has it already.
    pub async fn import_data(&self, json: &str, allow_commands: bool) -> Result<ImportReport, FDownlyError> {
        let mut report = ImportReport::default();
        let data: serde_json::Value =
            serde_json::from_str(json).map_err(|e| FDownlyError::Serialization(e.to_string()))?;
        let db = self.download_manager.db();

        if let Some(downloads) = data.get("downloads").and_then(|d| d.as_array()) {
            for value in downloads {
                let Ok(mut download) = serde_json::from_value::<Download>(value.clone()) else {
                    continue;
                };
                // Leave one alone that is running; nothing runs an imported one.
                if self.transferring_ids().await.contains(&download.id) {
                    continue;
                }
                if download.status == DownloadStatus::Downloading {
                    download.status = DownloadStatus::Paused;
                }
                report.downloads += 1;
                if let Some(current) = db.load_download(download.id).await? {
                    keep_download_secrets(&mut download, &current);
                }
                db.upsert_download(&download).await?;
                // Upsert keeps an existing row's queue; apply the imported one explicitly.
                db.set_download_queue(&[download.id], download.queue_id).await?;
                if download.torrent.is_some() {
                    // Resumes from the magnet link (the .torrent copy is not exported).
                    db.set_torrent(download.id, download.torrent.as_ref()).await?;
                }
            }
        }

        if let Some(queues) = data.get("queues").and_then(|q| q.as_array()) {
            for value in queues {
                let Ok(mut queue) = serde_json::from_value::<Queue>(value.clone()) else { continue };
                if let PostAction::RunCommand(command) = &queue.post_action {
                    let current = self.queue_manager.get_queue(queue.id).await.map(|q| q.post_action);
                    let known = matches!(&current, Some(PostAction::RunCommand(c)) if c == command);
                    if !known {
                        report.commands.push((queue.name.clone(), command.clone()));
                        if !allow_commands {
                            queue.post_action = PostAction::None;
                        }
                    }
                }
                self.storage.save_queue(&queue).await?;
                self.queue_manager.insert_queue(queue).await;
                report.queues += 1;
            }
        }

        if let Some(value) = data.get("settings") {
            if let Ok(mut settings) = serde_json::from_value::<Settings>(value.clone()) {
                let current = self.get_settings().await;
                keep_proxy_secrets(&mut settings.proxy, &current.proxy);
                if value.get("site_rules").is_none() {
                    // From before there were rules.
                    settings.site_rules = current.site_rules;
                } else {
                    keep_rule_secrets(&mut settings.site_rules, &current.site_rules);
                }
                self.update_settings(settings).await?;
            }
        }

        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemoryStore;
    use std::sync::Arc;
    use uuid::Uuid;

    async fn core() -> (FDownlyCore, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("fdownly-export-{}", Uuid::new_v4()));
        (FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new())).await.unwrap(), dir)
    }

    /// One download and a proxy, with a secret in every place that can hold one.
    async fn with_secrets() -> (FDownlyCore, std::path::PathBuf, Download) {
        let (core, dir) = core().await;
        let mut d = Download::new("https://me:s3cret-a@example.com/f.zip".into(), dir.clone(), Uuid::nil());
        d.filename = "f.zip".into();
        d.final_url = Some("https://me:s3cret-b@cdn.example.com/f.zip".into());
        d.cookies = Some("sid=s3cret-c".into());
        d.error = Some("could not read https://me:s3cret-a@example.com/f.zip".into());
        core.download_manager.db().upsert_download(&d).await.unwrap();
        let mut s = core.get_settings().await;
        s.proxy.mode = "manual".into();
        s.proxy.http_proxy = Some("http://me:s3cret-d%2F@proxy.test:8080".into());
        s.proxy.https_proxy = Some("me:s3cret-e@proxy.test:8080".into());
        s.proxy.username = Some("s3cret-user".into());
        s.proxy.password = Some("s3cret-f".into());
        core.update_settings(s).await.unwrap();
        (core, dir, d)
    }

    /// The browser extension follows the language through this signal.
    #[tokio::test]
    async fn an_import_announces_the_saved_settings() {
        let (core, _dir, _) = with_secrets().await;
        let mut settings = core.get_settings().await;
        settings.language = "fa".into();
        let mut saved = core.settings_saved();
        assert!(!saved.has_changed().unwrap());
        let data = serde_json::json!({ "settings": settings });
        core.import_data(&data.to_string(), false).await.unwrap();
        assert!(saved.has_changed().unwrap());
        saved.borrow_and_update();
        assert_eq!(core.get_settings().await.language, "fa");
    }

    #[tokio::test]
    async fn export_has_no_secrets() {
        let (core, dir, _) = with_secrets().await;
        let json = core.export_data().await.unwrap();
        assert!(!json.contains("s3cret"), "{json}");
        assert!(json.contains("https://example.com/f.zip") && json.contains("http://proxy.test:8080"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn importing_an_export_keeps_the_secrets_already_here() {
        let (core, dir, d) = with_secrets().await;
        let proxy = core.get_settings().await.proxy;
        let json = core.export_data().await.unwrap();
        core.import_data(&json, false).await.unwrap();
        let after = core.get_download(d.id).await.unwrap();
        assert_eq!((after.url, after.final_url, after.cookies), (d.url, d.final_url, d.cookies));
        let p = core.get_settings().await.proxy;
        assert_eq!((p.http_proxy, p.https_proxy), (proxy.http_proxy, proxy.https_proxy));
        assert_eq!((p.username, p.password), (proxy.username, proxy.password));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_file_cannot_send_kept_secrets_elsewhere() {
        let (core, dir, d) = with_secrets().await;
        let json = core
            .export_data()
            .await
            .unwrap()
            .replace("https://example.com", "https://other.test")
            .replace("proxy.test", "other-proxy.test");
        core.import_data(&json, false).await.unwrap();
        assert_eq!(core.get_download(d.id).await.unwrap().cookies, None);
        let p = core.get_settings().await.proxy;
        assert_eq!((p.username, p.password), (None, None));
        assert!(!p.http_proxy.unwrap().contains("s3cret"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn older_files_with_secrets_still_import() {
        let (source, dir_a, d) = with_secrets().await;
        let old = serde_json::json!({
            "version": 2,
            "downloads": source.get_all_downloads().await.unwrap(),
            "queues": source.get_queues().await,
            "settings": source.get_settings().await,
        });
        let (target, dir_b) = core().await;
        target.import_data(&old.to_string(), false).await.unwrap();
        assert_eq!(target.get_download(d.id).await.unwrap().cookies, d.cookies);
        assert_eq!(target.get_settings().await.proxy.password.as_deref(), Some("s3cret-f"));
        let _ = std::fs::remove_dir_all(dir_a);
        let _ = std::fs::remove_dir_all(dir_b);
    }
}

/// A queue that runs a command needs a yes; other queues appear right away.
#[cfg(test)]
#[tokio::test]
async fn imported_commands_need_permission() {
    let dir = std::env::temp_dir().join(format!("fdownly-import-{}", uuid::Uuid::new_v4()));
    let secrets = std::sync::Arc::new(crate::secrets::MemoryStore::new());
    let core = FDownlyCore::with_secret_store(dir.clone(), secrets).await.unwrap();
    let mut queue = Queue::new("Videos".into());
    queue.post_action = PostAction::RunCommand("calc".into());
    let json = serde_json::json!({ "queues": [&queue] }).to_string();
    let command = |q: Option<Queue>| match q.expect("queue is there without a restart").post_action {
        PostAction::RunCommand(c) => Some(c),
        _ => None,
    };

    let report = core.import_data(&json, false).await.unwrap();
    assert_eq!(report.commands, [("Videos".to_string(), "calc".to_string())]);
    assert_eq!(command(core.queue_manager.get_queue(queue.id).await), None);

    core.import_data(&json, true).await.unwrap();
    assert_eq!(command(core.queue_manager.get_queue(queue.id).await).as_deref(), Some("calc"));
    // Already here: nothing new to allow.
    assert!(core.import_data(&json, false).await.unwrap().commands.is_empty());
    assert_eq!(command(core.queue_manager.get_queue(queue.id).await).as_deref(), Some("calc"));
    let _ = std::fs::remove_dir_all(dir);
}
