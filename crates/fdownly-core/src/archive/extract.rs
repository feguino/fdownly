//! Safe archive extraction (design.md §11.4).
//!
//! Archive content and names are untrusted. Every output path is validated
//! against the destination root; links, device names and traversal are
//! skipped; expanded size, entry count, depth and free space are bounded; and
//! output is written to a staging folder first, then committed with the
//! conflict policy, so a failed or cancelled run leaves no partial files in
//! the destination. Source archives are never modified or deleted.

use fdownly_types::{ArchiveFormat, ConflictPolicy};
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_entries: u64,
    pub max_total_bytes: u64,
    /// Expanded/compressed ratio allowed once output exceeds `ratio_floor_bytes`.
    pub max_ratio: u64,
    pub ratio_floor_bytes: u64,
    pub max_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_entries: 500_000,
            max_total_bytes: 1 << 40, // 1 TiB
            max_ratio: 1_000,
            ratio_floor_bytes: 1 << 30, // 1 GiB
            max_depth: 64,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub total_bytes: Option<u64>,
    pub bytes: u64,
    pub total_entries: Option<u64>,
    pub entries: u64,
    pub skipped: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtractError {
    PasswordRequired,
    /// Wrong password (or, for formats that cannot tell, a damaged encrypted archive).
    WrongPassword,
    Cancelled,
    MissingPart(String),
    Unsupported(String),
    Limit(String),
    Corrupt(String),
    Io(String),
}

impl std::fmt::Display for ExtractError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PasswordRequired => write!(f, "This archive is encrypted. Enter its password to extract it."),
            Self::WrongPassword => write!(f, "The password is wrong, or the encrypted archive is damaged."),
            Self::Cancelled => write!(f, "Extraction was cancelled. No files were added to the destination."),
            Self::MissingPart(p) => write!(f, "Archive part is missing or unreadable: {p}"),
            Self::Unsupported(m) => write!(f, "Unsupported archive: {m}"),
            Self::Limit(m) => write!(f, "Extraction stopped for safety: {m}"),
            Self::Corrupt(m) => write!(f, "The archive is damaged or incomplete: {m}"),
            Self::Io(m) => write!(f, "{m}"),
        }
    }
}

pub struct Request<'a> {
    pub format: ArchiveFormat,
    /// Volumes in order. Split volumes are byte-concatenated.
    pub parts: &'a [PathBuf],
    pub destination: &'a Path,
    pub staging: &'a Path,
    pub password: Option<&'a str>,
    pub conflict: ConflictPolicy,
    pub limits: Limits,
}

/// A file or folder in staging whose destination path is already taken.
#[derive(Debug, Clone)]
pub struct Conflict {
    /// Relative to the destination.
    pub path: PathBuf,
    pub existing_size: u64,
    pub existing_modified: Option<SystemTime>,
    pub existing_is_dir: bool,
    pub incoming_size: u64,
    pub incoming_modified: Option<SystemTime>,
    pub incoming_is_dir: bool,
}

/// Asked once, before commit, when the policy is `Ask` and there are
/// conflicts. Returns one decision per conflict (`Ask` counts as `Rename`).
pub type Resolver<'r> = dyn FnMut(&[Conflict]) -> Result<Vec<ConflictPolicy>, ExtractError> + 'r;

/// Extract and commit. On any error the staging folder is removed and the
/// destination is left without partial output.
pub fn extract(
    req: &Request<'_>,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(&Progress),
) -> Result<Progress, ExtractError> {
    extract_with(req, cancel, on_progress, &mut |c| Ok(vec![ConflictPolicy::Rename; c.len()]))
}

/// [`extract`], asking `resolve` about conflicts when the policy is `Ask`.
pub fn extract_with(
    req: &Request<'_>,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(&Progress),
    resolve: &mut Resolver<'_>,
) -> Result<Progress, ExtractError> {
    for p in req.parts {
        if !p.is_file() {
            return Err(ExtractError::MissingPart(p.display().to_string()));
        }
    }
    let created_destination = !req.destination.exists();
    fs::create_dir_all(req.destination).map_err(|e| write_err(req.destination, e))?;
    if req.staging.exists() {
        let _ = fs::remove_dir_all(req.staging);
    }
    fs::create_dir_all(req.staging).map_err(|e| write_err(req.staging, e))?;

    let compressed = req.parts.iter().filter_map(|p| fs::metadata(p).ok()).map(|m| m.len()).sum();
    let mut ctx = Ctx {
        req,
        cancel,
        on_progress,
        progress: Progress::default(),
        last_emit: Instant::now(),
        compressed,
    };
    let result = match req.format {
        ArchiveFormat::Zip => extract_zip(&mut ctx),
        ArchiveFormat::SevenZip => extract_7z(&mut ctx),
        ArchiveFormat::Rar => extract_rar(&mut ctx),
        ArchiveFormat::Tar
        | ArchiveFormat::TarGz
        | ArchiveFormat::TarBz2
        | ArchiveFormat::TarXz
        | ArchiveFormat::TarZst => extract_tar(&mut ctx),
        ArchiveFormat::Gz | ArchiveFormat::Bz2 | ArchiveFormat::Xz | ArchiveFormat::Zst => {
            extract_compressed_file(&mut ctx)
        }
    }
    .and_then(|()| {
        // Last cancellation point: once commit starts it runs to completion.
        if ctx.cancel.load(Ordering::Relaxed) {
            return Err(ExtractError::Cancelled);
        }
        let decisions = match req.conflict {
            ConflictPolicy::Ask => {
                let mut conflicts = Vec::new();
                find_conflicts(req.staging, req.destination, Path::new(""), &mut conflicts)?;
                if conflicts.is_empty() {
                    HashMap::new()
                } else {
                    let answers = resolve(&conflicts)?;
                    if ctx.cancel.load(Ordering::Relaxed) {
                        return Err(ExtractError::Cancelled);
                    }
                    conflicts.into_iter().map(|c| c.path).zip(answers).collect()
                }
            }
            _ => HashMap::new(),
        };
        let policy_for = |rel: &Path| match req.conflict {
            ConflictPolicy::Ask => match decisions.get(rel) {
                Some(ConflictPolicy::Ask) | None => ConflictPolicy::Rename,
                Some(p) => *p,
            },
            p => p,
        };
        commit(req.staging, req.destination, Path::new(""), &policy_for, &mut ctx.progress.skipped)
    });

    let _ = fs::remove_dir_all(req.staging);
    if result.is_err() && created_destination {
        // Only removes the folder if it is still empty.
        let _ = fs::remove_dir(req.destination);
    }
    result?;
    (ctx.on_progress)(&ctx.progress);
    Ok(ctx.progress)
}

struct Ctx<'a, 'b> {
    req: &'a Request<'a>,
    cancel: &'a AtomicBool,
    on_progress: &'b mut dyn FnMut(&Progress),
    progress: Progress,
    last_emit: Instant,
    /// Total size of the source volumes, for the streaming ratio check.
    compressed: u64,
}

impl Ctx<'_, '_> {
    fn check_cancel(&self) -> Result<(), ExtractError> {
        if self.cancel.load(Ordering::Relaxed) {
            Err(ExtractError::Cancelled)
        } else {
            Ok(())
        }
    }

    fn tick(&mut self, force: bool) {
        if force || self.last_emit.elapsed() >= Duration::from_millis(200) {
            self.last_emit = Instant::now();
            (self.on_progress)(&self.progress);
        }
    }

    /// Reject archives whose declared expansion is out of bounds before writing anything.
    fn check_budget(&mut self, entries: u64, total: u64, compressed: u64) -> Result<(), ExtractError> {
        let l = self.req.limits;
        if entries > l.max_entries {
            return Err(ExtractError::Limit(format!("{entries} entries (limit {})", l.max_entries)));
        }
        if total > l.max_total_bytes {
            return Err(ExtractError::Limit(format!("expands to {total} bytes (limit {})", l.max_total_bytes)));
        }
        if total > l.ratio_floor_bytes && total / compressed.max(1) > l.max_ratio {
            return Err(ExtractError::Limit(format!(
                "compression ratio above {}:1 looks like a decompression bomb",
                l.max_ratio
            )));
        }
        if let Ok(free) = fs2::available_space(self.req.staging) {
            if total > free {
                return Err(ExtractError::Io(format!(
                    "Not enough disk space: needs {total} bytes, {free} available"
                )));
            }
        }
        self.progress.total_bytes = Some(total);
        self.progress.total_entries = Some(entries);
        self.tick(true);
        Ok(())
    }

    /// Bound total output while streaming, for formats that cannot declare
    /// their expanded size up front (tar streams, .gz/.xz/...).
    fn check_output(&self) -> Result<(), ExtractError> {
        let l = self.req.limits;
        let bytes = self.progress.bytes;
        if bytes > l.max_total_bytes {
            return Err(ExtractError::Limit("total output exceeds the size limit".into()));
        }
        if bytes > l.ratio_floor_bytes && bytes / self.compressed.max(1) > l.max_ratio {
            return Err(ExtractError::Limit(format!(
                "compression ratio above {}:1 looks like a decompression bomb",
                l.max_ratio
            )));
        }
        Ok(())
    }

    /// Copy one entry into staging, enforcing its declared size and the global budget.
    fn copy_entry(
        &mut self,
        reader: &mut dyn Read,
        rel: &Path,
        declared: u64,
        modified: Option<SystemTime>,
        read_error: &dyn Fn(io::Error) -> ExtractError,
    ) -> Result<(), ExtractError> {
        let path = self.req.staging.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| write_err(parent, e))?;
        }
        let mut out = File::create(&path).map_err(|e| write_err(&path, e))?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut written = 0u64;
        loop {
            self.check_cancel()?;
            let n = match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(read_error(e)),
            };
            written += n as u64;
            if written > declared {
                return Err(ExtractError::Limit(format!(
                    "{} expands beyond its declared size",
                    rel.display()
                )));
            }
            self.progress.bytes += n as u64;
            self.check_output()?;
            out.write_all(&buf[..n]).map_err(|e| write_err(&path, e))?;
            self.tick(false);
        }
        out.flush().map_err(|e| write_err(&path, e))?;
        if let Some(t) = modified {
            // Best effort: keep the time the archive records for the file.
            let _ = out.set_modified(t);
        }
        Ok(())
    }
}

/// ZIP stores local wall-clock time.
fn zip_time(d: zip::DateTime) -> Option<SystemTime> {
    use chrono::TimeZone;
    let naive = chrono::NaiveDate::from_ymd_opt(d.year().into(), d.month().into(), d.day().into())?
        .and_hms_opt(d.hour().into(), d.minute().into(), d.second().into())?;
    chrono::Local.from_local_datetime(&naive).earliest().map(SystemTime::from)
}

/// Seconds (and nanoseconds) since the Unix epoch; earlier times are kept too.
fn unix_time(seconds: i64, nanos: u32) -> Option<SystemTime> {
    if seconds >= 0 {
        UNIX_EPOCH.checked_add(Duration::new(seconds as u64, nanos))
    } else {
        UNIX_EPOCH.checked_sub(Duration::from_secs(seconds.unsigned_abs()))?.checked_add(Duration::from_nanos(nanos.into()))
    }
}

fn write_err(path: &Path, e: io::Error) -> ExtractError {
    let what = match e.kind() {
        io::ErrorKind::PermissionDenied => "Permission denied",
        io::ErrorKind::StorageFull => "Disk is full",
        io::ErrorKind::ReadOnlyFilesystem => "Destination is read-only",
        _ => "Could not write",
    };
    ExtractError::Io(format!("{what}: {} ({e})", path.display()))
}

/// Validate an archive entry name as a relative path inside the destination.
/// Returns `None` for anything unsafe or unrepresentable on Windows.
pub fn safe_relative_path(raw: &str, max_depth: usize) -> Option<PathBuf> {
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') {
        return None;
    }
    let mut out = PathBuf::new();
    let mut depth = 0;
    for comp in normalized.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp == ".." {
            return None;
        }
        // ':' covers drive letters (C:) and alternate data streams.
        if comp
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        {
            return None;
        }
        // Windows strips trailing dots/spaces, which would alias other names.
        if comp.ends_with('.') || comp.ends_with(' ') || is_reserved_device(comp) {
            return None;
        }
        depth += 1;
        if depth > max_depth {
            return None;
        }
        out.push(comp);
    }
    (depth > 0).then_some(out)
}

fn is_reserved_device(comp: &str) -> bool {
    let stem = comp.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0')
}

// ---------------------------------------------------------------------------
// Multi-volume reader: byte-concatenation of split volumes (.7z.001, .zip.001).
// ---------------------------------------------------------------------------

pub struct MultiVolume {
    files: Vec<File>,
    starts: Vec<u64>,
    len: u64,
    pos: u64,
}

impl MultiVolume {
    pub fn open(paths: &[PathBuf]) -> Result<Self, ExtractError> {
        let mut files = Vec::with_capacity(paths.len());
        let mut starts = Vec::with_capacity(paths.len());
        let mut len = 0u64;
        for p in paths {
            let f = File::open(p).map_err(|_| ExtractError::MissingPart(p.display().to_string()))?;
            let size = f
                .metadata()
                .map_err(|_| ExtractError::MissingPart(p.display().to_string()))?
                .len();
            starts.push(len);
            len += size;
            files.push(f);
        }
        Ok(Self { files, starts, len, pos: 0 })
    }
}

impl Read for MultiVolume {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let idx = self.starts.partition_point(|&s| s <= self.pos) - 1;
        let vol_end = self.starts.get(idx + 1).copied().unwrap_or(self.len);
        let offset = self.pos - self.starts[idx];
        let want = buf.len().min((vol_end - self.pos) as usize);
        let file = &mut self.files[idx];
        file.seek(SeekFrom::Start(offset))?;
        let n = file.read(&mut buf[..want])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for MultiVolume {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let next = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(off) => self.len.checked_add_signed(off),
            SeekFrom::Current(off) => self.pos.checked_add_signed(off),
        };
        match next {
            Some(n) => {
                self.pos = n;
                Ok(n)
            }
            None => Err(io::Error::new(io::ErrorKind::InvalidInput, "seek before start")),
        }
    }
}

// ---------------------------------------------------------------------------
// Spanned ZIP: volumes are joined end to end and a rebuilt single-volume
// central directory is appended in memory, so the ZIP reader sees an ordinary
// archive. Source files are never modified.
// ---------------------------------------------------------------------------

trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

/// Joined volumes followed by an in-memory tail.
pub struct WithTail {
    inner: MultiVolume,
    tail: Vec<u8>,
    pos: u64,
}

impl Read for WithTail {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let split = self.inner.len;
        if self.pos < split {
            self.inner.seek(SeekFrom::Start(self.pos))?;
            let want = buf.len().min((split - self.pos) as usize);
            let n = self.inner.read(&mut buf[..want])?;
            self.pos += n as u64;
            return Ok(n);
        }
        let off = (self.pos - split) as usize;
        let Some(rest) = self.tail.get(off..) else { return Ok(0) };
        let n = rest.len().min(buf.len());
        buf[..n].copy_from_slice(&rest[..n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for WithTail {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let len = self.inner.len + self.tail.len() as u64;
        let next = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(off) => len.checked_add_signed(off),
            SeekFrom::Current(off) => self.pos.checked_add_signed(off),
        };
        match next {
            Some(n) => {
                self.pos = n;
                Ok(n)
            }
            None => Err(io::Error::new(io::ErrorKind::InvalidInput, "seek before start")),
        }
    }
}

const EOCD_SIG: &[u8; 4] = b"PK\x05\x06";
const ZIP64_LOCATOR_SIG: &[u8; 4] = b"PK\x06\x07";
const ZIP64_EOCD_SIG: &[u8; 4] = b"PK\x06\x06";
const CD_SIG: &[u8; 4] = b"PK\x01\x02";
/// Central directories larger than this are refused (about 4 million entries).
const MAX_CD_BYTES: u64 = 512 << 20;

fn le16(b: &[u8], at: usize) -> u64 {
    u16::from_le_bytes([b[at], b[at + 1]]) as u64
}
fn le32(b: &[u8], at: usize) -> u64 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as u64
}
fn le64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

fn corrupt(msg: &str) -> ExtractError {
    ExtractError::Corrupt(format!("spanned ZIP: {msg}"))
}

/// Read `len` bytes at absolute offset `at` of the joined volumes.
fn read_at(mv: &mut MultiVolume, at: u64, len: u64) -> Result<Vec<u8>, ExtractError> {
    if at.checked_add(len).is_none_or(|end| end > mv.len) {
        return Err(corrupt("a record points past the last volume"));
    }
    let mut buf = vec![0u8; len as usize];
    mv.seek(SeekFrom::Start(at)).map_err(|e| ExtractError::Io(e.to_string()))?;
    mv.read_exact(&mut buf).map_err(|e| ExtractError::Io(e.to_string()))?;
    Ok(buf)
}

/// Build a reader over a spanned set that looks like a single-volume ZIP.
pub fn unspan_zip(parts: &[PathBuf]) -> Result<WithTail, ExtractError> {
    let mut mv = MultiVolume::open(parts)?;
    let starts = mv.starts.clone();
    let last_start = *starts.last().ok_or_else(|| corrupt("no volumes"))?;
    let last_len = mv.len - last_start;

    // End of central directory: in the last volume, before an optional comment.
    let window = last_len.min(22 + 65_535);
    let tail_at = mv.len - window;
    let tail = read_at(&mut mv, tail_at, window)?;
    let eocd = (0..=tail.len().saturating_sub(22))
        .rev()
        .find(|&i| &tail[i..i + 4] == EOCD_SIG && i + 22 + le16(&tail, i + 20) as usize == tail.len())
        .ok_or_else(|| corrupt("end of central directory not found in the .zip volume"))?;
    let e = &tail[eocd..];
    let (mut last_disk, mut cd_disk, mut entries, mut cd_size, mut cd_offset) =
        (le16(e, 4), le16(e, 6), le16(e, 10), le32(e, 12), le32(e, 16));

    // ZIP64 end of central directory, located through its locator.
    if eocd >= 20 && &tail[eocd - 20..eocd - 16] == ZIP64_LOCATOR_SIG {
        let loc = &tail[eocd - 20..eocd];
        let (rec_disk, rec_off) = (le32(loc, 4) as usize, le64(loc, 8));
        let base = *starts.get(rec_disk).ok_or_else(|| corrupt("ZIP64 record on a missing volume"))?;
        let rec = read_at(&mut mv, base + rec_off, 56)?;
        if &rec[..4] != ZIP64_EOCD_SIG {
            return Err(corrupt("bad ZIP64 end of central directory"));
        }
        (last_disk, cd_disk, entries, cd_size, cd_offset) =
            (le32(&rec, 16), le32(&rec, 20), le64(&rec, 32), le64(&rec, 40), le64(&rec, 48));
    }
    if last_disk + 1 != parts.len() as u64 {
        return Err(ExtractError::MissingPart(format!(
            "the archive has {} volumes, {} found",
            last_disk + 1,
            parts.len()
        )));
    }
    if cd_size > MAX_CD_BYTES {
        return Err(ExtractError::Limit("central directory is too large".into()));
    }
    let abs = |disk: u64, off: u64| -> Result<u64, ExtractError> {
        let start = *starts.get(disk as usize).ok_or_else(|| corrupt("entry on a missing volume"))?;
        Ok(start + off)
    };
    let cd = read_at(&mut mv, abs(cd_disk, cd_offset)?, cd_size)?;

    // Rewrite each entry: disk 0, absolute offset (ZIP64 extra when it does not fit).
    let mut out = Vec::with_capacity(cd.len() + 64);
    let mut at = 0usize;
    let mut count = 0u64;
    while at + 46 <= cd.len() && &cd[at..at + 4] == CD_SIG {
        let (name_len, extra_len, comment_len) =
            (le16(&cd, at + 28) as usize, le16(&cd, at + 30) as usize, le16(&cd, at + 32) as usize);
        let end = at + 46 + name_len + extra_len + comment_len;
        if end > cd.len() {
            return Err(corrupt("truncated central directory"));
        }
        let (usize32, csize32, disk16, off32) =
            (le32(&cd, at + 24), le32(&cd, at + 20), le16(&cd, at + 34), le32(&cd, at + 42));
        let extra = &cd[at + 46 + name_len..at + 46 + name_len + extra_len];

        // Split the extra field into the ZIP64 record and everything else.
        let (mut z_usize, mut z_csize, mut z_off, mut z_disk) = (None, None, None, None);
        let mut other = Vec::with_capacity(extra.len());
        let mut x = 0usize;
        while x + 4 <= extra.len() {
            let (id, len) = (le16(extra, x), le16(extra, x + 2) as usize);
            let data = extra.get(x + 4..x + 4 + len).ok_or_else(|| corrupt("bad extra field"))?;
            if id == 1 {
                let mut v = 0usize;
                let mut take8 = |present: bool| -> Option<u64> {
                    (present && v + 8 <= data.len()).then(|| {
                        v += 8;
                        le64(data, v - 8)
                    })
                };
                z_usize = take8(usize32 == 0xFFFF_FFFF);
                z_csize = take8(csize32 == 0xFFFF_FFFF);
                z_off = take8(off32 == 0xFFFF_FFFF);
                if disk16 == 0xFFFF && v + 4 <= data.len() {
                    z_disk = Some(le32(data, v));
                }
            } else {
                other.extend_from_slice(&extra[x..x + 4 + len]);
            }
            x += 4 + len;
        }
        let disk = z_disk.unwrap_or(disk16);
        let new_off = abs(disk, z_off.unwrap_or(off32))?;

        let mut zip64 = Vec::new();
        if let Some(v) = z_usize {
            zip64.extend_from_slice(&v.to_le_bytes());
        }
        if let Some(v) = z_csize {
            zip64.extend_from_slice(&v.to_le_bytes());
        }
        let off_field = if new_off >= 0xFFFF_FFFF {
            zip64.extend_from_slice(&new_off.to_le_bytes());
            0xFFFF_FFFFu32
        } else {
            new_off as u32
        };
        let mut new_extra = other;
        if !zip64.is_empty() {
            new_extra.extend_from_slice(&1u16.to_le_bytes());
            new_extra.extend_from_slice(&(zip64.len() as u16).to_le_bytes());
            new_extra.extend_from_slice(&zip64);
        }
        if new_extra.len() > u16::MAX as usize {
            return Err(corrupt("extra field too large"));
        }

        let mut header = cd[at..at + 46].to_vec();
        header[30..32].copy_from_slice(&(new_extra.len() as u16).to_le_bytes());
        header[34..36].copy_from_slice(&0u16.to_le_bytes());
        header[42..46].copy_from_slice(&off_field.to_le_bytes());
        out.extend_from_slice(&header);
        out.extend_from_slice(&cd[at + 46..at + 46 + name_len]);
        out.extend_from_slice(&new_extra);
        out.extend_from_slice(&cd[at + 46 + name_len + extra_len..end]);
        at = end;
        count += 1;
    }
    if count != entries {
        return Err(corrupt("central directory entry count does not match"));
    }

    // New end records: the central directory starts right after the last volume.
    let cd_start = mv.len;
    let cd_len = out.len() as u64;
    let needs_zip64 = count >= 0xFFFF || cd_len >= 0xFFFF_FFFF || cd_start >= 0xFFFF_FFFF;
    if needs_zip64 {
        let record_at = cd_start + cd_len;
        out.extend_from_slice(ZIP64_EOCD_SIG);
        out.extend_from_slice(&44u64.to_le_bytes());
        out.extend_from_slice(&45u16.to_le_bytes());
        out.extend_from_slice(&45u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_len.to_le_bytes());
        out.extend_from_slice(&cd_start.to_le_bytes());
        out.extend_from_slice(ZIP64_LOCATOR_SIG);
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&record_at.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
    }
    let clamp16 = |v: u64| if needs_zip64 { 0xFFFF } else { v as u16 };
    let clamp32 = |v: u64| if needs_zip64 { 0xFFFF_FFFF } else { v as u32 };
    out.extend_from_slice(EOCD_SIG);
    out.extend_from_slice(&[0u8; 4]); // this disk, central directory disk
    out.extend_from_slice(&clamp16(count).to_le_bytes());
    out.extend_from_slice(&clamp16(count).to_le_bytes());
    out.extend_from_slice(&clamp32(cd_len).to_le_bytes());
    out.extend_from_slice(&clamp32(cd_start).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment length

    Ok(WithTail { inner: mv, tail: out, pos: 0 })
}

// ---------------------------------------------------------------------------
// ZIP
// ---------------------------------------------------------------------------

fn map_zip_err(e: zip::result::ZipError) -> ExtractError {
    use zip::result::ZipError;
    match e {
        ZipError::InvalidPassword => ExtractError::WrongPassword,
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => ExtractError::PasswordRequired,
        ZipError::UnsupportedArchive(m) => ExtractError::Unsupported(m.to_string()),
        ZipError::CompressionMethodNotSupported(m) => {
            ExtractError::Unsupported(format!("compression method {m}"))
        }
        other => ExtractError::Corrupt(other.to_string()),
    }
}

/// `.z01`, `.z02`, …, `.zip`: a spanned/split ZIP (the `.zip` is the last volume).
fn is_spanned_zip(parts: &[PathBuf]) -> bool {
    parts.len() > 1
        && parts
            .last()
            .and_then(|p| p.extension())
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
}

fn extract_zip(ctx: &mut Ctx<'_, '_>) -> Result<(), ExtractError> {
    let source: Box<dyn ReadSeek> = if is_spanned_zip(ctx.req.parts) {
        Box::new(unspan_zip(ctx.req.parts)?)
    } else {
        Box::new(MultiVolume::open(ctx.req.parts)?)
    };
    let mut archive = zip::ZipArchive::new(BufReader::new(source)).map_err(map_zip_err)?;
    let count = archive.len();

    let mut total = 0u64;
    let mut compressed = 0u64;
    let mut encrypted = Vec::with_capacity(count);
    for i in 0..count {
        let f = archive.by_index_raw(i).map_err(map_zip_err)?;
        total = total.saturating_add(f.size());
        compressed = compressed.saturating_add(f.compressed_size());
        encrypted.push(f.encrypted());
    }
    ctx.check_budget(count as u64, total, compressed)?;
    if encrypted.iter().any(|&e| e) && ctx.req.password.is_none() {
        return Err(ExtractError::PasswordRequired);
    }

    let max_depth = ctx.req.limits.max_depth;
    for (i, &is_encrypted) in encrypted.iter().enumerate() {
        ctx.check_cancel()?;
        let mut file = match (is_encrypted, ctx.req.password) {
            (true, Some(pw)) => archive.by_index_decrypt(i, pw.as_bytes()),
            _ => archive.by_index(i),
        }
        .map_err(map_zip_err)?;

        let rel = file.name().ok().and_then(|n| safe_relative_path(&n, max_depth));
        let (Some(rel), false) = (rel, file.is_symlink()) else {
            ctx.progress.skipped += 1;
            continue;
        };
        if file.is_dir() {
            let dir = ctx.req.staging.join(&rel);
            fs::create_dir_all(&dir).map_err(|e| write_err(&dir, e))?;
        } else {
            let size = file.size();
            let read_error = |e: io::Error| {
                if is_encrypted {
                    ExtractError::WrongPassword
                } else {
                    ExtractError::Corrupt(e.to_string())
                }
            };
            let modified = file.last_modified().and_then(zip_time);
            ctx.copy_entry(&mut file, &rel, size, modified, &read_error)?;
        }
        ctx.progress.entries += 1;
    }
    ctx.tick(true);
    Ok(())
}

// ---------------------------------------------------------------------------
// 7z
// ---------------------------------------------------------------------------

fn map_7z_err(e: sevenz_rust2::Error, has_password: bool) -> ExtractError {
    use sevenz_rust2::Error;
    match e {
        Error::PasswordRequired => ExtractError::PasswordRequired,
        Error::MaybeBadPassword(_) if has_password => ExtractError::WrongPassword,
        Error::MaybeBadPassword(_) => ExtractError::PasswordRequired,
        Error::ChecksumVerificationFailed if has_password => ExtractError::WrongPassword,
        Error::Unsupported(m) => ExtractError::Unsupported(m.to_string()),
        Error::UnsupportedCompressionMethod(m) => ExtractError::Unsupported(m),
        other => ExtractError::Corrupt(format!("{other:?}")),
    }
}

/// 7-Zip stores Unix st_mode in the high 16 bits (flag 0x8000); 0x400 is a
/// Windows reparse point. Either kind of link is skipped.
fn is_7z_link(entry: &sevenz_rust2::ArchiveEntry) -> bool {
    if !entry.has_windows_attributes {
        return false;
    }
    let attrs = entry.windows_attributes;
    let unix_link = attrs & 0x8000 != 0 && ((attrs >> 16) & 0o170000) == 0o120000;
    unix_link || attrs & 0x400 != 0
}

fn extract_7z(ctx: &mut Ctx<'_, '_>) -> Result<(), ExtractError> {
    use sevenz_rust2::{ArchiveReader, EntryDecision, Password};
    let has_password = ctx.req.password.is_some();
    let password = ctx.req.password.map(Password::from).unwrap_or_else(Password::empty);
    let source = BufReader::new(MultiVolume::open(ctx.req.parts)?);
    let mut reader = ArchiveReader::new(source, password).map_err(|e| map_7z_err(e, has_password))?;

    let archive = reader.archive();
    let total: u64 = archive
        .files
        .iter()
        .filter(|f| f.has_stream() && !f.is_directory())
        .map(|f| f.size())
        .fold(0u64, |a, b| a.saturating_add(b));
    let compressed: u64 = archive.pack_sizes().iter().sum();
    let count = archive.files.len() as u64;
    ctx.check_budget(count, total, compressed)?;

    let max_depth = ctx.req.limits.max_depth;
    let mut failure: Option<ExtractError> = None;
    let result = reader.for_each_entries_with_decision(|entry, data| {
        if let Err(e) = ctx.check_cancel() {
            failure = Some(e);
            return Ok(EntryDecision::Stop);
        }
        let rel = safe_relative_path(entry.name(), max_depth);
        let (Some(rel), false, false) = (rel, is_7z_link(entry), entry.is_anti_item()) else {
            ctx.progress.skipped += 1;
            return Ok(EntryDecision::Continue);
        };
        let step = if entry.is_directory() {
            let dir = ctx.req.staging.join(&rel);
            fs::create_dir_all(&dir).map_err(|e| write_err(&dir, e))
        } else {
            let read_error = |e: io::Error| {
                let checksum = e
                    .get_ref()
                    .and_then(|i| i.downcast_ref::<sevenz_rust2::Error>())
                    .is_some_and(|i| matches!(i, sevenz_rust2::Error::ChecksumVerificationFailed));
                if has_password {
                    ExtractError::WrongPassword
                } else if checksum {
                    ExtractError::Corrupt("checksum mismatch".into())
                } else {
                    ExtractError::Corrupt(e.to_string())
                }
            };
            let modified = entry.has_last_modified_date.then(|| u64::from(entry.last_modified_date())).and_then(|ft| {
                // Windows file time: 100 ns ticks since 1601-01-01.
                const TICKS_TO_UNIX: u64 = 116_444_736_000_000_000;
                let ticks = i128::from(ft) - i128::from(TICKS_TO_UNIX);
                let secs = i64::try_from(ticks.div_euclid(10_000_000)).ok()?;
                unix_time(secs, (ticks.rem_euclid(10_000_000) * 100) as u32)
            });
            ctx.copy_entry(data, &rel, entry.size(), modified, &read_error)
        };
        match step {
            Ok(()) => {
                ctx.progress.entries += 1;
                Ok(EntryDecision::Continue)
            }
            Err(e) => {
                failure = Some(e);
                Ok(EntryDecision::Stop)
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    result.map_err(|e| map_7z_err(e, has_password))?;
    ctx.tick(true);
    Ok(())
}

// ---------------------------------------------------------------------------
// RAR (rars: pure Rust, Apache-2.0; RAR 1.3 through RAR 5/7)
// ---------------------------------------------------------------------------

fn map_rar_err(e: rars::Error, has_password: bool) -> ExtractError {
    use rars::ErrorKind as K;
    let msg = e.to_string();
    match e.kind() {
        K::PasswordRequired if has_password => ExtractError::WrongPassword,
        K::PasswordRequired => ExtractError::PasswordRequired,
        K::BadPassword => ExtractError::WrongPassword,
        K::ChecksumMismatch if has_password => ExtractError::WrongPassword,
        K::ChecksumMismatch => ExtractError::Corrupt("checksum mismatch".into()),
        K::Cancelled => ExtractError::Cancelled,
        K::ResourceLimit => ExtractError::Limit(msg),
        K::UnsupportedFormat | K::UnsupportedFeature => ExtractError::Unsupported(msg),
        K::Io | K::WriterFailure => ExtractError::Io(msg),
        _ => ExtractError::Corrupt(msg),
    }
}

/// Unix symlinks (st_mode) and Windows reparse points stored as plain members.
fn is_rar_link(meta: &rars::ExtractedEntryMeta) -> bool {
    match meta.attr_source {
        rars::AttrSource::Unix => meta.file_attr & 0o170000 == 0o120000,
        rars::AttrSource::Dos => meta.file_attr & 0x400 != 0,
        _ => false,
    }
}

/// Progress and the first write error, shared with the decoder thread.
#[derive(Default)]
struct RarShared {
    bytes: AtomicU64,
    entries: AtomicU64,
    skipped: AtomicU64,
    error: Mutex<Option<ExtractError>>,
}

impl RarShared {
    fn fail(&self, e: ExtractError) -> rars::Error {
        let msg = e.to_string();
        self.error.lock().unwrap().get_or_insert(e);
        io::Error::other(msg).into()
    }
}

/// Writes one member into staging and counts its bytes.
struct RarSink {
    file: File,
    path: PathBuf,
    shared: Arc<RarShared>,
    modified: Option<SystemTime>,
}

impl Drop for RarSink {
    fn drop(&mut self) {
        if let Some(t) = self.modified {
            let _ = self.file.set_modified(t);
        }
    }
}

impl Write for RarSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self.file.write(buf) {
            Ok(n) => {
                self.shared.bytes.fetch_add(n as u64, Ordering::Relaxed);
                Ok(n)
            }
            Err(e) => {
                let kind = e.kind();
                self.shared.fail(write_err(&self.path, e));
                Err(io::Error::from(kind))
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn extract_rar(ctx: &mut Ctx<'_, '_>) -> Result<(), ExtractError> {
    use rars::{ArchiveReadOptions, ArchiveReader, ReadCancellation};
    let password = ctx.req.password.map(str::as_bytes);
    let has_password = password.is_some();
    let limits = ctx.req.limits;
    let token = ReadCancellation::new();
    let options = || {
        ArchiveReadOptions::with_optional_password(password)
            .with_cancellation(&token)
            .with_max_total_output_bytes(limits.max_total_bytes)
            .with_strict_member_sizes(true)
    };

    let mut archives = Vec::with_capacity(ctx.req.parts.len());
    for part in ctx.req.parts {
        ctx.check_cancel()?;
        archives.push(ArchiveReader::read_path_with_options(part, options()).map_err(|e| map_rar_err(e, has_password))?);
    }
    let members: Vec<rars::ArchiveMember> = if archives.len() == 1 {
        archives[0].members().collect()
    } else {
        rars::volume_members(&archives).map_err(|e| map_rar_err(e, has_password))?
    };
    let total = members
        .iter()
        .filter(|m| !m.meta.is_directory)
        .fold(0u64, |a, m| a.saturating_add(m.meta.unpacked_size));
    let packed = members.iter().fold(0u64, |a, m| a.saturating_add(m.meta.packed_size));
    ctx.check_budget(members.len() as u64, total, packed)?;
    if members.iter().any(|m| m.meta.is_encrypted) && !has_password {
        return Err(ExtractError::PasswordRequired);
    }
    // Links stored as redirection records are skipped by the decoder itself.
    let redirections = members.iter().filter(|m| m.meta.is_redirection).count() as u64;

    let shared = Arc::new(RarShared::default());
    let staging = ctx.req.staging;
    let result = std::thread::scope(|scope| {
        let worker = {
            let shared = Arc::clone(&shared);
            let archives = &archives;
            let options = &options;
            scope.spawn(move || {
                let open = |meta: &rars::ExtractedEntryMeta| -> rars::Result<Box<dyn Write>> {
                    let name = String::from_utf8_lossy(&meta.name);
                    let rel = if is_rar_link(meta) { None } else { safe_relative_path(&name, limits.max_depth) };
                    let Some(rel) = rel else {
                        shared.skipped.fetch_add(1, Ordering::Relaxed);
                        return Ok(Box::new(io::sink()));
                    };
                    let path = staging.join(&rel);
                    shared.entries.fetch_add(1, Ordering::Relaxed);
                    if meta.is_directory {
                        fs::create_dir_all(&path).map_err(|e| shared.fail(write_err(&path, e)))?;
                        return Ok(Box::new(io::sink()));
                    }
                    if let Some(parent) = path.parent() {
                        fs::create_dir_all(parent).map_err(|e| shared.fail(write_err(parent, e)))?;
                    }
                    let file = File::create(&path).map_err(|e| shared.fail(write_err(&path, e)))?;
                    let modified = meta.modified.and_then(|t| {
                        let ns = t.unix_nanoseconds();
                        unix_time(i64::try_from(ns.div_euclid(1_000_000_000)).ok()?, ns.rem_euclid(1_000_000_000) as u32)
                    });
                    Ok(Box::new(RarSink { file, path, shared: Arc::clone(&shared), modified }))
                };
                if archives.len() == 1 {
                    archives[0].extract_to_with_options(options(), open)
                } else {
                    rars::extract_volumes_to_with_options(archives, options(), open)
                }
            })
        };
        // Report progress and forward cancellation while the decoder runs.
        while !worker.is_finished() {
            if ctx.cancel.load(Ordering::Relaxed) {
                token.cancel();
            }
            ctx.progress.bytes = shared.bytes.load(Ordering::Relaxed);
            ctx.progress.entries = shared.entries.load(Ordering::Relaxed);
            ctx.tick(false);
            std::thread::sleep(Duration::from_millis(50));
        }
        worker.join()
    });
    ctx.progress.bytes = shared.bytes.load(Ordering::Relaxed);
    ctx.progress.entries = shared.entries.load(Ordering::Relaxed);
    ctx.progress.skipped += shared.skipped.load(Ordering::Relaxed) + redirections;

    let outcome = result.map_err(|_| ExtractError::Io("The RAR decoder crashed".into()))?;
    if let Some(e) = shared.error.lock().unwrap().take() {
        return Err(e);
    }
    if ctx.cancel.load(Ordering::Relaxed) {
        return Err(ExtractError::Cancelled);
    }
    outcome.map_err(|e| map_rar_err(e, has_password))?;
    ctx.tick(true);
    Ok(())
}

// ---------------------------------------------------------------------------
// Tar and single compressed files (.gz, .bz2, .xz, .zst)
// ---------------------------------------------------------------------------

/// zstd file: one or more frames back to back (skippable frames are ignored).
struct ZstdFrames<R: io::BufRead> {
    state: ZstdState<R>,
}

enum ZstdState<R: io::BufRead> {
    Between(R),
    Frame(ruzstd::decoding::StreamingDecoder<R, ruzstd::decoding::FrameDecoder>),
    Done,
}

impl<R: io::BufRead> Read for ZstdFrames<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            match std::mem::replace(&mut self.state, ZstdState::Done) {
                ZstdState::Done => return Ok(0),
                ZstdState::Frame(mut dec) => {
                    let n = dec.read(buf)?;
                    if n > 0 || buf.is_empty() {
                        self.state = ZstdState::Frame(dec);
                        return Ok(n);
                    }
                    let (inner, frame) = dec.into_parts();
                    if !frame.is_finished() {
                        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "zstd frame ends early"));
                    }
                    self.state = ZstdState::Between(inner);
                }
                ZstdState::Between(mut inner) => {
                    if inner.fill_buf()?.is_empty() {
                        return Ok(0);
                    }
                    match ruzstd::decoding::StreamingDecoder::new(inner) {
                        Ok(dec) => self.state = ZstdState::Frame(dec),
                        Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidData, e.to_string())),
                    }
                }
            }
        }
    }
}

/// Decompressing reader over the source volumes.
fn decompressor(format: ArchiveFormat, parts: &[PathBuf]) -> Result<Box<dyn Read>, ExtractError> {
    let source = BufReader::new(MultiVolume::open(parts)?);
    Ok(match format {
        ArchiveFormat::Tar => Box::new(source),
        ArchiveFormat::TarGz | ArchiveFormat::Gz => Box::new(flate2::bufread::MultiGzDecoder::new(source)),
        ArchiveFormat::TarBz2 | ArchiveFormat::Bz2 => Box::new(bzip2::bufread::MultiBzDecoder::new(source)),
        ArchiveFormat::TarXz | ArchiveFormat::Xz => Box::new(lzma_rust2::XzReader::new(source, true)),
        ArchiveFormat::TarZst | ArchiveFormat::Zst => Box::new(ZstdFrames { state: ZstdState::Between(source) }),
        other => return Err(ExtractError::Unsupported(format!("{} is not a stream format", other.as_str()))),
    })
}

fn stream_error(e: io::Error) -> ExtractError {
    ExtractError::Corrupt(e.to_string())
}

fn extract_tar(ctx: &mut Ctx<'_, '_>) -> Result<(), ExtractError> {
    use tar::EntryType;
    let mut archive = tar::Archive::new(decompressor(ctx.req.format, ctx.req.parts)?);
    let max_depth = ctx.req.limits.max_depth;
    let mut seen = 0u64;
    for entry in archive.entries().map_err(stream_error)? {
        ctx.check_cancel()?;
        let mut entry = entry.map_err(stream_error)?;
        let kind = entry.header().entry_type();
        // Metadata records (long names, pax headers) are folded in by `tar`.
        if matches!(
            kind,
            EntryType::XGlobalHeader | EntryType::XHeader | EntryType::GNULongName | EntryType::GNULongLink
        ) {
            continue;
        }
        seen += 1;
        if seen > ctx.req.limits.max_entries {
            return Err(ExtractError::Limit(format!("more than {} entries", ctx.req.limits.max_entries)));
        }
        let rel = safe_relative_path(&String::from_utf8_lossy(&entry.path_bytes()), max_depth);
        let rel = match (rel, kind) {
            (Some(rel), EntryType::Regular | EntryType::Continuous | EntryType::Directory) => rel,
            // Links, devices, FIFOs and unsafe names.
            _ => {
                ctx.progress.skipped += 1;
                continue;
            }
        };
        if kind == EntryType::Directory {
            let dir = ctx.req.staging.join(&rel);
            fs::create_dir_all(&dir).map_err(|e| write_err(&dir, e))?;
        } else {
            let declared = entry.size();
            let modified = entry.header().mtime().ok().and_then(|s| i64::try_from(s).ok()).and_then(|s| unix_time(s, 0));
            ctx.copy_entry(&mut entry, &rel, declared, modified, &stream_error)?;
        }
        ctx.progress.entries += 1;
    }
    ctx.tick(true);
    Ok(())
}

/// `.gz`/`.bz2`/`.xz`/`.zst` holding one file: write it under the archive's name minus the suffix.
fn extract_compressed_file(ctx: &mut Ctx<'_, '_>) -> Result<(), ExtractError> {
    let first = ctx.req.parts.first().ok_or_else(|| ExtractError::MissingPart("archive".into()))?;
    let filename = first.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    let stem = super::detect::compressed_output_name(&filename);
    let rel = safe_relative_path(stem, 1).unwrap_or_else(|| PathBuf::from("extracted"));
    ctx.progress.total_entries = Some(1);
    ctx.tick(true);
    let mut reader = decompressor(ctx.req.format, ctx.req.parts)?;
    ctx.copy_entry(&mut reader, &rel, u64::MAX, None, &stream_error)?;
    ctx.progress.entries = 1;
    ctx.tick(true);
    Ok(())
}

// ---------------------------------------------------------------------------
// Commit staging → destination
// ---------------------------------------------------------------------------

/// "name.ext" → "name (1).ext", "name (2).ext"… until free.
fn unique_path(path: &Path) -> PathBuf {
    let parent = path.parent().unwrap_or(Path::new(""));
    let file = path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    let (stem, ext) = match file.rfind('.') {
        Some(i) if i > 0 => (&file[..i], &file[i..]),
        _ => (file.as_str(), ""),
    };
    (1..)
        .map(|n| parent.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .expect("unbounded range")
}

fn metadata_of(path: &Path) -> (u64, Option<SystemTime>, bool) {
    match fs::metadata(path) {
        Ok(m) => (if m.is_dir() { 0 } else { m.len() }, m.modified().ok(), m.is_dir()),
        Err(_) => (0, None, false),
    }
}

/// Staged entries whose destination path already exists, walking into folders
/// that will be merged, in the same order `commit` visits them.
fn find_conflicts(staging: &Path, dest: &Path, rel: &Path, out: &mut Vec<Conflict>) -> Result<(), ExtractError> {
    let mut entries: Vec<_> = fs::read_dir(staging)
        .map_err(|e| write_err(staging, e))?
        .collect::<Result<_, _>>()
        .map_err(|e| write_err(staging, e))?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let from = entry.path();
        let to = dest.join(entry.file_name());
        let rel = rel.join(entry.file_name());
        let is_dir = entry.file_type().map_err(|e| write_err(&from, e))?.is_dir();
        if is_dir && to.is_dir() {
            find_conflicts(&from, &to, &rel, out)?;
        } else if to.exists() {
            let (existing_size, existing_modified, existing_is_dir) = metadata_of(&to);
            let (incoming_size, incoming_modified, _) = metadata_of(&from);
            out.push(Conflict {
                path: rel,
                existing_size,
                existing_modified,
                existing_is_dir,
                incoming_size,
                incoming_modified,
                incoming_is_dir: is_dir,
            });
        }
    }
    Ok(())
}

fn commit(
    staging: &Path,
    dest: &Path,
    rel: &Path,
    policy_for: &dyn Fn(&Path) -> ConflictPolicy,
    skipped: &mut u64,
) -> Result<(), ExtractError> {
    let entries = fs::read_dir(staging).map_err(|e| write_err(staging, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| write_err(staging, e))?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        let rel = rel.join(entry.file_name());
        let is_dir = entry.file_type().map_err(|e| write_err(&from, e))?.is_dir();

        if is_dir {
            if to.is_dir() {
                // Merge into the existing folder, applying the policy per file.
                commit(&from, &to, &rel, policy_for, skipped)?;
                continue;
            }
            let target = if to.exists() {
                match policy_for(&rel) {
                    ConflictPolicy::Skip => {
                        *skipped += 1;
                        continue;
                    }
                    // Never replace a file with a folder; keep both.
                    _ => unique_path(&to),
                }
            } else {
                to
            };
            fs::rename(&from, &target).map_err(|e| write_err(&target, e))?;
            continue;
        }

        let target = if to.exists() {
            match policy_for(&rel) {
                ConflictPolicy::Skip => {
                    *skipped += 1;
                    continue;
                }
                ConflictPolicy::Overwrite if to.is_file() => {
                    fs::remove_file(&to).map_err(|e| write_err(&to, e))?;
                    to
                }
                _ => unique_path(&to),
            }
        } else {
            to
        };
        fs::rename(&from, &target).map_err(|e| write_err(&target, e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!("fdownly-extract-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_zip(path: &Path, entries: &[(&str, &[u8])], password: Option<&str>) {
        let mut w = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in entries {
            let mut opts = SimpleFileOptions::default();
            if let Some(pw) = password {
                opts = opts.with_aes_encryption(zip::AesMode::Aes256, pw);
            }
            w.start_file(*name, opts).unwrap();
            w.write_all(data).unwrap();
        }
        w.finish().unwrap();
    }

    fn run(
        tmp: &TempDir,
        format: ArchiveFormat,
        parts: &[PathBuf],
        password: Option<&str>,
        conflict: ConflictPolicy,
        limits: Limits,
    ) -> Result<Progress, ExtractError> {
        let dest = tmp.0.join("out");
        let staging = dest.join(".dlman-extract-test");
        let req = Request {
            format,
            parts,
            destination: &dest,
            staging: &staging,
            password,
            conflict,
            limits,
        };
        let r = extract(&req, &AtomicBool::new(false), &mut |_| {});
        assert!(!staging.exists(), "staging must be cleaned up");
        r
    }

    #[test]
    fn rejects_traversal_absolute_and_device_paths() {
        let ok = |s: &str| safe_relative_path(s, 64);
        assert_eq!(ok("a/b.txt"), Some(PathBuf::from("a").join("b.txt")));
        assert_eq!(ok("./a\\b.txt"), Some(PathBuf::from("a").join("b.txt")));
        for bad in [
            "../evil", "a/../../evil", "/etc/passwd", "\\\\server\\share\\x", "C:\\Windows\\x", "C:x",
            "file.txt:stream", "CON", "nul.txt", "com1.log", "lpt9", "trailing.", "space ", "", "./",
        ] {
            assert_eq!(ok(bad), None, "{bad:?} should be rejected");
        }
        assert!(ok("com0").is_some() && ok("console.txt").is_some());
        assert_eq!(safe_relative_path("a/b/c", 2), None);
    }

    #[test]
    fn multivolume_reads_across_boundaries() {
        let tmp = TempDir::new();
        let a = tmp.0.join("x.001");
        let b = tmp.0.join("x.002");
        fs::write(&a, b"hello ").unwrap();
        fs::write(&b, b"world").unwrap();
        let mut mv = MultiVolume::open(&[a, b]).unwrap();
        let mut s = String::new();
        mv.read_to_string(&mut s).unwrap();
        assert_eq!(s, "hello world");
        mv.seek(SeekFrom::End(-5)).unwrap();
        let mut tail = String::new();
        mv.read_to_string(&mut tail).unwrap();
        assert_eq!(tail, "world");
    }

    #[test]
    fn extracts_zip_and_skips_unsafe_entries() {
        let tmp = TempDir::new();
        let zip = tmp.0.join("a.zip");
        make_zip(&zip, &[("dir/ok.txt", b"ok"), ("../escape.txt", b"no"), ("CON", b"no")], None);
        let p = run(&tmp, ArchiveFormat::Zip, &[zip], None, ConflictPolicy::Rename, Limits::default()).unwrap();
        assert_eq!(fs::read(tmp.0.join("out/dir/ok.txt")).unwrap(), b"ok");
        assert!(!tmp.0.join("escape.txt").exists());
        assert_eq!(p.skipped, 2);
        assert_eq!(p.entries, 1);
    }

    #[test]
    fn split_zip_volumes_are_concatenated() {
        let tmp = TempDir::new();
        let whole = tmp.0.join("w.zip");
        make_zip(&whole, &[("big.bin", &vec![7u8; 50_000])], None);
        let bytes = fs::read(&whole).unwrap();
        let (x, y) = bytes.split_at(bytes.len() / 2);
        let p1 = tmp.0.join("w.zip.001");
        let p2 = tmp.0.join("w.zip.002");
        fs::write(&p1, x).unwrap();
        fs::write(&p2, y).unwrap();
        run(&tmp, ArchiveFormat::Zip, &[p1, p2.clone()], None, ConflictPolicy::Rename, Limits::default()).unwrap();
        assert_eq!(fs::read(tmp.0.join("out/big.bin")).unwrap().len(), 50_000);

        // Truncated set: the second volume is missing → damaged, not success.
        let err = run(&tmp, ArchiveFormat::Zip, &[tmp.0.join("w.zip.001")], None, ConflictPolicy::Rename, Limits::default());
        assert!(matches!(err, Err(ExtractError::Corrupt(_))), "{err:?}");
        let _ = p2;
    }

    #[test]
    fn encrypted_zip_needs_the_right_password() {
        let tmp = TempDir::new();
        let zip = tmp.0.join("s.zip");
        make_zip(&zip, &[("secret.txt", b"data")], Some("hunter2"));
        let parts = [zip];
        let r = |pw| run(&tmp, ArchiveFormat::Zip, &parts, pw, ConflictPolicy::Rename, Limits::default());
        assert_eq!(r(None).unwrap_err(), ExtractError::PasswordRequired);
        assert_eq!(r(Some("wrong")).unwrap_err(), ExtractError::WrongPassword);
        r(Some("hunter2")).unwrap();
        assert_eq!(fs::read(tmp.0.join("out/secret.txt")).unwrap(), b"data");
    }

    #[test]
    fn conflict_policies() {
        let tmp = TempDir::new();
        let zip = tmp.0.join("c.zip");
        make_zip(&zip, &[("f.txt", b"new")], None);
        let out = tmp.0.join("out");
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join("f.txt"), b"old").unwrap();
        let parts = [zip];
        let r = |c| run(&tmp, ArchiveFormat::Zip, &parts, None, c, Limits::default()).unwrap();

        assert_eq!(r(ConflictPolicy::Skip).skipped, 1);
        assert_eq!(fs::read(out.join("f.txt")).unwrap(), b"old");
        r(ConflictPolicy::Rename);
        assert_eq!(fs::read(out.join("f (1).txt")).unwrap(), b"new");
        assert_eq!(fs::read(out.join("f.txt")).unwrap(), b"old");
        r(ConflictPolicy::Overwrite);
        assert_eq!(fs::read(out.join("f.txt")).unwrap(), b"new");
    }

    #[test]
    fn ask_policy_applies_each_decision() {
        let tmp = TempDir::new();
        let zip = tmp.0.join("a.zip");
        make_zip(&zip, &[("a.txt", b"new-a"), ("d/b.txt", b"new-b"), ("c.txt", b"new-c"), ("fresh.txt", b"x")], None);
        let out = tmp.0.join("out");
        fs::create_dir_all(out.join("d")).unwrap();
        fs::write(out.join("a.txt"), b"old-a").unwrap();
        fs::write(out.join("d/b.txt"), b"old-b").unwrap();
        fs::write(out.join("c.txt"), b"old-c").unwrap();
        let parts = [zip];
        let staging = out.join(".dlman-extract-ask");
        let req = Request {
            format: ArchiveFormat::Zip,
            parts: &parts,
            destination: &out,
            staging: &staging,
            password: None,
            conflict: ConflictPolicy::Ask,
            limits: Limits::default(),
        };
        let mut asked = Vec::new();
        let p = extract_with(&req, &AtomicBool::new(false), &mut |_| {}, &mut |c| {
            asked = c.iter().map(|c| c.path.clone()).collect();
            assert_eq!(c[0].existing_size, 5);
            assert_eq!(c[0].incoming_size, 5);
            Ok(vec![ConflictPolicy::Overwrite, ConflictPolicy::Skip, ConflictPolicy::Rename])
        })
        .unwrap();
        assert_eq!(asked, vec![PathBuf::from("a.txt"), PathBuf::from("c.txt"), Path::new("d").join("b.txt")]);
        assert_eq!(fs::read(out.join("a.txt")).unwrap(), b"new-a");
        assert_eq!(fs::read(out.join("c.txt")).unwrap(), b"old-c");
        assert_eq!(fs::read(out.join("d/b.txt")).unwrap(), b"old-b");
        assert_eq!(fs::read(out.join("d/b (1).txt")).unwrap(), b"new-b");
        assert_eq!(fs::read(out.join("fresh.txt")).unwrap(), b"x");
        assert_eq!(p.skipped, 1);

        // Declining (cancel) commits nothing.
        let err = extract_with(&req, &AtomicBool::new(false), &mut |_| {}, &mut |_| Err(ExtractError::Cancelled));
        assert_eq!(err.unwrap_err(), ExtractError::Cancelled);
        assert!(!staging.exists());
        assert!(!out.join("a (1).txt").exists());
    }

    #[test]
    fn limits_stop_bombs_before_writing() {
        let tmp = TempDir::new();
        let zip = tmp.0.join("bomb.zip");
        make_zip(&zip, &[("zeros", &vec![0u8; 2_000_000])], None);
        let limits = Limits { ratio_floor_bytes: 1_000, max_ratio: 10, ..Limits::default() };
        let err = run(&tmp, ArchiveFormat::Zip, &[zip.clone()], None, ConflictPolicy::Rename, limits);
        assert!(matches!(err, Err(ExtractError::Limit(_))), "{err:?}");
        assert!(!tmp.0.join("out/zeros").exists());

        let limits = Limits { max_entries: 0, ..Limits::default() };
        assert!(matches!(
            run(&tmp, ArchiveFormat::Zip, &[zip], None, ConflictPolicy::Rename, limits),
            Err(ExtractError::Limit(_))
        ));
    }

    #[test]
    fn extracts_7z_including_encrypted() {
        let tmp = TempDir::new();
        let src = tmp.0.join("src");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("sub/a.txt"), b"seven").unwrap();

        let plain = tmp.0.join("p.7z");
        sevenz_rust2::compress_to_path(&src, &plain).unwrap();
        run(&tmp, ArchiveFormat::SevenZip, &[plain], None, ConflictPolicy::Rename, Limits::default()).unwrap();
        assert_eq!(fs::read(tmp.0.join("out/sub/a.txt")).unwrap(), b"seven");

        let enc = tmp.0.join("e.7z");
        sevenz_rust2::compress_to_path_encrypted(&src, &enc, "pw".into()).unwrap();
        let parts = [enc];
        let r = |pw| run(&tmp, ArchiveFormat::SevenZip, &parts, pw, ConflictPolicy::Overwrite, Limits::default());
        assert_eq!(r(None).unwrap_err(), ExtractError::PasswordRequired);
        assert_eq!(r(Some("nope")).unwrap_err(), ExtractError::WrongPassword);
        r(Some("pw")).unwrap();
    }

    // -- RAR ---------------------------------------------------------------

    fn rar_builder(version: rars::ArchiveVersion, password: Option<&str>) -> rars::Builder {
        let mut b = rars::Builder::new(version).password(password.map(|p| p.as_bytes().to_vec()));
        b.add_directory(b"docs".to_vec(), None, None).unwrap();
        b.add_bytes(b"docs/readme.txt".to_vec(), b"hello rar".to_vec(), None, None).unwrap();
        b.add_bytes(b"data.bin".to_vec(), (0..40_000u32).map(|i| (i % 251) as u8).collect(), None, None)
            .unwrap();
        b
    }

    fn check_rar_output(tmp: &TempDir) {
        assert_eq!(fs::read(tmp.0.join("out/docs/readme.txt")).unwrap(), b"hello rar");
        let data = fs::read(tmp.0.join("out/data.bin")).unwrap();
        assert_eq!(data.len(), 40_000);
        assert!(data.iter().enumerate().all(|(i, &b)| b == (i % 251) as u8));
    }

    #[test]
    fn extracts_rar4_and_rar5() {
        for version in [rars::ArchiveVersion::Rar29, rars::ArchiveVersion::Rar50] {
            let tmp = TempDir::new();
            let rar = tmp.0.join("a.rar");
            fs::write(&rar, rar_builder(version, None).to_bytes().unwrap()).unwrap();
            let p = run(&tmp, ArchiveFormat::Rar, &[rar], None, ConflictPolicy::Rename, Limits::default())
                .unwrap_or_else(|e| panic!("{version:?}: {e}"));
            check_rar_output(&tmp);
            assert_eq!(p.total_bytes, Some(40_009));
        }
    }

    #[test]
    fn extracts_multivolume_rar() {
        for version in [rars::ArchiveVersion::Rar29, rars::ArchiveVersion::Rar50] {
            let tmp = TempDir::new();
            let volumes = rar_builder(version, None).store(true).volume_size(Some(8_192)).build_volumes(None).unwrap();
            assert!(volumes.len() > 2, "{version:?} should span volumes");
            let parts: Vec<PathBuf> = volumes
                .iter()
                .enumerate()
                .map(|(i, bytes)| {
                    let p = tmp.0.join(format!("v.part{}.rar", i + 1));
                    fs::write(&p, bytes).unwrap();
                    p
                })
                .collect();
            run(&tmp, ArchiveFormat::Rar, &parts, None, ConflictPolicy::Rename, Limits::default())
                .unwrap_or_else(|e| panic!("{version:?}: {e}"));
            check_rar_output(&tmp);

            // A missing middle volume fails instead of producing partial output.
            let gap = [parts[0].clone(), parts[2].clone()];
            let err = run(&tmp, ArchiveFormat::Rar, &gap, None, ConflictPolicy::Overwrite, Limits::default());
            assert!(err.is_err(), "{version:?}: gap must fail");
        }
    }

    #[test]
    fn encrypted_rar_needs_the_right_password() {
        for (version, headers) in [
            (rars::ArchiveVersion::Rar29, false),
            (rars::ArchiveVersion::Rar50, false),
            (rars::ArchiveVersion::Rar50, true),
        ] {
            let tmp = TempDir::new();
            let rar = tmp.0.join("s.rar");
            let b = rar_builder(version, Some("hunter2")).header_encryption(headers);
            fs::write(&rar, b.to_bytes().unwrap()).unwrap();
            let parts = [rar];
            let r = |pw| run(&tmp, ArchiveFormat::Rar, &parts, pw, ConflictPolicy::Overwrite, Limits::default());
            assert_eq!(r(None).unwrap_err(), ExtractError::PasswordRequired, "{version:?} headers={headers}");
            assert_eq!(r(Some("wrong")).unwrap_err(), ExtractError::WrongPassword, "{version:?} headers={headers}");
            assert!(!tmp.0.join("out/data.bin").exists());
            r(Some("hunter2")).unwrap();
            check_rar_output(&tmp);
        }
    }

    #[test]
    fn rar_respects_limits() {
        let tmp = TempDir::new();
        let rar = tmp.0.join("big.rar");
        let mut b = rars::Builder::new(rars::ArchiveVersion::Rar50);
        b.add_bytes(b"zeros".to_vec(), vec![0u8; 2_000_000], None, None).unwrap();
        fs::write(&rar, b.to_bytes().unwrap()).unwrap();
        let limits = Limits { ratio_floor_bytes: 1_000, max_ratio: 10, ..Limits::default() };
        let err = run(&tmp, ArchiveFormat::Rar, &[rar], None, ConflictPolicy::Rename, limits);
        assert!(matches!(err, Err(ExtractError::Limit(_))), "{err:?}");
        assert!(!tmp.0.join("out/zeros").exists());
    }

    // -- tar and compressed files --------------------------------------------

    /// A tarball with a file, a directory, a symlink and a traversal entry.
    fn make_tar() -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_size(5);
        h.set_mode(0o644);
        h.set_cksum();
        b.append_data(&mut h, "dir/file.txt", &b"tarry"[..]).unwrap();

        let mut link = tar::Header::new_gnu();
        link.set_entry_type(tar::EntryType::Symlink);
        link.set_size(0);
        b.append_link(&mut link, "dir/link", "/etc/passwd").unwrap();

        let mut evil = tar::Header::new_old();
        evil.set_size(4);
        let name = b"../evil.txt";
        evil.as_old_mut().name[..name.len()].copy_from_slice(name);
        evil.set_cksum();
        b.append(&evil, &b"evil"[..]).unwrap();
        b.into_inner().unwrap()
    }

    fn compress(format: ArchiveFormat, data: &[u8]) -> Vec<u8> {
        match format {
            ArchiveFormat::Tar => data.to_vec(),
            ArchiveFormat::TarGz | ArchiveFormat::Gz => {
                let mut w = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
                w.write_all(data).unwrap();
                w.finish().unwrap()
            }
            ArchiveFormat::TarBz2 | ArchiveFormat::Bz2 => {
                let mut w = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
                w.write_all(data).unwrap();
                w.finish().unwrap()
            }
            ArchiveFormat::TarXz | ArchiveFormat::Xz => {
                let mut w = lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(1)).unwrap();
                w.write_all(data).unwrap();
                w.finish().unwrap()
            }
            ArchiveFormat::TarZst | ArchiveFormat::Zst => {
                // Two frames back to back, as parallel zstd writes them.
                let (a, b) = data.split_at(data.len() / 2);
                let mut out = ruzstd::encoding::compress_to_vec(a, ruzstd::encoding::CompressionLevel::Fastest);
                out.extend(ruzstd::encoding::compress_to_vec(b, ruzstd::encoding::CompressionLevel::Fastest));
                out
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn extracts_tarballs_and_skips_links_and_traversal() {
        let tar = make_tar();
        for (format, name) in [
            (ArchiveFormat::Tar, "t.tar"),
            (ArchiveFormat::TarGz, "t.tar.gz"),
            (ArchiveFormat::TarBz2, "t.tar.bz2"),
            (ArchiveFormat::TarXz, "t.tar.xz"),
            (ArchiveFormat::TarZst, "t.tar.zst"),
        ] {
            let tmp = TempDir::new();
            let path = tmp.0.join(name);
            fs::write(&path, compress(format, &tar)).unwrap();
            let p = run(&tmp, format, &[path], None, ConflictPolicy::Rename, Limits::default())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(fs::read(tmp.0.join("out/dir/file.txt")).unwrap(), b"tarry", "{name}");
            assert!(!tmp.0.join("out/dir/link").exists() && !tmp.0.join("evil.txt").exists());
            assert_eq!((p.entries, p.skipped), (1, 2), "{name}");
        }
    }

    #[test]
    fn extracts_single_compressed_files() {
        let data: Vec<u8> = (0..100_000u32).map(|i| (i * 7 % 256) as u8).collect();
        for (format, name) in [
            (ArchiveFormat::Gz, "disk.img.gz"),
            (ArchiveFormat::Bz2, "disk.img.bz2"),
            (ArchiveFormat::Xz, "disk.img.xz"),
            (ArchiveFormat::Zst, "disk.img.zst"),
        ] {
            let tmp = TempDir::new();
            let path = tmp.0.join(name);
            fs::write(&path, compress(format, &data)).unwrap();
            run(&tmp, format, &[path.clone()], None, ConflictPolicy::Rename, Limits::default())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(fs::read(tmp.0.join("out/disk.img")).unwrap(), data, "{name}");

            // Truncated stream → damaged, nothing committed.
            let bytes = fs::read(&path).unwrap();
            fs::write(&path, &bytes[..bytes.len() * 3 / 4]).unwrap();
            let err = run(&tmp, format, &[path], None, ConflictPolicy::Rename, Limits::default());
            assert!(matches!(err, Err(ExtractError::Corrupt(_))), "{name}: {err:?}");
            assert!(!tmp.0.join("out/disk (1).img").exists(), "{name}");
        }
    }

    #[test]
    fn streaming_formats_stop_bombs() {
        let tmp = TempDir::new();
        let path = tmp.0.join("zeros.gz");
        fs::write(&path, compress(ArchiveFormat::Gz, &vec![0u8; 3_000_000])).unwrap();
        let limits = Limits { ratio_floor_bytes: 100_000, max_ratio: 50, ..Limits::default() };
        let err = run(&tmp, ArchiveFormat::Gz, &[path], None, ConflictPolicy::Rename, limits);
        assert!(matches!(err, Err(ExtractError::Limit(_))), "{err:?}");
        assert!(!tmp.0.join("out/zeros").exists());
    }

    // -- spanned ZIP and split tarballs ------------------------------------

    /// Convert an ordinary single-volume ZIP into a split set the way
    /// WinZip/Info-ZIP write it: split signature first, offsets relative to
    /// their volume, end record in the last (`.zip`) volume. Volumes are cut
    /// every `chunk` bytes, so headers may straddle volume boundaries.
    fn to_spanned(zip: &[u8], chunk: usize) -> Vec<Vec<u8>> {
        let eocd = zip.len() - 22;
        assert_eq!(&zip[eocd..eocd + 4], EOCD_SIG);
        let mut data = b"PK\x07\x08".to_vec();
        data.extend_from_slice(zip);
        let shift = 4u64;
        let cd_off = le32(zip, eocd + 16) + shift;
        let entries = le16(zip, eocd + 10) as usize;
        let body_end = data.len() - 22; // the end record goes into the last volume whole
        let starts: Vec<u64> = (0..body_end).step_by(chunk).map(|s| s as u64).collect();
        let locate = |abs: u64| {
            let disk = starts.partition_point(|&s| s <= abs) - 1;
            (disk as u64, abs - starts[disk])
        };
        let mut at = cd_off as usize;
        for _ in 0..entries {
            let (disk, rel) = locate(le32(&data, at + 42) + shift);
            data[at + 34..at + 36].copy_from_slice(&(disk as u16).to_le_bytes());
            data[at + 42..at + 46].copy_from_slice(&(rel as u32).to_le_bytes());
            at += 46 + (le16(&data, at + 28) + le16(&data, at + 30) + le16(&data, at + 32)) as usize;
        }
        let (cd_disk, cd_rel) = locate(cd_off);
        let last = (starts.len() - 1) as u16;
        let e = body_end;
        data[e + 4..e + 6].copy_from_slice(&last.to_le_bytes());
        data[e + 6..e + 8].copy_from_slice(&(cd_disk as u16).to_le_bytes());
        data[e + 16..e + 20].copy_from_slice(&(cd_rel as u32).to_le_bytes());
        starts
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                let end = if i + 1 == starts.len() { data.len() } else { starts[i + 1] as usize };
                data[s as usize..end].to_vec()
            })
            .collect()
    }

    fn write_spanned(tmp: &TempDir, volumes: &[Vec<u8>]) -> Vec<PathBuf> {
        volumes
            .iter()
            .enumerate()
            .map(|(i, bytes)| {
                let name =
                    if i + 1 == volumes.len() { "s.zip".to_string() } else { format!("s.z{:02}", i + 1) };
                let p = tmp.0.join(name);
                fs::write(&p, bytes).unwrap();
                p
            })
            .collect()
    }

    #[test]
    fn extracts_spanned_zip() {
        let tmp = TempDir::new();
        let src = tmp.0.join("src.zip");
        let big: Vec<u8> = (0..60_000u32).map(|i| (i * 31 % 253) as u8).collect();
        make_zip(&src, &[("a/one.txt", b"first"), ("b/big.bin", &big), ("c.txt", b"last")], None);
        let zip = fs::read(&src).unwrap();
        fs::remove_file(&src).unwrap();

        for chunk in [7_000, 24_999, 1_000_000] {
            let parts = write_spanned(&tmp, &to_spanned(&zip, chunk));
            let p = run(&tmp, ArchiveFormat::Zip, &parts, None, ConflictPolicy::Overwrite, Limits::default())
                .unwrap_or_else(|e| panic!("chunk {chunk}: {e}"));
            assert_eq!(p.entries, 3, "chunk {chunk}");
            assert_eq!(fs::read(tmp.0.join("out/a/one.txt")).unwrap(), b"first");
            assert_eq!(fs::read(tmp.0.join("out/b/big.bin")).unwrap(), big);
            assert_eq!(fs::read(tmp.0.join("out/c.txt")).unwrap(), b"last");
            for part in parts {
                fs::remove_file(part).unwrap();
            }
        }
    }

    #[test]
    fn spanned_zip_with_a_missing_volume_fails() {
        let tmp = TempDir::new();
        let src = tmp.0.join("src.zip");
        let mut x = 0x2545_F491u32;
        let noisy: Vec<u8> = (0..30_000)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x as u8
            })
            .collect();
        make_zip(&src, &[("big.bin", &noisy)], None);
        let zip = fs::read(&src).unwrap();
        let volumes = to_spanned(&zip, 5_000);
        assert!(volumes.len() > 3);
        let parts = write_spanned(&tmp, &volumes);
        let gap: Vec<PathBuf> = parts.iter().enumerate().filter(|(i, _)| *i != 1).map(|(_, p)| p.clone()).collect();
        let err = run(&tmp, ArchiveFormat::Zip, &gap, None, ConflictPolicy::Rename, Limits::default());
        assert!(matches!(err, Err(ExtractError::MissingPart(_))), "{err:?}");
        assert!(!tmp.0.join("out/big.bin").exists());
    }

    #[test]
    fn spanned_zip_handles_encryption() {
        let tmp = TempDir::new();
        let src = tmp.0.join("src.zip");
        make_zip(&src, &[("secret.txt", &vec![b'x'; 20_000])], Some("pw"));
        let parts = write_spanned(&tmp, &to_spanned(&fs::read(&src).unwrap(), 4_096));
        let r = |pw| run(&tmp, ArchiveFormat::Zip, &parts, pw, ConflictPolicy::Overwrite, Limits::default());
        assert_eq!(r(None).unwrap_err(), ExtractError::PasswordRequired);
        assert_eq!(r(Some("nope")).unwrap_err(), ExtractError::WrongPassword);
        r(Some("pw")).unwrap();
        assert_eq!(fs::read(tmp.0.join("out/secret.txt")).unwrap().len(), 20_000);
    }

    #[test]
    fn extracts_split_tarballs_and_compressed_files() {
        let tar = make_tar();
        let tgz = compress(ArchiveFormat::TarGz, &tar);
        let tmp = TempDir::new();
        let parts: Vec<PathBuf> = tgz
            .chunks(tgz.len() / 3 + 1)
            .enumerate()
            .map(|(i, c)| {
                let p = tmp.0.join(format!("t.tar.gz.{:03}", i + 1));
                fs::write(&p, c).unwrap();
                p
            })
            .collect();
        assert_eq!(parts.len(), 3);
        run(&tmp, ArchiveFormat::TarGz, &parts, None, ConflictPolicy::Rename, Limits::default()).unwrap();
        assert_eq!(fs::read(tmp.0.join("out/dir/file.txt")).unwrap(), b"tarry");

        // Missing last volume → damaged stream, nothing committed.
        let err = run(&tmp, ArchiveFormat::TarGz, &parts[..2], None, ConflictPolicy::Rename, Limits::default());
        assert!(matches!(err, Err(ExtractError::Corrupt(_))), "{err:?}");

        let data: Vec<u8> = (0..50_000u32).map(|i| (i % 97) as u8).collect();
        let xz = compress(ArchiveFormat::Xz, &data);
        let (a, b) = xz.split_at(xz.len() / 2);
        let pa = tmp.0.join("disk.img.xz.aa");
        let pb = tmp.0.join("disk.img.xz.ab");
        fs::write(&pa, a).unwrap();
        fs::write(&pb, b).unwrap();
        run(&tmp, ArchiveFormat::Xz, &[pa, pb], None, ConflictPolicy::Rename, Limits::default()).unwrap();
        assert_eq!(fs::read(tmp.0.join("out/disk.img")).unwrap(), data);
    }
}
