//! Archive set detection (design.md §11.1).
//!
//! Groups files by exact volume-naming schemes only (`.part01.rar`, `.rar` +
//! `.r00`, `.7z.001`, `.zip.001`, `.z01` + `.zip`) and never by a loose common
//! prefix, so unrelated files with similar names stay apart. Tarballs and
//! compressed files can also be split into numbered or lettered volumes.

use fdownly_types::{ArchiveFormat, ArchivePart, ArchiveSet, ArchiveSetState, DownloadStatus};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// Volume naming scheme. Sets only ever group volumes of the same scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Scheme {
    /// `name.part01.rar` (first volume 1)
    RarPart,
    /// `name.rar`, `name.r00`, `name.r01`… (`.rar` is volume 0)
    RarOld,
    /// `name.7z`
    SevenZip,
    /// `name.7z.001`… (byte-split)
    SevenZipSplit,
    /// `name.zip`, or the last volume of a spanned set with `name.z01`…
    Zip,
    /// `name.zip.001`… (byte-split)
    ZipSplit,
    /// One self-contained file: a tarball or a single compressed file.
    Single(ArchiveFormat),
    /// A tarball or compressed file cut into byte-split volumes.
    SingleSplit(ArchiveFormat, SplitStyle),
}

/// How byte-split volumes of a tarball or compressed file are numbered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SplitStyle {
    /// `.001`, `.002`… (7-Zip, HJSplit): first volume 1.
    Numeric,
    /// `.00`, `.01`… (`split -d`): first volume 0.
    NumericFromZero,
    /// `.aa`, `.ab`… (`split`): first volume 0.
    Letters,
}

/// Single-file suffixes, longest first so `.tar.gz` wins over `.gz`.
const SINGLE_SUFFIXES: &[(&str, ArchiveFormat)] = &[
    (".tar.gz", ArchiveFormat::TarGz),
    (".tar.bz2", ArchiveFormat::TarBz2),
    (".tar.xz", ArchiveFormat::TarXz),
    (".tar.zst", ArchiveFormat::TarZst),
    (".tbz2", ArchiveFormat::TarBz2),
    (".tzst", ArchiveFormat::TarZst),
    (".tgz", ArchiveFormat::TarGz),
    (".tbz", ArchiveFormat::TarBz2),
    (".txz", ArchiveFormat::TarXz),
    (".tar", ArchiveFormat::Tar),
    (".bz2", ArchiveFormat::Bz2),
    (".zst", ArchiveFormat::Zst),
    (".gz", ArchiveFormat::Gz),
    (".xz", ArchiveFormat::Xz),
];

/// Format and name without its suffix for a tarball or single compressed file.
fn single_suffix(filename: &str) -> Option<(ArchiveFormat, &str)> {
    let lower = filename.to_ascii_lowercase();
    SINGLE_SUFFIXES.iter().find_map(|&(suffix, format)| {
        let stem_len = lower.len().checked_sub(suffix.len())?;
        (lower.ends_with(suffix) && stem_len > 0).then(|| (format, &filename[..stem_len]))
    })
}

/// Name without its archive suffix, used for the extraction folder:
/// `x.tar.gz` → `x`, `x.rar` → `x`.
pub fn archive_stem(name: &str) -> &str {
    if let Some((_, stem)) = single_suffix(name) {
        return stem;
    }
    name.rsplit_once('.').map(|(s, _)| s).filter(|s| !s.is_empty()).unwrap_or(name)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Volume {
    scheme: Scheme,
    /// Base name with original case, without volume suffixes.
    base: String,
    index: u32,
    /// Zero-padding width of the volume number (for naming missing parts).
    width: usize,
    /// `.zNN` volume of a spanned ZIP.
    spanned: bool,
}

/// Split a trailing run of ASCII digits: "part01" → ("part", "01").
fn trailing_digits(s: &str) -> (&str, &str) {
    let cut = s.len() - s.bytes().rev().take_while(|b| b.is_ascii_digit()).count();
    s.split_at(cut)
}

/// `x.tar.gz.001`, `x.tar.gz.00`, `x.tar.gz.aa`: a split tarball or compressed file.
/// `base` keeps the whole name before the volume suffix (`x.tar.gz`).
fn split_single(filename: &str) -> Option<Volume> {
    // `x.tar.gz` is a gzip tarball, not volume "gz" of a split `x.tar`.
    if single_suffix(filename).is_some() {
        return None;
    }
    let (stem, ext) = filename.rsplit_once('.')?;
    let (format, _) = single_suffix(stem)?;
    let lower = ext.to_ascii_lowercase();
    let (style, index) = if lower.len() >= 3 && lower.bytes().all(|b| b.is_ascii_digit()) {
        (SplitStyle::Numeric, lower.parse().ok()?)
    } else if lower.len() == 2 && lower.bytes().all(|b| b.is_ascii_digit()) {
        (SplitStyle::NumericFromZero, lower.parse().ok()?)
    } else if lower.len() == 2 && lower.bytes().all(|b| b.is_ascii_lowercase()) {
        let b = lower.as_bytes();
        (SplitStyle::Letters, (b[0] - b'a') as u32 * 26 + (b[1] - b'a') as u32)
    } else {
        return None;
    };
    Some(Volume {
        scheme: Scheme::SingleSplit(format, style),
        base: stem.to_string(),
        index,
        width: ext.len(),
        spanned: false,
    })
}

/// Output name for a single compressed file, from its first volume:
/// `disk.img.xz` and `disk.img.xz.001` both give `disk.img`.
pub fn compressed_output_name(filename: &str) -> &str {
    match split_single(filename) {
        Some(_) => archive_stem(filename.rsplit_once('.').map(|(s, _)| s).unwrap_or(filename)),
        None => archive_stem(filename),
    }
}

fn classify(filename: &str) -> Option<Volume> {
    if let Some(v) = split_single(filename) {
        return Some(v);
    }
    if let Some((format, stem)) = single_suffix(filename) {
        return Some(Volume {
            scheme: Scheme::Single(format),
            base: stem.to_string(),
            index: 0,
            width: 0,
            spanned: false,
        });
    }
    let lower = filename.to_ascii_lowercase();
    let (stem, ext) = lower.rsplit_once('.')?;
    let base_of = |len: usize| filename[..len].to_string();
    let vol = |scheme, base: String, index, width, spanned| {
        (!base.is_empty()).then_some(Volume { scheme, base, index, width, spanned })
    };

    match ext {
        "rar" => {
            // name.partNN.rar
            if let Some((pre, part)) = stem.rsplit_once('.') {
                let (word, digits) = trailing_digits(part);
                if word == "part" && !digits.is_empty() {
                    let n: u32 = digits.parse().ok()?;
                    return vol(Scheme::RarPart, base_of(pre.len()), n, digits.len(), false);
                }
            }
            vol(Scheme::RarOld, base_of(stem.len()), 0, 2, false)
        }
        "7z" => vol(Scheme::SevenZip, base_of(stem.len()), 0, 0, false),
        "zip" => vol(Scheme::Zip, base_of(stem.len()), 0, 0, false),
        _ => {
            let digits_only = !ext.is_empty() && ext.bytes().all(|b| b.is_ascii_digit());
            // name.7z.001 / name.zip.001
            if digits_only && ext.len() >= 3 {
                let n: u32 = ext.parse().ok()?;
                if let Some(pre) = stem.strip_suffix(".7z") {
                    return vol(Scheme::SevenZipSplit, base_of(pre.len()), n, ext.len(), false);
                }
                if let Some(pre) = stem.strip_suffix(".zip") {
                    return vol(Scheme::ZipSplit, base_of(pre.len()), n, ext.len(), false);
                }
                return None;
            }
            // name.r00 / name.z01
            // Sibling scans see arbitrary filenames. Only split after an ASCII
            // volume prefix, so an unrelated Unicode extension cannot abort the scan.
            if !ext.starts_with(['r', 'z']) {
                return None;
            }
            let (letter, digits) = ext.split_at(1);
            if digits.len() >= 2 && digits.bytes().all(|b| b.is_ascii_digit()) {
                let n: u32 = digits.parse().ok()?;
                return match letter {
                    "r" => vol(Scheme::RarOld, base_of(stem.len()), n + 1, digits.len(), false),
                    "z" => vol(Scheme::Zip, base_of(stem.len()), n, digits.len(), true),
                    _ => None,
                };
            }
            None
        }
    }
}

/// A file that may belong to an archive set: a tracked download and/or a file on disk.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub directory: PathBuf,
    pub filename: String,
    pub download_id: Option<Uuid>,
    pub download_status: Option<DownloadStatus>,
    pub on_disk: bool,
}

/// Whether a filename looks like any archive volume (used to pick directories to scan).
pub fn is_archive_name(filename: &str) -> bool {
    classify(filename).is_some()
}

fn volume_filename(scheme: Scheme, base: &str, index: u32, width: usize) -> String {
    match scheme {
        Scheme::RarPart => format!("{base}.part{index:0width$}.rar"),
        Scheme::RarOld if index == 0 => format!("{base}.rar"),
        Scheme::RarOld => format!("{base}.r{:0width$}", index - 1),
        Scheme::SevenZipSplit => format!("{base}.7z.{index:0width$}"),
        Scheme::ZipSplit => format!("{base}.zip.{index:0width$}"),
        Scheme::Zip => format!("{base}.z{index:0width$}"),
        Scheme::SevenZip => format!("{base}.7z"),
        Scheme::Single(_) => base.to_string(),
        Scheme::SingleSplit(_, SplitStyle::Letters) => {
            let (a, b) = ((index / 26) as u8 + b'a', (index % 26) as u8 + b'a');
            format!("{base}.{}{}", a as char, b as char)
        }
        Scheme::SingleSplit(..) => format!("{base}.{index:0width$}"),
    }
}

fn dir_key(dir: &Path) -> String {
    dir.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// Stable archive-set identity.
pub fn set_key(dir: &Path, base: &str, format: ArchiveFormat) -> String {
    format!("{}|{}|{}", dir_key(dir), base.to_lowercase(), format.as_str())
}

/// Group candidates into archive sets. Duplicate candidates for the same file
/// (a download whose file is also found on disk) are merged.
pub fn group_sets(candidates: Vec<Candidate>) -> Vec<ArchiveSet> {
    struct Group {
        dir: PathBuf,
        scheme: Scheme,
        base: String,
        width: usize,
        parts: BTreeMap<String, (Volume, Candidate)>,
    }
    let mut groups: BTreeMap<(String, String, Scheme), Group> = BTreeMap::new();

    for c in candidates {
        let Some(v) = classify(&c.filename) else { continue };
        // A single-file set is identified by its whole name (`x.tgz` and
        // `x.tar.gz` are two archives, not two volumes).
        let ident = match v.scheme {
            Scheme::Single(_) => c.filename.clone(),
            _ => v.base.clone(),
        };
        let key = (dir_key(&c.directory), ident.to_lowercase(), v.scheme);
        let g = groups.entry(key).or_insert_with(|| Group {
            dir: c.directory.clone(),
            scheme: v.scheme,
            base: ident,
            width: v.width,
            parts: BTreeMap::new(),
        });
        g.width = g.width.max(v.width);
        let file_key = c.filename.to_lowercase();
        match g.parts.get_mut(&file_key) {
            Some((_, existing)) => {
                existing.on_disk |= c.on_disk;
                if existing.download_id.is_none() {
                    existing.download_id = c.download_id;
                    existing.download_status = c.download_status;
                }
            }
            None => {
                g.parts.insert(file_key, (v, c));
            }
        }
    }

    let mut sets = Vec::new();
    for g in groups.into_values() {
        let (format, name) = match g.scheme {
            Scheme::RarPart | Scheme::RarOld => (ArchiveFormat::Rar, format!("{}.rar", g.base)),
            Scheme::SevenZip | Scheme::SevenZipSplit => (ArchiveFormat::SevenZip, format!("{}.7z", g.base)),
            Scheme::Zip | Scheme::ZipSplit => (ArchiveFormat::Zip, format!("{}.zip", g.base)),
            // `base` is the whole filename here.
            Scheme::Single(format) => (format, g.base.clone()),
            // `base` is the name before the volume suffix (`x.tar.gz`).
            Scheme::SingleSplit(format, _) => (format, g.base.clone()),
        };
        let spanned = g.scheme == Scheme::Zip && g.parts.values().any(|(v, _)| v.spanned);

        let mut parts: Vec<ArchivePart> = g
            .parts
            .values()
            .map(|(v, c)| ArchivePart {
                filename: c.filename.clone(),
                path: g.dir.join(&c.filename),
                // The `.zip` of a spanned set is its last volume.
                index: if spanned && !v.spanned { u32::MAX } else { v.index },
                download_id: c.download_id,
                download_status: c.download_status,
                ready: c.on_disk
                    && c.download_status.map_or(true, |s| s == DownloadStatus::Completed),
            })
            .collect();
        parts.sort_by_key(|p| p.index);

        let multipart = parts.len() > 1
            || spanned
            || matches!(
                g.scheme,
                Scheme::RarPart | Scheme::SevenZipSplit | Scheme::ZipSplit | Scheme::SingleSplit(..)
            );

        // Gaps in the numbered sequence. The last volume cannot be known from
        // names alone; extraction reports a truncated set.
        let mut missing = Vec::new();
        let first = match g.scheme {
            Scheme::RarPart | Scheme::SevenZipSplit | Scheme::ZipSplit => Some(1),
            Scheme::RarOld => Some(0),
            Scheme::Zip if spanned => Some(1),
            Scheme::SingleSplit(_, SplitStyle::Numeric) => Some(1),
            Scheme::SingleSplit(..) => Some(0),
            _ => None,
        };
        if let Some(first) = first {
            let present: std::collections::HashSet<u32> = parts.iter().map(|p| p.index).collect();
            let max = parts.iter().map(|p| p.index).filter(|&i| i != u32::MAX).max().unwrap_or(first);
            for i in first..=max {
                if !present.contains(&i) {
                    missing.push(volume_filename(g.scheme, &g.base, i, g.width));
                }
            }
            if spanned && !present.contains(&u32::MAX) {
                missing.push(format!("{}.zip", g.base));
            }
        }

        let state = if !missing.is_empty() || parts.iter().any(|p| !p.ready) {
            ArchiveSetState::WaitingForParts
        } else {
            ArchiveSetState::Ready
        };

        // A split set never shares a key with the unsplit file of the same name.
        let key_base = match g.scheme {
            Scheme::SingleSplit(..) => format!("{}.*", g.base),
            _ => g.base.clone(),
        };
        sets.push(ArchiveSet {
            key: set_key(&g.dir, &key_base, format),
            name,
            format,
            directory: g.dir,
            multipart,
            parts,
            missing_parts: missing,
            state,
            unsupported: None,
            has_password: false,
        });
    }
    sets
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(name: &str) -> Candidate {
        Candidate {
            directory: PathBuf::from("/dl"),
            filename: name.into(),
            download_id: None,
            download_status: None,
            on_disk: true,
        }
    }

    fn sets(names: &[&str]) -> Vec<ArchiveSet> {
        group_sets(names.iter().map(|n| disk(n)).collect())
    }

    #[test]
    fn classifies_volume_schemes() {
        let c = |n: &str| classify(n).map(|v| (v.scheme, v.base, v.index));
        assert_eq!(c("Movie.part01.rar"), Some((Scheme::RarPart, "Movie".into(), 1)));
        assert_eq!(c("Movie.rar"), Some((Scheme::RarOld, "Movie".into(), 0)));
        assert_eq!(c("Movie.r00"), Some((Scheme::RarOld, "Movie".into(), 1)));
        assert_eq!(c("data.7z.002"), Some((Scheme::SevenZipSplit, "data".into(), 2)));
        assert_eq!(c("data.zip.001"), Some((Scheme::ZipSplit, "data".into(), 1)));
        assert_eq!(c("data.z01").map(|v| v.0), Some(Scheme::Zip));
        assert_eq!(c("photo.jpg"), None);
        assert_eq!(c("setup.exe.001"), None);
        assert_eq!(c(".zip"), None);
        assert_eq!(c("report.part.rar"), Some((Scheme::RarOld, "report.part".into(), 0)));
    }

    #[test]
    fn groups_multipart_rar_and_reports_gaps() {
        let s = sets(&["Show.part1.rar", "Show.part3.rar", "Other.part1.rar"]);
        assert_eq!(s.len(), 2);
        let show = s.iter().find(|s| s.name == "Show.rar").unwrap();
        assert_eq!(show.parts.len(), 2);
        assert_eq!(show.missing_parts, vec!["Show.part2.rar"]);
        assert_eq!(show.state, ArchiveSetState::WaitingForParts);
        assert_eq!(show.unsupported, None);
    }

    #[test]
    fn padded_and_old_style_names() {
        let s = sets(&["a.part01.rar", "a.part03.rar"]);
        assert_eq!(s[0].missing_parts, vec!["a.part02.rar"]);
        let s = sets(&["b.r00", "b.r01"]);
        assert_eq!(s[0].missing_parts, vec!["b.rar"]);
    }

    #[test]
    fn later_tracked_volume_finds_disk_siblings_among_unrelated_files() {
        for names in [
            ["set.part01.rar", "set.part02.rar"],
            ["set.7z.001", "set.7z.002"],
            ["set.zip.001", "set.zip.002"],
            ["set.rar", "set.r00"],
            ["set.z01", "set.zip"],
        ] {
            for selected in names {
                let mut tracked = disk(selected);
                tracked.download_id = Some(Uuid::nil());
                tracked.download_status = Some(DownloadStatus::Completed);
                let siblings = ["notes.日本語", "other.", names[1], names[0]]
                    .into_iter()
                    .filter(|name| is_archive_name(name))
                    .map(disk);
                let sets = group_sets(std::iter::once(tracked).chain(siblings).collect());
                assert_eq!(sets.len(), 1);
                let set = &sets[0];
                assert_eq!(set.parts.len(), 2);
                assert_eq!(set.parts[0].filename, names[0]);
                assert!(set.missing_parts.is_empty(), "{selected}");
                assert_eq!(set.state, ArchiveSetState::Ready);
            }
        }
    }

    #[test]
    fn split_7z_waits_for_incomplete_download() {
        let mut c = vec![disk("big.7z.001")];
        c.push(Candidate {
            directory: PathBuf::from("/dl"),
            filename: "big.7z.002".into(),
            download_id: Some(Uuid::nil()),
            download_status: Some(DownloadStatus::Downloading),
            on_disk: false,
        });
        let s = group_sets(c);
        assert_eq!(s.len(), 1);
        assert!(s[0].multipart);
        assert!(s[0].missing_parts.is_empty());
        assert_eq!(s[0].state, ArchiveSetState::WaitingForParts);
    }

    #[test]
    fn single_archives_are_ready_and_unrelated_names_stay_apart() {
        let s = sets(&["photos.zip", "photos-2.zip", "photos.7z"]);
        assert_eq!(s.len(), 3);
        assert!(s.iter().all(|s| s.state == ArchiveSetState::Ready && !s.multipart));
        assert_ne!(s[0].key, s[1].key);
    }

    #[test]
    fn spanned_zip_orders_the_zip_last_and_download_merges_with_disk_file() {
        let s = sets(&["x.z02", "x.z01", "x.zip"]);
        assert_eq!(s[0].unsupported, None);
        assert_eq!(s[0].state, ArchiveSetState::Ready);
        let order: Vec<_> = s[0].parts.iter().map(|p| p.filename.as_str()).collect();
        assert_eq!(order, ["x.z01", "x.z02", "x.zip"]);
        assert_eq!(sets(&["y.z02", "y.zip"])[0].missing_parts, vec!["y.z01"]);
        assert_eq!(sets(&["w.z01"])[0].missing_parts, vec!["w.zip"]);

        let tracked = Candidate {
            download_id: Some(Uuid::nil()),
            download_status: Some(DownloadStatus::Completed),
            on_disk: false,
            ..disk("y.zip")
        };
        let s = group_sets(vec![tracked, disk("Y.ZIP")]);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].parts.len(), 1);
        assert!(s[0].parts[0].ready);
        assert_eq!(s[0].parts[0].download_id, Some(Uuid::nil()));
    }

    #[test]
    fn tarballs_and_compressed_files_are_single_sets() {
        let c = |n: &str| classify(n).map(|v| (v.scheme, v.base));
        assert_eq!(c("src.tar.gz"), Some((Scheme::Single(ArchiveFormat::TarGz), "src".into())));
        assert_eq!(c("src.TGZ"), Some((Scheme::Single(ArchiveFormat::TarGz), "src".into())));
        assert_eq!(c("disk.iso.xz"), Some((Scheme::Single(ArchiveFormat::Xz), "disk.iso".into())));
        assert_eq!(c("a.tar"), Some((Scheme::Single(ArchiveFormat::Tar), "a".into())));
        assert_eq!(c(".gz"), None);
        assert_eq!(archive_stem("src.tar.zst"), "src");
        assert_eq!(archive_stem("Movie.rar"), "Movie");

        let s = sets(&["x.tgz", "x.tar.gz", "x.gz"]);
        assert_eq!(s.len(), 3);
        assert!(s.iter().all(|s| s.state == ArchiveSetState::Ready && !s.multipart && s.parts.len() == 1));
        let names: Vec<_> = s.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"x.tgz") && names.contains(&"x.tar.gz") && names.contains(&"x.gz"));
    }

    #[test]
    fn split_tarballs_and_compressed_files() {
        let c = |n: &str| classify(n).map(|v| (v.scheme, v.base, v.index));
        let tgz = ArchiveFormat::TarGz;
        assert_eq!(c("src.tar.gz.001"), Some((Scheme::SingleSplit(tgz, SplitStyle::Numeric), "src.tar.gz".into(), 1)));
        assert_eq!(c("src.tar.gz.00"), Some((Scheme::SingleSplit(tgz, SplitStyle::NumericFromZero), "src.tar.gz".into(), 0)));
        assert_eq!(c("src.tar.gz.ab"), Some((Scheme::SingleSplit(tgz, SplitStyle::Letters), "src.tar.gz".into(), 1)));
        assert_eq!(c("notes.txt.aa"), None);
        assert_eq!(c("src.tar.gz").map(|v| v.0), Some(Scheme::Single(tgz)));
        assert_eq!(c("src.tar.xz").map(|v| v.0), Some(Scheme::Single(ArchiveFormat::TarXz)));
        assert_eq!(compressed_output_name("disk.img.xz.001"), "disk.img");
        assert_eq!(compressed_output_name("disk.img.xz"), "disk.img");

        let s = sets(&["src.tar.gz.001", "src.tar.gz.003", "src.tar.gz"]);
        assert_eq!(s.len(), 2, "the unsplit file is its own set");
        let split = s.iter().find(|s| s.multipart).unwrap();
        assert_eq!(split.name, "src.tar.gz");
        assert_eq!(split.format, tgz);
        assert_eq!(split.missing_parts, vec!["src.tar.gz.002"]);
        assert_ne!(s[0].key, s[1].key);

        let s = sets(&["b.tar.xz.ab", "b.tar.xz.aa"]);
        assert_eq!(s[0].state, ArchiveSetState::Ready);
        assert_eq!(s[0].parts[0].filename, "b.tar.xz.aa");
        assert_eq!(sets(&["d.tar.01"])[0].missing_parts, vec!["d.tar.00"]);
    }
}
