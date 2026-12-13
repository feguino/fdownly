//! Saved logins (issue #4): HTTP Basic credentials scoped to one site, with
//! the password in the OS credential store.
//!
//! - The UI never receives a password: every credential it gets has an empty
//!   `password`. Saving with an empty password keeps the stored one.
//! - When the OS store works, the database row keeps no password
//!   (`secret_location = 'keyring'`). When it does not, the password stays in
//!   the database and `stored_securely` is false, so the UI can say so.
//! - Passwords saved by older versions are moved to the store at startup.

use crate::error::FDownlyError;
use crate::secrets::{self, login_key};
use crate::FDownlyCore;
use fdownly_types::SiteCredential;
use uuid::Uuid;

fn redacted(mut c: SiteCredential) -> SiteCredential {
    c.password = String::new();
    c
}

impl FDownlyCore {
    /// Whether passwords can go to the OS credential store on this system.
    pub async fn secret_store_available(&self) -> bool {
        secrets::run(&self.secrets, |s| s.available()).await
    }

    /// All saved logins, without passwords.
    pub async fn get_all_credentials(&self) -> Result<Vec<SiteCredential>, FDownlyError> {
        Ok(self.download_manager.db().load_all_credentials().await?.into_iter().map(redacted).collect())
    }

    /// One saved login, without its password.
    pub async fn get_credential(&self, id: Uuid) -> Result<SiteCredential, FDownlyError> {
        self.download_manager.db().load_credential(id).await?.map(redacted).ok_or(FDownlyError::NotFound(id))
    }

    /// The password of a saved login, wherever it is kept.
    async fn credential_password(&self, c: &SiteCredential) -> Option<String> {
        if !c.stored_securely {
            return Some(c.password.clone()).filter(|p| !p.is_empty());
        }
        let key = login_key(c.id);
        match secrets::run(&self.secrets, move |s| s.get(&key)).await {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("Could not read the password of a saved login from the credential store: {e}");
                None
            }
        }
    }

    /// Add or update a saved login. An empty password keeps the saved one.
    /// Returns it without the password.
    pub async fn upsert_credential(&self, mut credential: SiteCredential) -> Result<SiteCredential, FDownlyError> {
        let db = self.download_manager.db();
        credential.domain = SiteCredential::normalize_domain(&credential.domain)
            .ok_or_else(|| FDownlyError::InvalidOperation(format!("\"{}\" is not a site name", credential.domain)))?;
        credential.username = credential.username.trim().to_string();
        if credential.username.is_empty() {
            return Err(FDownlyError::InvalidOperation("Enter a user name".into()));
        }
        let existing = db.load_credential(credential.id).await?;
        let password = if credential.password.is_empty() {
            match &existing {
                Some(e) => self.credential_password(e).await,
                None => None,
            }
            .ok_or_else(|| FDownlyError::InvalidOperation("Enter a password".into()))?
        } else {
            std::mem::take(&mut credential.password)
        };
        if let Some(e) = &existing {
            credential.created_at = e.created_at;
            credential.last_used_at = e.last_used_at;
        }

        let key = login_key(credential.id);
        let pw = password.clone();
        let stored = secrets::run(&self.secrets, move |s| s.available() && s.set(&key, &pw).is_ok()).await;
        if stored {
            credential.stored_securely = true;
            credential.password = String::new();
        } else {
            // No credential store: keep it in the database (the UI warns).
            credential.stored_securely = false;
            credential.password = password;
        }
        db.upsert_credential(&credential).await?;
        Ok(redacted(credential))
    }

    /// Delete a saved login and its stored password.
    pub async fn delete_credential(&self, id: Uuid) -> Result<(), FDownlyError> {
        self.download_manager.db().delete_credential(id).await?;
        let key = login_key(id);
        if let Err(e) = secrets::run(&self.secrets, move |s| if s.available() { s.delete(&key) } else { Ok(()) }).await {
            tracing::warn!("Could not delete a saved login's password from the credential store: {e}");
        }
        Ok(())
    }

    /// (user, password) for a download URL: the most specific enabled saved
    /// login whose site matches the URL's host (and scheme, and port).
    pub(crate) async fn find_credentials_for_download(&self, url: &str) -> Option<(String, String)> {
        let db = self.download_manager.db();
        let mut matching = match db.find_credentials_for_url(url).await {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("Failed to look up saved logins: {e}");
                return None;
            }
        };
        matching.sort_by_key(|c| std::cmp::Reverse(c.specificity()));
        for cred in matching {
            if let Some(password) = self.credential_password(&cred).await {
                let db = db.clone();
                tokio::spawn(async move {
                    let _ = db.touch_credential(cred.id).await;
                });
                return Some((cred.username, password));
            }
        }
        None
    }

    /// Move passwords kept in the database (older versions, or saved while
    /// the store was unavailable) to the OS store. A row is cleared only
    /// after the stored value reads back the same.
    pub(crate) fn spawn_credential_migration(&self) {
        let core = self.clone();
        tokio::spawn(async move {
            if let Err(e) = core.migrate_credentials().await {
                tracing::warn!("Could not move saved-login passwords to the credential store: {e}");
            }
        });
    }

    pub(crate) async fn migrate_credentials(&self) -> Result<usize, FDownlyError> {
        if !self.secret_store_available().await {
            return Ok(0);
        }
        let db = self.download_manager.db();
        let mut moved = 0;
        for mut c in db.load_all_credentials().await? {
            if c.stored_securely || c.password.is_empty() {
                continue;
            }
            let key = login_key(c.id);
            let pw = c.password.clone();
            let ok = secrets::run(&self.secrets, move |s| {
                s.set(&key, &pw).is_ok() && s.get(&key).ok().flatten().as_deref() == Some(pw.as_str())
            })
            .await;
            if ok {
                c.password = String::new();
                c.stored_securely = true;
                db.upsert_credential(&c).await?;
                moved += 1;
            }
        }
        if moved > 0 {
            tracing::info!("Moved {moved} saved-login password(s) to the system credential store");
        }
        Ok(moved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::{MemoryStore, SecretStore};
    use std::sync::Arc;

    async fn core_with(store: Arc<dyn SecretStore>) -> (FDownlyCore, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("fdownly-cred-{}", Uuid::new_v4()));
        (FDownlyCore::with_secret_store(dir.join("data"), store).await.unwrap(), dir)
    }

    fn login(domain: &str, user: &str, pw: &str) -> SiteCredential {
        SiteCredential::new(domain.into(), user.into(), pw.into())
    }

    #[test]
    fn sites_are_scoped() {
        let c = |d: &str| login(d, "u", "p");
        assert!(c("example.com").matches_url("https://example.com/a"));
        assert!(!c("example.com").matches_url("https://cdn.example.com/a"), "a plain host is that host only");
        assert!(!c("example.com").matches_url("https://example.com.evil.net/a"));
        assert!(!c("example.com").matches_url("https://notexample.com/a"));
        assert!(c("*.example.com").matches_url("https://cdn.example.com/a"));
        assert!(!c("*.example.com").matches_url("https://example.com/a"), "a wildcard is subdomains only");
        assert!(c("example.com:8443").matches_url("https://example.com:8443/a"));
        assert!(!c("example.com:8443").matches_url("https://example.com/a"));
        assert!(c("https://Example.com/files/").matches_url("https://example.com/x"), "typed as a URL");
        let mut https_only = c("example.com");
        https_only.protocol = "https".into();
        assert!(!https_only.matches_url("http://example.com/a"));
        assert_eq!(SiteCredential::normalize_domain("https://user@Example.COM:8080/x?y"), Some("example.com:8080".into()));
        assert_eq!(SiteCredential::normalize_domain("*.example.com"), Some("*.example.com".into()));
        assert_eq!(SiteCredential::normalize_domain("exa mple.com"), None);
        assert_eq!(SiteCredential::normalize_domain("*"), None);
        assert_eq!(SiteCredential::normalize_domain(""), None);
    }

    #[tokio::test]
    async fn passwords_live_in_the_store_and_never_reach_the_ui() {
        let store = Arc::new(MemoryStore::new());
        let (core, dir) = core_with(store.clone()).await;
        let saved = core.upsert_credential(login("files.example.com", "ann", "s3cret")).await.unwrap();
        assert!(saved.stored_securely);
        assert!(saved.password.is_empty());
        assert_eq!(store.get(&login_key(saved.id)).unwrap().as_deref(), Some("s3cret"));
        let row = core.download_manager.db().load_credential(saved.id).await.unwrap().unwrap();
        assert!(row.password.is_empty(), "nothing in the database");
        assert!(core.get_all_credentials().await.unwrap().iter().all(|c| c.password.is_empty()));
        assert_eq!(
            core.find_credentials_for_download("https://files.example.com/a.zip").await,
            Some(("ann".into(), "s3cret".into()))
        );
        assert_eq!(core.find_credentials_for_download("https://other.example.com/a.zip").await, None);

        // Editing without a password keeps it; with one replaces it.
        let mut edit = saved.clone();
        edit.username = "bob".into();
        core.upsert_credential(edit.clone()).await.unwrap();
        assert_eq!(
            core.find_credentials_for_download("https://files.example.com/a").await,
            Some(("bob".into(), "s3cret".into()))
        );
        edit.password = "new".into();
        core.upsert_credential(edit).await.unwrap();
        assert_eq!(store.get(&login_key(saved.id)).unwrap().as_deref(), Some("new"));

        core.delete_credential(saved.id).await.unwrap();
        assert_eq!(store.get(&login_key(saved.id)).unwrap(), None);
        assert!(core.upsert_credential(login("x.example", "u", "")).await.is_err(), "a new login needs a password");
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_most_specific_login_wins() {
        let (core, dir) = core_with(Arc::new(MemoryStore::new())).await;
        core.upsert_credential(login("*.example.com", "wild", "1")).await.unwrap();
        core.upsert_credential(login("a.example.com", "exact", "2")).await.unwrap();
        assert_eq!(core.find_credentials_for_download("https://a.example.com/f").await.unwrap().0, "exact");
        assert_eq!(core.find_credentials_for_download("https://b.example.com/f").await.unwrap().0, "wild");
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn without_a_store_passwords_stay_in_the_database_and_move_later() {
        let dir = std::env::temp_dir().join(format!("fdownly-cred-{}", Uuid::new_v4()));
        let core = FDownlyCore::with_secret_store(dir.join("data"), Arc::new(MemoryStore::unavailable())).await.unwrap();
        let saved = core.upsert_credential(login("example.com", "u", "pw")).await.unwrap();
        assert!(!saved.stored_securely);
        assert!(saved.password.is_empty(), "still not sent to the UI");
        assert_eq!(core.find_credentials_for_download("https://example.com/f").await, Some(("u".into(), "pw".into())));
        drop(core);
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;

        // Next start with a working store: the password moves out of the database.
        let store = Arc::new(MemoryStore::new());
        let core = FDownlyCore::with_secret_store(dir.join("data"), store.clone()).await.unwrap();
        core.migrate_credentials().await.unwrap();
        let row = core.download_manager.db().load_credential(saved.id).await.unwrap().unwrap();
        assert!(row.stored_securely && row.password.is_empty());
        assert_eq!(store.get(&login_key(saved.id)).unwrap().as_deref(), Some("pw"));
        assert_eq!(core.find_credentials_for_download("https://example.com/f").await, Some(("u".into(), "pw".into())));
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }

    async fn values(core: &FDownlyCore, key: &str) -> Vec<String> {
        core.password_candidates(key).await.into_iter().map(|c| c.value).collect()
    }

    #[tokio::test]
    async fn saved_archive_passwords_can_be_added_seen_edited_and_deleted() {
        let (core, dir) = core_with(Arc::new(MemoryStore::new())).await;
        assert!(core.save_archive_password(None, "x", Some(String::new())).await.is_err(), "needs a password");
        let key = core.save_archive_password(None, " Forum ", Some("one".into())).await.unwrap();
        assert_eq!(core.remembered_archive_passwords().await.unwrap(), [(key.clone(), "Forum".to_string())]);
        assert_eq!(core.reveal_archive_password(&key).await.unwrap(), "one");

        core.save_archive_password(Some(key.clone()), "Site", None).await.unwrap();
        assert_eq!(core.reveal_archive_password(&key).await.unwrap(), "one", "empty keeps the password");
        core.save_archive_password(Some(key.clone()), "Site", Some("two".into())).await.unwrap();
        core.set_archive_password("set-a", Some("typed".into()), false).await.unwrap();
        assert_eq!(values(&core, "set-a").await, ["typed", "two"], "the archive's own password goes first");

        core.forget_archive_password(&key).await.unwrap();
        assert!(core.reveal_archive_password(&key).await.is_err());
        assert!(core.save_archive_password(Some(key), "gone", Some("x".into())).await.is_err());
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn archive_passwords_can_be_remembered_and_forgotten() {
        let store = Arc::new(MemoryStore::new());
        let (core, dir) = core_with(store.clone()).await;
        core.set_archive_password("set-a", Some("zip-pw".into()), false).await.unwrap();
        assert!(core.remembered_archive_passwords().await.unwrap().is_empty(), "session only");
        core.set_archive_password("set-b", Some("rar-pw".into()), true).await.unwrap();
        assert_eq!(store.get(&secrets::archive_key("set-b")).unwrap().as_deref(), Some("rar-pw"));
        core.extraction.passwords.lock().clear(); // as after a restart
        assert_eq!(values(&core, "set-b").await, ["rar-pw"]);
        assert_eq!(values(&core, "other").await, ["rar-pw"], "saved passwords are tried on every archive");
        core.set_archive_password("set-b", None, false).await.unwrap();
        assert!(values(&core, "set-b").await.is_empty());
        assert_eq!(store.get(&secrets::archive_key("set-b")).unwrap(), None);
        drop(core);
        let _ = std::fs::remove_dir_all(dir);

        let (core, dir) = core_with(Arc::new(MemoryStore::unavailable())).await;
        assert!(core.set_archive_password("k", Some("p".into()), true).await.is_err(), "no store: say so");
        drop(core);
        let _ = std::fs::remove_dir_all(dir);
    }
}
