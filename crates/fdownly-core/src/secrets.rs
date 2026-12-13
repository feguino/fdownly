//! Secret storage (issue #4).
//!
//! Saved-login passwords and remembered archive passwords go to the OS
//! credential store (Windows Credential Manager, macOS Keychain, Secret
//! Service on Linux). When none is available the caller decides what to do:
//! saved logins fall back to the app database and the UI says so; archive
//! passwords are then not remembered at all.
//!
//! Secrets are never logged. Login passwords are never sent to the UI; a saved
//! archive password is, only when the user asks to see it in Settings.

use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// Name of the entries in the OS store ("service" in keyring terms).
pub const SERVICE: &str = "FDownly";

pub trait SecretStore: Send + Sync {
    /// Whether secrets can be stored here at all (probed once).
    fn available(&self) -> bool;
    fn get(&self, key: &str) -> Result<Option<String>, String>;
    fn set(&self, key: &str, value: &str) -> Result<(), String>;
    /// Deleting a missing entry is not an error.
    fn delete(&self, key: &str) -> Result<(), String>;
}

/// The OS credential store.
pub struct KeyringStore {
    service: String,
    available: OnceLock<bool>,
}

impl KeyringStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self { service: service.into(), available: OnceLock::new() }
    }

    fn entry(&self, key: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(&self.service, key).map_err(|e| e.to_string())
    }
}

impl SecretStore for KeyringStore {
    fn available(&self) -> bool {
        *self.available.get_or_init(|| match self.entry("availability-check").and_then(|e| {
            e.get_password().map(|_| ()).or_else(|err| match err {
                keyring::Error::NoEntry => Ok(()),
                other => Err(other.to_string()),
            })
        }) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("The system credential store is not available: {e}");
                false
            }
        })
    }

    fn get(&self, key: &str) -> Result<Option<String>, String> {
        match self.entry(key)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        self.entry(key)?.set_password(value).map_err(|e| e.to_string())
    }

    fn delete(&self, key: &str) -> Result<(), String> {
        match self.entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// In-memory store: tests, and a stand-in that reports itself unavailable.
pub struct MemoryStore {
    map: Mutex<HashMap<String, String>>,
    available: bool,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self { map: Mutex::new(HashMap::new()), available: true }
    }

    /// A store that refuses everything, like a Linux desktop without a
    /// Secret Service.
    pub fn unavailable() -> Self {
        Self { map: Mutex::new(HashMap::new()), available: false }
    }
}

impl Default for MemoryStore {
    fn default() -> Self {
        Self::new()
    }
}

impl SecretStore for MemoryStore {
    fn available(&self) -> bool {
        self.available
    }
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        if !self.available {
            return Err("no secret store".into());
        }
        Ok(self.map.lock().get(key).cloned())
    }
    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        if !self.available {
            return Err("no secret store".into());
        }
        self.map.lock().insert(key.to_string(), value.to_string());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<(), String> {
        self.map.lock().remove(key);
        Ok(())
    }
}

/// The store a new core uses: the OS store, except in this crate's own
/// tests, which must never touch the user's real credential store.
pub fn default_store() -> Arc<dyn SecretStore> {
    if cfg!(test) || std::env::var_os("FDOWNLY_MEMORY_SECRETS").is_some() {
        Arc::new(MemoryStore::new())
    } else {
        Arc::new(KeyringStore::new(SERVICE))
    }
}

pub fn login_key(id: uuid::Uuid) -> String {
    format!("site-login:{id}")
}

pub fn archive_key(archive_key: &str) -> String {
    format!("archive:{archive_key}")
}

/// Blocking store calls off the async runtime (Secret Service talks D-Bus).
pub(crate) async fn run<T: Send + 'static>(
    store: &Arc<dyn SecretStore>,
    f: impl FnOnce(&dyn SecretStore) -> T + Send + 'static,
) -> T {
    let store = store.clone();
    tokio::task::spawn_blocking(move || f(store.as_ref())).await.expect("secret store task panicked")
}
