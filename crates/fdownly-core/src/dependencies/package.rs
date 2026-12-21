use super::{executable, Tool};
use anyhow::{bail, ensure, Context, Result};
use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::io::AsyncWriteExt;

const MAX: u64 = 512 * 1024 * 1024;
#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
pub(super) struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
    updated_at: String,
}
pub(super) struct VerifiedAsset {
    asset: Asset,
    pub digest: String,
    pub version: String,
}

fn source(tool: Tool, os: &str, arch: &str) -> Result<(&'static str, String)> {
    let arm = match arch {
        "aarch64" => true,
        "x86_64" => false,
        _ => bail!("Unsupported CPU: {arch}"),
    };
    Ok(match tool {
        Tool::YtDlp => (
            "yt-dlp/yt-dlp",
            match os {
                "windows" => {
                    // The unpacked build: the single .exe extracts itself to a
                    // temporary folder on every run, which takes seconds.
                    if arm {
                        "yt-dlp_win_arm64.zip"
                    } else {
                        "yt-dlp_win.zip"
                    }
                }
                "linux" => {
                    if arm {
                        "yt-dlp_linux_aarch64"
                    } else {
                        "yt-dlp_linux"
                    }
                }
                "macos" => "yt-dlp_macos",
                _ => bail!("Unsupported platform: {os}"),
            }
            .into(),
        ),
        Tool::Ffmpeg => {
            let (platform, ext) = match os {
                "windows" => ("win", "zip"),
                "linux" => ("linux", "tar.xz"),
                _ => bail!("Install FFmpeg and FFprobe on the system PATH for {os}"),
            };
            let cpu = if arm { "arm64" } else { "64" };
            (
                "FFmpeg-Builds/FFmpeg-Builds",
                format!("ffmpeg-master-latest-{platform}{cpu}-lgpl.{ext}"),
            )
        }
    })
}

fn select(release: GithubRelease, repo: &str, name: &str) -> Result<VerifiedAsset> {
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name == name)
        .context("No matching release asset")?;
    let tag = release.tag_name;
    ensure!(
        asset.browser_download_url
            == format!("https://github.com/{repo}/releases/download/{tag}/{name}"),
        "Unexpected download address"
    );
    ensure!((1..=MAX).contains(&asset.size), "Invalid package size");
    let digest = asset
        .digest
        .as_deref()
        .and_then(|v| v.strip_prefix("sha256:"))
        .context("Missing SHA-256")?;
    ensure!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid SHA-256"
    );
    let version = if tag == "latest" {
        asset.updated_at.clone()
    } else {
        tag
    };
    Ok(VerifiedAsset {
        digest: digest.to_ascii_lowercase(),
        asset,
        version,
    })
}

pub(super) async fn latest(t: Tool) -> Result<(Client, VerifiedAsset)> {
    let (repo, name) = source(t, std::env::consts::OS, std::env::consts::ARCH)?;
    let client = Client::builder()
        .user_agent("FDownly-tools")
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .timeout(Duration::from_secs(1800))
        .build()?;
    let release = client
        .get(format!(
            "https://api.github.com/repos/{repo}/releases/latest"
        ))
        .timeout(Duration::from_secs(30))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok((client, select(release, repo, &name)?))
}

fn verify(item: &VerifiedAsset, size: u64, hasher: Sha256) -> Result<()> {
    ensure!(
        size == item.asset.size && format!("{:x}", hasher.finalize()) == item.digest,
        "Package size or SHA-256 mismatch"
    );
    Ok(())
}

pub(super) async fn install(
    client: Client,
    item: VerifiedAsset,
    t: Tool,
    dir: PathBuf,
    progress: impl Fn(u64, u64) + Send,
) -> Result<()> {
    let file = dir.join("package");
    let mut response = client
        .get(&item.asset.browser_download_url)
        .send()
        .await?
        .error_for_status()?;
    let mut output =
        tokio::io::BufWriter::with_capacity(262144, tokio::fs::File::create_new(&file).await?);
    let mut hasher = Sha256::new();
    let mut size = 0;
    progress(0, item.asset.size);
    while let Some(chunk) = response.chunk().await? {
        size += chunk.len() as u64;
        ensure!(size <= item.asset.size, "Package exceeds advertised size");
        hasher.update(&chunk);
        output.write_all(&chunk).await?;
        progress(size, item.asset.size);
    }
    output.flush().await?;
    output.get_ref().sync_all().await?;
    drop(output);
    verify(&item, size, hasher)?;
    tokio::task::spawn_blocking(move || {
        if t == Tool::YtDlp && item.asset.name.ends_with(".zip") {
            extract_ytdlp(&file, &dir)?;
            fs::remove_file(file)?;
        } else if t == Tool::YtDlp {
            fs::rename(&file, dir.join(executable("yt-dlp")))?;
        } else {
            extract(&file, &dir, item.asset.name.ends_with(".zip"))?;
            fs::remove_file(file)?;
        }
        for name in t.programs() {
            let program = dir.join(executable(name));
            ensure!(program.metadata()?.len() > 0, "Empty {name}");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(program, fs::Permissions::from_mode(0o755))?;
            }
        }
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    Ok(())
}

// Never use archive paths as output paths. Ignore every entry except the two programs.
fn copy(name: &Path, dir: &Path, input: impl Read) -> Result<()> {
    if name.parent().and_then(Path::file_name) != Some("bin".as_ref()) {
        return Ok(());
    }
    for tool in Tool::Ffmpeg.programs() {
        let basename = executable(tool);
        if name.file_name() == Some(basename.as_ref()) {
            let mut out = fs::File::create_new(dir.join(basename))?;
            let n = io::copy(&mut input.take(MAX + 1), &mut out)?;
            ensure!(n > 0 && n <= MAX, "Invalid {tool} size");
            out.sync_all()?;
            break;
        }
    }
    Ok(())
}

fn extract(file: &Path, dir: &Path, is_zip: bool) -> Result<()> {
    let input = BufReader::new(fs::File::open(file)?);
    if is_zip {
        let mut archive = zip::ZipArchive::new(input)?;
        for i in 0..archive.len() {
            let entry = archive.by_index(i)?;
            if entry.is_file() && !entry.is_symlink() {
                if let Some(path) = entry.enclosed_name() {
                    copy(&path, dir, entry)?;
                }
            }
        }
    } else {
        let mut archive = tar::Archive::new(lzma_rust2::XzReader::new(input, true));
        for entry in archive.entries()? {
            let entry = entry?;
            if entry.header().entry_type().is_file() {
                let path = entry.path()?.into_owned();
                copy(&path, dir, entry)?;
            }
        }
    }
    Ok(())
}

/// yt-dlp's unpacked build: the program and its library folder, nothing else.
/// `enclosed_name` refuses absolute paths and `..`; the size is capped in total.
fn extract_ytdlp(file: &Path, dir: &Path) -> Result<()> {
    let mut archive = zip::ZipArchive::new(BufReader::new(fs::File::open(file)?))?;
    let program = executable("yt-dlp");
    let mut left = MAX;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if !entry.is_file() || entry.is_symlink() {
            continue;
        }
        let Some(name) = entry.enclosed_name() else {
            continue;
        };
        if name != Path::new(&program) && !name.starts_with(super::SUPPORT_DIR) {
            continue;
        }
        let path = dir.join(&name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = fs::File::create_new(path)?;
        let n = io::copy(&mut entry.take(left + 1), &mut out)?;
        ensure!(n <= left, "yt-dlp package is too large");
        left -= n;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_expected_programs_are_extracted_from_tar_xz() -> Result<()> {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("fdownly-archive-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir)?;
        let file = dir.join("archive");
        let mut archive = tar::Builder::new(Vec::new());
        for name in ["ffmpeg", "ffprobe", "unexpected"] {
            let mut header = tar::Header::new_gnu();
            header.set_size(5);
            header.set_mode(0o755);
            header.set_cksum();
            archive.append_data(
                &mut header,
                format!("release/bin/{}", executable(name)),
                &b"media"[..],
            )?;
        }
        let mut xz = lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(1))?;
        xz.write_all(&archive.into_inner()?)?;
        fs::write(&file, xz.finish()?)?;
        extract(&file, &dir, false)?;
        assert!(!dir.join(executable("unexpected")).exists());
        for name in ["ffmpeg", "ffprobe"] {
            let program = dir.join(executable(name));
            assert_eq!(fs::read(&program)?, b"media");
            fs::remove_file(program)?;
        }
        fs::remove_file(file)?;
        fs::remove_dir(dir)?;
        Ok(())
    }

    #[test]
    fn unpacked_ytdlp_stays_inside_its_folder() -> Result<()> {
        use std::io::Write;
        let root = std::env::temp_dir().join(format!("fdownly-zip-{}", uuid::Uuid::new_v4()));
        let dir = root.join("tool");
        fs::create_dir_all(&dir)?;
        let file = root.join("archive");
        let mut zip = zip::ZipWriter::new(fs::File::create_new(&file)?);
        let program = executable("yt-dlp");
        for name in [
            program.as_str(),
            "_internal/base/python.dll",
            "readme.txt",
            "../escaped",
            "_internal/../../escaped",
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())?;
            zip.write_all(b"data")?;
        }
        zip.finish()?;
        extract_ytdlp(&file, &dir)?;
        assert_eq!(fs::read(dir.join(&program))?, b"data");
        assert_eq!(fs::read(dir.join("_internal/base/python.dll"))?, b"data");
        assert!(!dir.join("readme.txt").exists());
        assert!(!root.join("escaped").exists());
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn targets_are_explicit() {
        assert_eq!(
            source(Tool::YtDlp, "windows", "aarch64").unwrap().1,
            "yt-dlp_win_arm64.zip"
        );
        assert_eq!(
            source(Tool::YtDlp, "macos", "aarch64").unwrap().1,
            "yt-dlp_macos"
        );
        assert_eq!(
            source(Tool::Ffmpeg, "linux", "x86_64").unwrap().1,
            "ffmpeg-master-latest-linux64-lgpl.tar.xz"
        );
        assert!(source(Tool::YtDlp, "windows", "x86").is_err());
    }

    #[test]
    fn rejects_missing_hash_and_untrusted_location() {
        let release = |url: &str, digest: Option<String>| GithubRelease {
            tag_name: "v1".into(),
            assets: vec![Asset {
                name: "tool".into(),
                browser_download_url: url.into(),
                size: 12,
                digest,
                updated_at: "today".into(),
            }],
        };
        let good = "https://github.com/owner/repo/releases/download/v1/tool";
        let hash = Some(format!("sha256:{}", "a".repeat(64)));
        assert!(select(release(good, None), "owner/repo", "tool").is_err());
        assert!(select(
            release("https://example.com/tool", hash.clone()),
            "owner/repo",
            "tool"
        )
        .is_err());
        let mut item = select(release(good, hash), "owner/repo", "tool").unwrap();
        let data = Sha256::new().chain_update(b"hello world!");
        assert!(verify(&item, 12, data.clone()).is_err());
        item.digest = format!("{:x}", data.clone().finalize());
        assert!(verify(&item, 11, data.clone()).is_err());
        verify(&item, 12, data).unwrap();
    }
}
