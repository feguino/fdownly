//! Optional media tools. Local lookup and recovery never contact a release server.
mod package;
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    YtDlp,
    Ffmpeg,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::Ffmpeg => "ffmpeg",
        }
    }
    fn programs(self) -> &'static [&'static str] {
        match self {
            Self::YtDlp => &["yt-dlp"],
            Self::Ffmpeg => &["ffmpeg", "ffprobe"],
        }
    }
}

/// A tool to run in the background. Every external program starts here: without
/// the flag, Windows flashes a console window over whatever the user is doing.
pub(crate) fn command(program: impl AsRef<std::ffi::OsStr>) -> tokio::process::Command {
    let mut command = tokio::process::Command::new(program);
    command.kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    command
}

/// yt-dlp's unpacked build keeps its libraries here, next to the program.
const SUPPORT_DIR: &str = "_internal";

/// Total size of the files under `dir`. Links are not followed.
fn tree_size(dir: &Path) -> io::Result<u64> {
    let mut total = 0;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            total += tree_size(&entry.path())?;
        } else if kind.is_file() {
            total += entry.metadata()?.len();
        }
    }
    Ok(total)
}

fn executable(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

pub fn tools_dir() -> Result<PathBuf> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe()?;
        let parent = exe.parent().context("Missing executable directory")?;
        let marker = parent.join("portable.flag");
        if marker.try_exists()? {
            ensure!(marker.is_file(), "Invalid portable.flag");
            return Ok(parent.join("tools"));
        }
    }
    Ok(directories::BaseDirs::new()
        .context("No local data directory")?
        .data_local_dir()
        .join("com.feguens.fdownly")
        .join("tools"))
}

fn usable(path: &Path) -> bool {
    let Ok(meta) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return false;
        }
    }
    meta.is_file() && meta.len() > 0
}

fn system(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from))
        .filter(|p| p.is_absolute())
        .map(|p| p.join(executable(name)))
        .find(|p| usable(p))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Release {
    id: Uuid,
    version: String,
    digest: String,
    // Older installations predate the per-program truncation check.
    #[serde(default)]
    sizes: Option<Vec<u64>>,
    // Size of SUPPORT_DIR, when the package has one.
    #[serde(default)]
    support: Option<u64>,
}
#[derive(Debug, Serialize, Deserialize)]
struct State {
    active: Release,
    previous: Option<Release>,
}

#[derive(Serialize, Debug)]
pub struct Status {
    pub tool: &'static str,
    pub source: &'static str,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
}

pub struct Manager {
    root: PathBuf,
}

impl Manager {
    pub fn new() -> Result<Self> {
        Ok(Self { root: tools_dir()? })
    }
    fn dir(&self, t: Tool) -> PathBuf {
        self.root.join(t.name())
    }
    fn state(&self, t: Tool) -> Result<Option<State>> {
        match fs::read(self.dir(t).join("active.json")) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn valid(&self, t: Tool, r: &Release) -> bool {
        let dir = self.dir(t).join(r.id.to_string());
        if let Some(size) = r.support {
            if tree_size(&dir.join(SUPPORT_DIR)).ok() != Some(size) {
                return false;
            }
        }
        t.programs().iter().enumerate().all(|(i, name)| {
            let path = dir.join(executable(name));
            usable(&path)
                && r.sizes.as_ref().is_none_or(|sizes| {
                    sizes
                        .get(i)
                        .is_some_and(|size| path.metadata().is_ok_and(|m| m.len() == *size))
                })
        })
    }
    // Update checks must compare against the same copy that downloads run.
    fn usable_release(&self, t: Tool) -> Result<Option<Release>> {
        Ok(self.state(t)?.and_then(|state| {
            std::iter::once(state.active)
                .chain(state.previous)
                .find(|r| self.valid(t, r))
        }))
    }
    pub fn status(&self, t: Tool) -> Result<Status> {
        if let Some(r) = self.usable_release(t)? {
            return Ok(Status {
                tool: t.name(),
                source: "managed",
                path: Some(
                    self.dir(t)
                        .join(r.id.to_string())
                        .join(executable(t.name())),
                ),
                version: Some(r.version),
            });
        }
        let path = system(t.name());
        Ok(Status {
            tool: t.name(),
            source: if path.is_some() { "system" } else { "missing" },
            path,
            version: None,
        })
    }
    fn lock(&self, t: Tool) -> Result<fs::File> {
        let dir = self.dir(t);
        fs::create_dir_all(&dir)?;
        let f = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("install.lock"))?;
        f.try_lock()
            .context("Another tool operation is in progress")?;
        self.recover_pending(t)?;
        Ok(f)
    }

    // A process can exit on either side of the atomic active.json rename.
    // Only prune marked candidates, and never follow directory links.
    fn recover_pending(&self, t: Tool) -> Result<()> {
        let state = self.state(t)?;
        for entry in fs::read_dir(self.dir(t))? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if entry.metadata()?.file_attributes() & 0x400 != 0 {
                    continue; // FILE_ATTRIBUTE_REPARSE_POINT includes junctions.
                }
            }
            let Ok(id) = Uuid::parse_str(&entry.file_name().to_string_lossy()) else {
                continue;
            };
            let dir = entry.path();
            let marker = dir.join(".pending");
            if !marker.is_file() {
                continue;
            }
            if state.as_ref().is_some_and(|s| {
                s.active.id == id || s.previous.as_ref().is_some_and(|prev| prev.id == id)
            }) {
                let _ = fs::remove_file(marker);
            } else {
                Self::clean_candidate(t, &dir);
            }
        }
        Ok(())
    }

    fn clean_candidate(t: Tool, dir: &Path) {
        if let Err(e) = fs::remove_dir_all(dir.join(SUPPORT_DIR)) {
            if e.kind() != io::ErrorKind::NotFound {
                return; // As below: keep the marker and try again later.
            }
        }
        for name in t
            .programs()
            .iter()
            .map(|n| executable(n))
            .chain(["package".into()])
        {
            if let Err(e) = fs::remove_file(dir.join(name)) {
                if e.kind() != io::ErrorKind::NotFound {
                    return; // Keep the marker for another attempt when the file is unlocked.
                }
            }
        }
        let _ = fs::remove_file(dir.join(".pending"));
        let _ = fs::remove_dir(dir);
    }
    fn activate(&self, t: Tool, state: &State) -> Result<()> {
        ensure!(self.valid(t, &state.active), "Incomplete tool package");
        let dir = self.dir(t);
        let tmp = dir.join(format!("{}.tmp", Uuid::new_v4()));
        let mut file = fs::File::create_new(&tmp)?;
        let result = (|| -> Result<()> {
            serde_json::to_writer(&mut file, state)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, dir.join("active.json"))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result?;
        Ok(())
    }
    pub fn rollback(&self, t: Tool) -> Result<Status> {
        let _guard = self.lock(t)?;
        let s = self.state(t)?.context("No managed installation")?;
        ensure!(
            self.valid(t, &s.active),
            "Already using the fallback version or no usable copy remains"
        );
        self.activate(
            t,
            &State {
                active: s.previous.context("No previous version")?,
                previous: Some(s.active),
            },
        )?;
        self.status(t)
    }
    pub fn remove(&self, t: Tool) -> Result<Status> {
        let _guard = self.lock(t)?;
        if let Some(s) = self.state(t)? {
            fs::remove_file(self.dir(t).join("active.json"))?;
            for r in std::iter::once(s.active).chain(s.previous) {
                self.discard(t, &r);
            }
        }
        self.status(t)
    }
    fn discard(&self, t: Tool, r: &Release) {
        let dir = self.dir(t).join(r.id.to_string());
        for name in t.programs() {
            let _ = fs::remove_file(dir.join(executable(name)));
        }
        let _ = fs::remove_dir_all(dir.join(SUPPORT_DIR));
        let _ = fs::remove_dir(dir);
    }
    pub fn can_rollback(&self, t: Tool) -> Result<bool> {
        Ok(self
            .state(t)?
            .filter(|s| self.valid(t, &s.active))
            .and_then(|s| s.previous)
            .is_some_and(|r| self.valid(t, &r)))
    }

    /// Metadata only. Checking never downloads an executable or changes the active copy.
    pub async fn available_update(&self, t: Tool) -> Result<Option<String>> {
        let Some(installed) = self.usable_release(t)? else {
            return Ok(None);
        };
        let (_, candidate) = package::latest(t).await?;
        Ok((candidate.digest != installed.digest).then_some(candidate.version))
    }

    /// An update skips tools that have no managed copy. Reports received and total bytes.
    pub async fn install(
        &self,
        t: Tool,
        update_only: bool,
        progress: impl Fn(u64, u64) + Send,
    ) -> Result<Status> {
        let _guard = self.lock(t)?;
        let old = self.state(t)?;
        if update_only && old.is_none() {
            return self.status(t);
        }
        let (client, asset) = package::latest(t).await?;
        if let Some(s) = &old {
            if s.active.digest == asset.digest && self.valid(t, &s.active) {
                return self.status(t);
            }
        }
        let mut r = Release {
            id: Uuid::new_v4(),
            version: asset.version.clone(),
            digest: asset.digest.clone(),
            sizes: None,
            support: None,
        };
        let dir = self.dir(t).join(r.id.to_string());
        fs::create_dir(&dir)?;
        let result = async {
            fs::File::create_new(dir.join(".pending"))?;
            package::install(client, asset, t, dir.clone(), progress).await?;
            r.sizes = Some(
                t.programs()
                    .iter()
                    .map(|name| fs::metadata(dir.join(executable(name))).map(|m| m.len()))
                    .collect::<io::Result<_>>()?,
            );
            let support = dir.join(SUPPORT_DIR);
            if support.is_dir() {
                r.support = Some(tree_size(&support)?);
            }
            for name in t.programs() {
                let mut cmd = command(dir.join(executable(name)));
                cmd.arg(if t == Tool::YtDlp {
                    "--version"
                } else {
                    "-version"
                });
                let output = tokio::time::timeout(Duration::from_secs(20), cmd.output()).await??;
                if !output.status.success() || output.stdout.is_empty() {
                    bail!("{name} version check failed")
                }
            }
            let previous = old
                .as_ref()
                .and_then(|s| {
                    std::iter::once(&s.active)
                        .chain(s.previous.iter())
                        .find(|v| self.valid(t, v))
                })
                .cloned();
            self.activate(
                t,
                &State {
                    active: r.clone(),
                    previous: previous.clone(),
                },
            )?;
            let _ = fs::remove_file(dir.join(".pending"));
            if let Some(s) = old {
                for v in std::iter::once(s.active).chain(s.previous) {
                    if previous.as_ref().map(|p| p.id) != Some(v.id) {
                        self.discard(t, &v)
                    }
                }
            }
            Ok::<_, anyhow::Error>(())
        }
        .await;
        if let Err(e) = result {
            Self::clean_candidate(t, &dir);
            return Err(e);
        }
        self.status(t)
    }
}

pub fn find_tool(name: &str) -> Option<PathBuf> {
    let t = match name {
        "yt-dlp" => Tool::YtDlp,
        "ffmpeg" | "ffprobe" => Tool::Ffmpeg,
        _ => return None,
    };
    if let Some(s) = Manager::new().ok().and_then(|m| m.status(t).ok()) {
        if s.source == "managed" {
            return Some(s.path?.with_file_name(executable(name)));
        }
    }
    system(name)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_install_preserves_committed_and_unrelated_files() -> Result<()> {
        let manager = Manager {
            root: std::env::temp_dir().join(format!("fdownly-test-{}", Uuid::new_v4())),
        };
        let t = Tool::Ffmpeg;
        let root = manager.dir(t);
        let guard = manager.lock(t)?;
        let make = || -> Result<Release> {
            let id = Uuid::new_v4();
            let dir = root.join(id.to_string());
            fs::create_dir(&dir)?;
            fs::write(dir.join(".pending"), b"")?;
            for name in t.programs() {
                let path = dir.join(executable(name));
                fs::write(&path, b"fixture")?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
                }
            }
            Ok(Release {
                id,
                version: id.to_string(),
                digest: id.to_string(),
                sizes: Some(vec![7, 7]),
                support: None,
            })
        };
        let active = make()?;
        let previous = make()?;
        manager.activate(
            t,
            &State {
                active: active.clone(),
                previous: Some(previous.clone()),
            },
        )?;
        let abandoned = root.join(make()?.id.to_string());
        fs::write(abandoned.join("package"), b"partial")?;
        let unrelated = root.join(make()?.id.to_string());
        fs::write(unrelated.join("notes"), b"keep")?;
        drop(guard);
        drop(manager.lock(t)?);
        assert!(!abandoned.exists());
        assert_eq!(fs::read(unrelated.join("notes"))?, b"keep");
        for r in [&active, &previous] {
            assert!(manager.valid(t, r));
            assert!(!root.join(r.id.to_string()).join(".pending").exists());
        }
        // A partial ffprobe invalidates the pair, even when ffmpeg is intact.
        fs::write(
            root.join(active.id.to_string()).join(executable("ffprobe")),
            b"x",
        )?;
        assert_eq!(manager.usable_release(t)?.unwrap().id, previous.id);
        assert!(manager.rollback(t).is_err());
        assert!(manager
            .activate(
                t,
                &State {
                    active,
                    previous: None
                }
            )
            .is_err());
        assert_eq!(manager.usable_release(t)?.unwrap().id, previous.id);
        manager.remove(t)?;
        fs::remove_file(unrelated.join("notes"))?;
        fs::remove_dir(unrelated)?;
        fs::remove_file(root.join("install.lock"))?;
        fs::remove_dir(root)?;
        fs::remove_dir(manager.root)?;
        Ok(())
    }

    #[test]
    fn activation_is_atomic_and_reversible() -> Result<()> {
        let manager = Manager {
            root: std::env::temp_dir().join(format!("fdownly-test-{}", Uuid::new_v4())),
        };
        let t = Tool::YtDlp;
        let lock = manager.lock(t)?;
        assert!(manager.lock(t).is_err());
        drop(lock);
        let create = |version: &str| -> Result<Release> {
            let r = Release {
                id: Uuid::new_v4(),
                version: version.into(),
                digest: version.into(),
                sizes: Some(vec![7]),
                support: Some(3),
            };
            let dir = manager.dir(t).join(r.id.to_string());
            fs::create_dir_all(dir.join(SUPPORT_DIR).join("lib"))?;
            fs::write(dir.join(SUPPORT_DIR).join("lib/a.dll"), b"lib")?;
            let path = dir.join(executable(t.name()));
            fs::write(&path, b"fixture")?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
            }
            Ok(r)
        };
        let a = create("1")?;
        let b = create("2")?;
        manager.activate(
            t,
            &State {
                active: a.clone(),
                previous: None,
            },
        )?;
        manager.activate(
            t,
            &State {
                active: b.clone(),
                previous: Some(a.clone()),
            },
        )?;
        assert_eq!(manager.status(t)?.version.as_deref(), Some("2"));
        assert!(manager.can_rollback(t)?);
        // A library removed by an antivirus makes the copy unusable.
        let library = manager
            .dir(t)
            .join(b.id.to_string())
            .join(SUPPORT_DIR)
            .join("lib/a.dll");
        fs::remove_file(&library)?;
        assert_eq!(manager.status(t)?.version.as_deref(), Some("1"));
        fs::write(&library, b"lib")?;
        let binary = manager
            .dir(t)
            .join(b.id.to_string())
            .join(executable(t.name()));
        let missing = binary.with_extension("missing");
        fs::rename(&binary, &missing)?;
        assert_eq!(manager.status(t)?.version.as_deref(), Some("1"));
        assert_eq!(manager.usable_release(t)?.unwrap().digest, a.digest);
        assert!(!manager.can_rollback(t)?);
        fs::rename(missing, binary)?;
        assert_eq!(manager.rollback(t)?.version.as_deref(), Some("1"));
        manager.discard(t, &b);
        assert!(manager.rollback(t).is_err());
        assert_eq!(manager.status(t)?.version.as_deref(), Some("1"));
        manager.remove(t)?;
        assert!(manager.state(t)?.is_none());
        fs::remove_file(manager.dir(t).join("install.lock"))?;
        fs::remove_dir(manager.dir(t))?;
        fs::remove_dir(manager.root)?;
        Ok(())
    }
}
