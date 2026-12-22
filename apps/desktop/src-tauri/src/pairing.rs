//! Browser extension pairing.
//!
//! The integration server only serves callers that present the pairing token.
//! The token is 256 random bits kept in `browser-pairing.json` in the app data
//! directory; it is never logged and never sent anywhere except to the
//! extension, once, when the user pairs it.
//!
//! Pairing: the user clicks "Pair browser" in Settings, which creates a short
//! one-time code (valid for [`CODE_TTL`], [`MAX_CODE_ATTEMPTS`] wrong guesses).
//! The extension's options page sends the code to `POST /pair` and receives
//! the token. Revoking replaces the token, so every paired browser must pair
//! again.
//!
//! The extension can also get the token without a code, through native
//! messaging (`native_host.rs`). The app then learns of the pairing when the
//! token is first used.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const CODE_TTL: Duration = Duration::from_secs(5 * 60);
pub const MAX_CODE_ATTEMPTS: u32 = 5;
const FILE_NAME: &str = "browser-pairing.json";
/// Crockford base32: no I, L, O or U. Typed O/I/L are read as 0/1/1.
const CODE_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Stored {
    token: String,
    /// Unix seconds of the last successful pairing; `None` = never paired.
    paired_at: Option<u64>,
}

struct PendingCode {
    code: String,
    expires: Instant,
    failures: u32,
}

struct Inner {
    stored: Stored,
    code: Option<PendingCode>,
}

/// What Settings shows. Never contains the token.
#[derive(Debug, Clone, Serialize)]
pub struct PairingStatus {
    pub paired: bool,
    pub paired_at: Option<u64>,
}

/// A code the user types into the extension.
#[derive(Debug, Clone, Serialize)]
pub struct PairingCode {
    /// Formatted for display, e.g. `K7QM-2XPA`.
    pub code: String,
    pub expires_in_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedeemError {
    /// No code is active (never created, expired, used, or too many guesses).
    NoActiveCode,
    WrongCode,
}

type Listener = Box<dyn Fn(PairingStatus) + Send + Sync>;

pub struct Pairing {
    path: Option<PathBuf>,
    inner: Mutex<Inner>,
    /// Told when a browser pairs without a code.
    listener: Mutex<Option<Listener>>,
}

/// The saved token, without making one: for the native messaging host, which
/// runs beside the app and must not replace the token it uses.
pub fn read_token(dir: &Path) -> Option<String> {
    let bytes = std::fs::read(dir.join(FILE_NAME)).ok()?;
    let stored: Stored = serde_json::from_slice(&bytes).ok()?;
    is_valid_token(&stored.token).then_some(stored.token)
}

impl Pairing {
    /// Load the token from `dir`, creating one on first run.
    pub fn load(dir: &Path) -> Self {
        let path = dir.join(FILE_NAME);
        let stored = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Stored>(&bytes).ok())
            .filter(|s| is_valid_token(&s.token));
        let fresh = stored.is_none();
        let stored = stored.unwrap_or_else(|| Stored { token: new_token(), paired_at: None });
        let pairing = Self { path: Some(path), inner: Mutex::new(Inner { stored, code: None }), listener: Mutex::new(None) };
        if fresh {
            pairing.save();
        }
        pairing
    }

    /// In-memory pairing for tests.
    #[cfg(test)]
    pub fn ephemeral() -> Self {
        Self {
            path: None,
            inner: Mutex::new(Inner { stored: Stored { token: new_token(), paired_at: None }, code: None }),
            listener: Mutex::new(None),
        }
    }

    #[cfg(test)]
    pub fn token_for_tests(&self) -> String {
        self.lock().stored.token.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self) {
        let Some(path) = &self.path else { return };
        let json = match serde_json::to_vec_pretty(&self.lock().stored) {
            Ok(json) => json,
            Err(_) => return,
        };
        if let Err(e) = write_private(path, &json) {
            tracing::error!("Could not save browser pairing state: {}", e);
        }
    }

    /// Constant-time comparison with the current token.
    pub fn verify_token(&self, presented: &str) -> bool {
        let inner = self.lock();
        constant_time_eq(presented.as_bytes(), inner.stored.token.as_bytes())
    }

    pub fn status(&self) -> PairingStatus {
        let inner = self.lock();
        PairingStatus { paired: inner.stored.paired_at.is_some(), paired_at: inner.stored.paired_at }
    }

    /// Create a new one-time code, replacing any active one.
    pub fn start_code(&self) -> PairingCode {
        let code = new_code();
        self.lock().code = Some(PendingCode { code: code.clone(), expires: Instant::now() + CODE_TTL, failures: 0 });
        PairingCode { code: format!("{}-{}", &code[..4], &code[4..]), expires_in_secs: CODE_TTL.as_secs() }
    }

    pub fn cancel_code(&self) {
        self.lock().code = None;
    }

    /// Exchange a code for the token. The code works once.
    pub fn redeem(&self, presented: &str) -> Result<String, RedeemError> {
        let normalized: String = presented
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| match c.to_ascii_uppercase() {
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            })
            .collect();
        let token = {
            let mut inner = self.lock();
            let Some(pending) = inner.code.as_mut() else { return Err(RedeemError::NoActiveCode) };
            if Instant::now() >= pending.expires {
                inner.code = None;
                return Err(RedeemError::NoActiveCode);
            }
            if !constant_time_eq(normalized.as_bytes(), pending.code.as_bytes()) {
                pending.failures += 1;
                if pending.failures >= MAX_CODE_ATTEMPTS {
                    inner.code = None;
                }
                return Err(RedeemError::WrongCode);
            }
            inner.code = None;
            inner.stored.paired_at = Some(unix_now());
            inner.stored.token.clone()
        };
        self.save();
        Ok(token)
    }

    pub fn on_paired(&self, listener: impl Fn(PairingStatus) + Send + Sync + 'static) {
        *self.listener.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(listener));
    }

    /// The token was used: a browser that got it without a code is paired too.
    pub fn note_used(&self) {
        {
            let mut inner = self.lock();
            if inner.stored.paired_at.is_some() {
                return;
            }
            inner.stored.paired_at = Some(unix_now());
        }
        self.save();
        if let Some(listener) = self.listener.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            listener(self.status());
        }
    }

    /// Replace the token: every paired browser loses access.
    pub fn revoke(&self) {
        {
            let mut inner = self.lock();
            inner.stored = Stored { token: new_token(), paired_at: None };
            inner.code = None;
        }
        self.save();
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::getrandom(&mut bytes).expect("OS random number generator unavailable");
    bytes
}

fn new_token() -> String {
    random_bytes::<32>().iter().map(|b| format!("{:02x}", b)).collect()
}

fn is_valid_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

/// 8 symbols from a 32-symbol alphabet: 40 bits. `b % 32` is unbiased for bytes.
fn new_code() -> String {
    random_bytes::<8>().iter().map(|b| CODE_ALPHABET[(b % 32) as usize] as char).collect()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Write through a temp file so a crash never leaves a half-written token.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))?;
    }
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_redeems_once_and_marks_paired() {
        let p = Pairing::ephemeral();
        assert!(!p.status().paired);
        let code = p.start_code();
        assert_eq!(code.code.len(), 9);
        // Case and separators do not matter.
        let typed: String = code.code.to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l");
        let token = p.redeem(&typed).unwrap();
        assert!(p.verify_token(&token));
        assert!(p.status().paired);
        assert_eq!(p.redeem(&code.code), Err(RedeemError::NoActiveCode));
    }

    #[test]
    fn wrong_guesses_burn_the_code() {
        let p = Pairing::ephemeral();
        let code = p.start_code();
        for _ in 0..MAX_CODE_ATTEMPTS {
            assert_eq!(p.redeem("AAAA-AAAA"), Err(RedeemError::WrongCode));
        }
        assert_eq!(p.redeem(&code.code), Err(RedeemError::NoActiveCode));
    }

    #[test]
    fn no_code_means_no_pairing() {
        let p = Pairing::ephemeral();
        assert_eq!(p.redeem(""), Err(RedeemError::NoActiveCode));
        assert_eq!(p.redeem("ABCD-EFGH"), Err(RedeemError::NoActiveCode));
    }

    #[test]
    fn revoke_invalidates_the_token() {
        let p = Pairing::ephemeral();
        let token = p.redeem(&p.start_code().code).unwrap();
        p.revoke();
        assert!(!p.verify_token(&token));
        assert!(!p.status().paired);
    }

    #[test]
    fn using_the_token_marks_paired_once() {
        let p = Pairing::ephemeral();
        let told = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = told.clone();
        p.on_paired(move |status| {
            assert!(status.paired);
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
        p.note_used();
        p.note_used();
        assert!(p.status().paired);
        assert_eq!(told.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn read_token_never_creates_one() {
        let dir = std::env::temp_dir().join(format!("fdownly-pairing-{}", uuid::Uuid::new_v4()));
        assert_eq!(read_token(&dir), None);
        assert!(!dir.join(FILE_NAME).exists());
        let token = Pairing::load(&dir).token_for_tests();
        assert_eq!(read_token(&dir), Some(token));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn token_survives_restart_and_bad_files_are_replaced() {
        let dir = std::env::temp_dir().join(format!("fdownly-pairing-{}", uuid::Uuid::new_v4()));
        let first = Pairing::load(&dir);
        let token = first.redeem(&first.start_code().code).unwrap();
        let again = Pairing::load(&dir);
        assert!(again.verify_token(&token));
        assert!(again.status().paired);

        std::fs::write(dir.join(FILE_NAME), b"{\"token\":\"short\",\"paired_at\":null}").unwrap();
        let replaced = Pairing::load(&dir);
        assert!(!replaced.verify_token("short"));
        assert!(!replaced.status().paired);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
