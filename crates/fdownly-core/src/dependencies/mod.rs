//! Optional media tools. Only an explicit install/update contacts a release server.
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
        t.programs()
            .iter()
            .all(|name| usable(&dir.join(executable(name))))
    }
    pub fn status(&self, t: Tool) -> Result<Status> {
        if let Some(state) = self.state(t)? {
            for r in std::iter::once(state.active).chain(state.previous) {
                if self.valid(t, &r) {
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
            }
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
        Ok(f)
    }
    fn activate(&self, t: Tool, state: &State) -> Result<()> {
        ensure!(self.valid(t, &state.active), "Incomplete tool package");
        let dir = self.dir(t);
        let tmp = dir.join(format!("{}.tmp", Uuid::new_v4()));
        fs::write(&tmp, serde_json::to_vec(state)?)?;
        fs::rename(tmp, dir.join("active.json"))?;
        Ok(())
    }
    pub fn rollback(&self, t: Tool) -> Result<Status> {
        let _guard = self.lock(t)?;
        let s = self.state(t)?.context("No managed installation")?;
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
        let _ = fs::remove_dir(dir);
    }
    pub fn can_rollback(&self, t: Tool) -> Result<bool> {
        Ok(self
            .state(t)?
            .and_then(|s| s.previous)
            .is_some_and(|r| self.valid(t, &r)))
    }

    /// Metadata only. Checking never downloads an executable or changes the active copy.
    pub async fn available_update(&self, t: Tool) -> Result<Option<String>> {
        let Some(state) = self.state(t)? else {
            return Ok(None);
        };
        let (_, candidate) = package::latest(t).await?;
        Ok((candidate.digest != state.active.digest).then_some(candidate.version))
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
        let r = Release {
            id: Uuid::new_v4(),
            version: asset.version.clone(),
            digest: asset.digest.clone(),
        };
        let dir = self.dir(t).join(r.id.to_string());
        fs::create_dir(&dir)?;
        let result = async {
            package::install(client, asset, t, dir.clone(), progress).await?;
            for name in t.programs() {
                let mut cmd = tokio::process::Command::new(dir.join(executable(name)));
                cmd.arg(if t == Tool::YtDlp {
                    "--version"
                } else {
                    "-version"
                })
                .kill_on_drop(true);
                #[cfg(windows)]
                cmd.creation_flags(0x08000000);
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
            let _ = fs::remove_file(dir.join("package"));
            self.discard(t, &r);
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
            };
            let dir = manager.dir(t).join(r.id.to_string());
            fs::create_dir(&dir)?;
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
