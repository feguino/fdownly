//! MEGA file links (`https://mega.nz/file/<handle>#<key>`).
//!
//! The link opens a web page; the file is stored encrypted. MEGA's API gives
//! its size, its encrypted attributes (the name) and an address that works for
//! a while. The key is only in the link and never leaves this computer.
//!
//! The file is AES-128 in counter mode, so any byte range can be decrypted on
//! its own: segments, pause and resume work as for other downloads. The link
//! also holds a checksum (a CBC-MAC) of the whole file.

use super::SharedFile;
use crate::error::FDownlyError;
use aes::cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
use aes::Aes128;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

pub(super) const SITE: &str = "MEGA";
pub(super) const API: &str = "https://g.api.mega.co.nz/cs";

/// Storage servers answer this when the free transfer limit is used up.
pub(crate) const QUOTA_STATUS: u16 = 509;

type Block = [u8; 16];

fn xor(block: &mut Block, other: &[u8]) {
    block.iter_mut().zip(other).for_each(|(a, b)| *a ^= b);
}

fn error(message: impl Into<String>) -> FDownlyError {
    FDownlyError::Share(SITE, message.into())
}

pub(crate) fn quota_error(seconds_left: Option<u64>) -> FDownlyError {
    let when = match seconds_left.filter(|&s| s > 0).map(|s| s.div_ceil(60)) {
        Some(1) => "in 1 minute".to_string(),
        Some(minutes) if minutes < 120 => format!("in {minutes} minutes"),
        Some(minutes) => format!("in {} hours", minutes.div_ceil(60)),
        None => "later".to_string(),
    };
    error(format!("its free transfer limit is used up. Try again {when}"))
}

/// Decrypts any part of one file.
#[derive(Clone)]
pub struct Cipher {
    aes: Aes128,
    nonce: [u8; 8],
}

impl Cipher {
    /// Decrypt (or encrypt) `data`, which starts at byte `offset` of the file.
    pub fn apply(&self, offset: u64, data: &mut [u8]) {
        const BATCH: usize = 64;
        let mut index = offset / 16;
        let mut skip = (offset % 16) as usize;
        let mut done = 0;
        while done < data.len() {
            let count = (skip + data.len() - done).div_ceil(16).min(BATCH);
            let mut stream = [GenericArray::from([0u8; 16]); BATCH];
            for block in &mut stream[..count] {
                block[..8].copy_from_slice(&self.nonce);
                block[8..].copy_from_slice(&index.to_be_bytes());
                index = index.wrapping_add(1);
            }
            self.aes.encrypt_blocks(&mut stream[..count]);
            for byte in stream[..count].iter().flatten().skip(skip) {
                let Some(target) = data.get_mut(done) else { break };
                *target ^= byte;
                done += 1;
            }
            skip = 0;
        }
    }

    /// The checksum MEGA keeps in the link: a CBC-MAC over chunks of 128 KiB,
    /// 256 KiB, … up to 1 MiB, then a CBC-MAC over those, folded to 8 bytes.
    fn checksum(&self, mut plain: impl Read) -> std::io::Result<[u8; 8]> {
        const STEP: usize = 128 * 1024;
        let encrypt = |block: &mut Block| self.aes.encrypt_block(GenericArray::from_mut_slice(block));
        let mut buffer = vec![0u8; 8 * STEP];
        let mut total: Block = [0; 16];
        let mut chunk_size = 0;
        loop {
            chunk_size = (chunk_size + STEP).min(buffer.len());
            let mut len = 0;
            while len < chunk_size {
                match plain.read(&mut buffer[len..chunk_size])? {
                    0 => break,
                    n => len += n,
                }
            }
            if len > 0 {
                let mut mac: Block = [0; 16];
                mac[..8].copy_from_slice(&self.nonce);
                mac[8..].copy_from_slice(&self.nonce);
                for block in buffer[..len].chunks(16) {
                    xor(&mut mac, block);
                    encrypt(&mut mac);
                }
                xor(&mut total, &mac);
                encrypt(&mut total);
            }
            if len < chunk_size {
                break;
            }
        }
        let mut folded = [0u8; 8];
        for i in 0..4 {
            folded[i] = total[i] ^ total[i + 4];
            folded[i + 4] = total[i + 8] ^ total[i + 12];
        }
        Ok(folded)
    }
}

/// A link to one file.
#[derive(Clone)]
pub struct MegaLink {
    handle: String,
    key: [u8; 16],
    checksum: [u8; 8],
    cipher: Cipher,
}

impl MegaLink {
    /// `url` is on MEGA's site. `None` when it is another kind of page; an
    /// error for a link that cannot be downloaded.
    pub(super) fn parse(url: &url::Url) -> Option<Result<Self, FDownlyError>> {
        let fragment = url.fragment().unwrap_or("");
        let mut path = url.path_segments()?.filter(|s| !s.is_empty());
        let (handle, key) = match (path.next(), path.next()) {
            (Some("file" | "embed"), Some(handle)) => (handle.to_string(), fragment.to_string()),
            (Some("folder"), _) => return Some(Err(Self::folder())),
            // Links from before 2020: `#!handle!key`, and `#F!` for folders.
            (None, _) | (Some("embed"), None) if fragment.starts_with("F!") => return Some(Err(Self::folder())),
            (None, _) | (Some("embed"), None) if fragment.starts_with('!') => {
                let (handle, key) = fragment[1..].split_once('!').unwrap_or((&fragment[1..], ""));
                (handle.to_string(), key.to_string())
            }
            _ => return None,
        };
        // Anything after the key is the web page's business.
        let key = key.split(['!', '/', '?', '&']).next().unwrap_or("");
        Some(Self::new(handle, key))
    }

    fn folder() -> FDownlyError {
        error("folder links are not supported yet. Open the folder in a browser and copy the links of its files")
    }

    fn new(handle: String, key: &str) -> Result<Self, FDownlyError> {
        if key.is_empty() {
            return Err(error("the link has no key, the part after #. Copy the whole link"));
        }
        let raw: [u8; 32] = URL_SAFE_NO_PAD
            .decode(key.trim_end_matches('='))
            .ok()
            .and_then(|k| k.try_into().ok())
            .ok_or_else(|| error("the link's key, the part after #, is not complete"))?;
        let mut key: Block = raw[..16].try_into().unwrap();
        xor(&mut key, &raw[16..]);
        Ok(Self {
            handle,
            key,
            checksum: raw[24..].try_into().unwrap(),
            cipher: Cipher { aes: Aes128::new(&key.into()), nonce: raw[16..24].try_into().unwrap() },
        })
    }

    pub fn cipher(&self) -> Cipher {
        self.cipher.clone()
    }

    pub fn handle(&self) -> &str {
        &self.handle
    }

    /// Ask the API at `api` for the file.
    pub async fn fetch(&self, client: &reqwest::Client, api: &str) -> Result<SharedFile, FDownlyError> {
        let mut attempt = 0;
        loop {
            match self.fetch_once(client, api).await? {
                Ok(file) => return Ok(file),
                // Busy: these ask to be called again.
                Err(-3 | -4 | -18) if attempt < 3 => {
                    tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
                    attempt += 1;
                }
                Err(-17 | -24) => return Err(quota_error(None)),
                Err(code) => {
                    return Err(error(match code {
                        -9 | -8 => "the file does not exist, or its link was removed".to_string(),
                        -16 => "the file was blocked, or its owner's account was closed".to_string(),
                        -2 | -11 | -14 => "the link is not valid".to_string(),
                        -3 | -4 | -18 => "it is busy. Try again later".to_string(),
                        code => format!("it refused the download (error {code})"),
                    }))
                }
            }
        }
    }

    /// The file, or the API's (negative) error code.
    async fn fetch_once(&self, client: &reqwest::Client, api: &str) -> Result<Result<SharedFile, i64>, FDownlyError> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static REQUEST: AtomicU32 = AtomicU32::new(1);
        let response = client
            .post(format!("{api}?id={}", REQUEST.fetch_add(1, Ordering::Relaxed)))
            // `ssl: 2` asks for an https address.
            .json(&serde_json::json!([{ "a": "g", "g": 1, "ssl": 2, "p": self.handle }]))
            .timeout(Duration::from_secs(30))
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            return Err(error(format!("its service answered HTTP {}. Try again later", status.as_u16())));
        }
        let mut answer: serde_json::Value = response.json().await?;
        if let Some(first) = answer.get_mut(0).map(serde_json::Value::take) {
            answer = first;
        }
        if let Some(code) = answer.as_i64() {
            return Ok(Err(code));
        }
        if let Some(code) = answer["e"].as_i64().filter(|&c| c != 0) {
            if matches!(code, -17 | -24) {
                return Err(quota_error(answer["tl"].as_u64()));
            }
            return Ok(Err(code));
        }
        let (Some(size), Some(url)) = (answer["s"].as_u64(), answer["g"].as_str()) else {
            return Err(error("its service sent an answer FDownly does not understand"));
        };
        Ok(Ok(SharedFile {
            name: self.name(answer["at"].as_str().unwrap_or(""))?,
            size: Some(size),
            content_type: None,
            sha256: None,
            url: url.to_string(),
            resumable: true,
        }))
    }

    /// The name in the encrypted attributes: `MEGA{"n":"…"}`, AES-CBC.
    fn name(&self, attributes: &str) -> Result<Option<String>, FDownlyError> {
        let Ok(mut data) = URL_SAFE_NO_PAD.decode(attributes.trim_end_matches('=')) else { return Ok(None) };
        let aes = Aes128::new(&self.key.into());
        let mut previous: Block = [0; 16];
        for block in data.chunks_exact_mut(16) {
            let encrypted: Block = (&*block).try_into().unwrap();
            aes.decrypt_block(GenericArray::from_mut_slice(block));
            block.iter_mut().zip(previous).for_each(|(a, b)| *a ^= b);
            previous = encrypted;
        }
        let Some(json) = data.strip_prefix(b"MEGA") else {
            return Err(error("the link's key, the part after #, is not the key of this file"));
        };
        let json = json.split(|&b| b == 0).next().unwrap_or(json);
        let attributes: serde_json::Value = serde_json::from_slice(json).unwrap_or_default();
        Ok(attributes["n"].as_str().and_then(crate::filename::sanitize_filename))
    }

    /// Whether the finished, decrypted file matches the checksum in the link.
    pub async fn matches(&self, path: &Path) -> Result<bool, FDownlyError> {
        let (cipher, path) = (self.cipher(), path.to_path_buf());
        let found = tokio::task::spawn_blocking(move || cipher.checksum(std::fs::File::open(path)?))
            .await
            .map_err(|e| FDownlyError::Unknown(e.to_string()))??;
        Ok(found == self.checksum)
    }
}

/// For tests: the link, encrypted attributes and encrypted bytes of a file.
#[cfg(test)]
pub(crate) fn encrypt_for_test(name: &str, plain: &[u8]) -> (String, String, Vec<u8>) {
    let key: Block = *b"0123456789abcdef";
    let nonce = *b"nonce678";
    let aes = Aes128::new(&key.into());
    let cipher = Cipher { aes: aes.clone(), nonce };
    let mut raw = [0u8; 32];
    raw[16..24].copy_from_slice(&nonce);
    raw[24..].copy_from_slice(&cipher.checksum(plain).unwrap());
    for i in 0..16 {
        raw[i] = key[i] ^ raw[i + 16];
    }
    let mut attributes = format!("MEGA{}", serde_json::json!({ "n": name })).into_bytes();
    attributes.resize(attributes.len().next_multiple_of(16), 0);
    let mut previous: Block = [0; 16];
    for block in attributes.chunks_exact_mut(16) {
        xor(&mut previous, block);
        aes.encrypt_block(GenericArray::from_mut_slice(&mut previous));
        block.copy_from_slice(&previous);
    }
    let mut encrypted = plain.to_vec();
    cipher.apply(0, &mut encrypted);
    (format!("https://mega.nz/file/AbCdEfGh#{}", URL_SAFE_NO_PAD.encode(raw)), URL_SAFE_NO_PAD.encode(attributes), encrypted)
}

#[cfg(test)]
mod tests {
    use super::super::ShareLink;
    use super::*;

    fn parse(url: &str) -> Option<Result<MegaLink, FDownlyError>> {
        Some(ShareLink::parse(url)?.map(|link| match link {
            ShareLink::Mega(link) => link,
            _ => panic!("{url}"),
        }))
    }

    // Made up, not a real file: 32 bytes.
    const KEY: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";

    fn failure(url: &str) -> String {
        parse(url).unwrap().err().unwrap().to_string()
    }

    #[test]
    fn links_old_and_new() {
        for url in [
            format!("https://mega.nz/file/AbCdEfGh#{KEY}"),
            format!("https://www.mega.nz/file/AbCdEfGh/#{KEY}"),
            format!("https://mega.nz/embed/AbCdEfGh#{KEY}!1a"),
            format!("https://mega.nz/#!AbCdEfGh!{KEY}"),
            format!("https://mega.co.nz/#!AbCdEfGh!{KEY}="),
        ] {
            let link = parse(&url).unwrap().unwrap();
            assert_eq!(link.handle, "AbCdEfGh", "{url}");
            assert_eq!(link.key, [0x10; 16]);
            assert_eq!(link.cipher.nonce, [16, 17, 18, 19, 20, 21, 22, 23]);
            assert_eq!(link.checksum, [24, 25, 26, 27, 28, 29, 30, 31]);
        }
        for url in ["https://example.com/file/a#b", "https://mega.nz/", "https://mega.nz/desktop", "https://notmega.nz/file/a#b", "ftp://mega.nz/file/a#b", "x"] {
            assert!(parse(url).is_none(), "{url}");
        }
    }

    #[test]
    fn links_that_cannot_be_used_say_why() {
        assert!(failure("https://mega.nz/folder/AbCdEfGh#key").contains("folder links"));
        assert!(failure("https://mega.nz/#F!AbCdEfGh!key").contains("folder links"));
        assert!(failure("https://mega.nz/file/AbCdEfGh").contains("has no key"));
        assert!(failure("https://mega.nz/#!AbCdEfGh").contains("has no key"));
        assert!(failure("https://mega.nz/file/AbCdEfGh#short").contains("not complete"));
        assert!(failure("https://mega.nz/file/AbCdEfGh#not*base64").contains("not complete"));
    }

    /// Compared with OpenSSL's aes-128-ctr.
    #[test]
    fn decryption_matches_openssl() {
        let cipher = Cipher { aes: Aes128::new(b"0123456789abcdef".into()), nonce: *b"nonce678" };
        let mut data = [0u8; 32];
        cipher.apply(1000 * 16, &mut data);
        let hex: String = data.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "0c1b5eb7355337cad8c4b6295828fbd9a244db0e50e0c113420b7c15489dd45a");
    }

    #[test]
    fn any_part_decrypts_on_its_own() {
        let plain = crate::engine::test_server::pattern(5000);
        let (link, _, encrypted) = encrypt_for_test("a", &plain);
        let cipher = parse(&link).unwrap().unwrap().cipher();
        for (from, to) in [(0, 5000), (0, 1), (1, 17), (15, 16), (16, 1040), (33, 4999), (4999, 5000), (7, 7)] {
            let mut part = encrypted[from..to].to_vec();
            cipher.apply(from as u64, &mut part);
            assert!(part == plain[from..to], "{from}..{to}");
        }
    }

    #[test]
    fn names_are_decrypted_and_made_safe() {
        let (link, attributes, _) = encrypt_for_test("../Ünïcode: 1.zip", b"");
        let link = parse(&link).unwrap().unwrap();
        let name = link.name(&attributes).unwrap().unwrap();
        assert!(name.contains("Ünïcode") && name.ends_with(".zip") && !name.contains(['/', ':']), "{name}");
        let other = parse(&format!("https://mega.nz/file/AbCdEfGh#{KEY}")).unwrap().unwrap();
        assert!(other.name(&attributes).unwrap_err().to_string().contains("not the key"));
    }

    #[test]
    fn the_limit_says_how_long_to_wait() {
        assert!(quota_error(Some(61)).to_string().ends_with("in 2 minutes"));
        assert!(quota_error(Some(5 * 3600)).to_string().ends_with("in 5 hours"));
        assert!(quota_error(None).to_string().ends_with("later"));
    }
}
