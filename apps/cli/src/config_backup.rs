use anyhow::{ensure, Result};
use fdownly_types::Settings;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 1024 * 1024;

// Explicitly export portable preferences. Proxy URLs can contain embedded
// credentials, and start_on_boot belongs to the current installation.
const KEYS: &[&str] = &[
    "default_download_path",
    "max_concurrent_downloads",
    "default_segments",
    "global_speed_limit",
    "theme",
    "dev_mode",
    "minimize_to_tray",
    "browser_integration_port",
    "remember_last_path",
    "max_retries",
    "retry_delay_seconds",
    "temp_storage",
    "language",
    "font",
    "connection_limits",
    "start_hidden",
    "keep_awake",
    "keep_awake_on_battery",
];

#[derive(Serialize, Deserialize)]
struct Backup {
    version: u32,
    settings: Map<String, Value>,
}

impl Backup {
    fn from_settings(settings: &Settings) -> Result<Self> {
        let mut settings = serde_json::to_value(settings)?;
        let settings = settings
            .as_object_mut()
            .expect("Settings serializes as an object");
        settings.retain(|key, _| KEYS.contains(&key.as_str()));
        Ok(Self {
            version: VERSION,
            settings: std::mem::take(settings),
        })
    }

    fn restore(self, current: &Settings) -> Result<Settings> {
        ensure!(
            self.version == VERSION,
            "Unsupported settings backup version {}",
            self.version
        );
        ensure!(
            self.settings.len() == KEYS.len()
                && KEYS.iter().all(|key| self.settings.contains_key(*key)),
            "Invalid settings backup fields"
        );
        let mut settings = serde_json::to_value(current)?;
        settings
            .as_object_mut()
            .expect("Settings serializes as an object")
            .extend(self.settings);
        Ok(serde_json::from_value(settings)?)
    }
}

pub async fn write(path: &Path, settings: &Settings) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(&Backup::from_settings(settings)?)?;
    ensure!(
        bytes.len() as u64 <= MAX_BYTES,
        "Settings backup exceeds 1 MiB"
    );
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .await?;
    file.write_all(&bytes).await?;
    file.sync_all().await?;
    Ok(())
}

pub async fn read(path: &Path, current: &Settings) -> Result<Settings> {
    let mut bytes = Vec::new();
    tokio::fs::File::open(path)
        .await?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .await?;
    ensure!(
        bytes.len() as u64 <= MAX_BYTES,
        "Settings backup exceeds 1 MiB"
    );
    serde_json::from_slice::<Backup>(&bytes)?.restore(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_excludes_proxy_secrets_and_preserves_local_settings_on_restore() {
        let mut source = Settings {
            language: "ru".into(),
            ..Settings::default()
        };
        source.proxy.password = Some("source-password".into());
        source.proxy.http_proxy = Some("http://user:embedded-secret@example.test".into());
        let backup = Backup::from_settings(&source).unwrap();
        let json = serde_json::to_string(&backup).unwrap();
        assert!(!json.contains("proxy"));
        assert!(!json.contains("source-password"));
        assert!(!json.contains("embedded-secret"));

        let mut target = Settings {
            start_on_boot: true,
            ..Settings::default()
        };
        target.proxy.password = Some("local-password".into());
        let restored = backup.restore(&target).unwrap();
        assert_eq!(restored.language, "ru");
        assert!(restored.start_on_boot);
        assert_eq!(restored.proxy.password, target.proxy.password);
    }

    #[test]
    fn rejects_unknown_versions_and_injected_proxy_configuration() {
        let current = Settings::default();
        let mut backup = Backup::from_settings(&current).unwrap();
        backup.version += 1;
        assert!(backup.restore(&current).is_err());

        let mut backup = Backup::from_settings(&current).unwrap();
        backup.settings.insert("proxy".into(), Value::Null);
        assert!(backup.restore(&current).is_err());
    }
}
