//! Runs the real `fdownly` program against a local HTTP server.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Serves `/…` with ranges; a path containing `missing` gets 404. `chunk_ms`
/// is the pause after every 16 KiB, to keep a transfer running.
struct Server {
    url: String,
    ranges: Arc<Mutex<Vec<String>>>,
}

fn body() -> Vec<u8> {
    (0..2 * 1024 * 1024 + 321u32).map(|i| (i * 7 % 251) as u8).collect()
}

impl Server {
    fn start(chunk_ms: u64) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let log = ranges.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let log = log.clone();
                std::thread::spawn(move || serve(stream, chunk_ms, log));
            }
        });
        Self { url, ranges }
    }
}

fn serve(mut stream: TcpStream, chunk_ms: u64, log: Arc<Mutex<Vec<String>>>) {
    let mut head = Vec::new();
    let mut byte = [0u8];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).unwrap_or(0) == 0 {
            return;
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head).to_lowercase();
    if head.contains("missing") {
        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    }
    let body = body();
    let range = head.lines().find_map(|l| l.strip_prefix("range: bytes="));
    let (start, end) = match range.and_then(|r| r.trim().split_once('-')) {
        Some((a, b)) => (a.parse().unwrap(), b.parse().unwrap_or(body.len() - 1)),
        None => (0, body.len() - 1),
    };
    let mut reply = if range.is_some() {
        format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\n", body.len())
    } else {
        "HTTP/1.1 200 OK\r\n".to_string()
    };
    reply += &format!("Accept-Ranges: bytes\r\nETag: \"1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", end + 1 - start);
    if stream.write_all(reply.as_bytes()).is_err() || head.starts_with("head") {
        return;
    }
    log.lock().unwrap().push(format!("{start}-{end}"));
    for chunk in body[start..=end].chunks(16 * 1024) {
        if stream.write_all(chunk).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_millis(chunk_ms));
    }
}

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("fdownly-cli-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn out(&self) -> PathBuf {
        self.0.join("out")
    }
    fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_fdownly"));
        c.current_dir(&self.0).env("FDOWNLY_DATA_DIR", self.0.join("data")).arg("--output").arg("json").args(args);
        c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        c
    }
    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }
    fn downloads(&self) -> Vec<serde_json::Value> {
        json(&self.run(&["list"])).as_array().unwrap().clone()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn json(out: &Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}\nstdout: {}\nstderr: {}", text(&out.stdout), text(&out.stderr)))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn assert_file(path: &Path) {
    assert!(std::fs::read(path).unwrap() == body(), "{} differs", path.display());
}

/// Wait until the running program has saved some progress.
fn wait_for_progress(dir: &Dir) -> serde_json::Value {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(d) = dir.downloads().into_iter().find(|d| {
            d["segments"].as_array().unwrap().iter().any(|s| s["downloaded"].as_u64().unwrap() > 0)
        }) {
            return d;
        }
        assert!(Instant::now() < end, "no progress");
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn add_only_records_and_resume_downloads() {
    let (dir, server) = (Dir::new(), Server::start(0));
    // A relative folder has to mean the same folder later.
    let added = dir.run(&["add", &format!("{}/a.bin", server.url), "-o", "out"]);
    assert!(added.status.success());
    let id = json(&added)["id"].as_str().unwrap().to_string();
    assert_eq!(json(&added)["status"], "queued");
    assert!(server.ranges.lock().unwrap().is_empty(), "nothing was downloaded");

    let resumed = dir.command(&["resume", &id]).current_dir(std::env::temp_dir()).output().unwrap();
    assert_eq!(resumed.status.code(), Some(0), "{}", text(&resumed.stderr));
    assert_eq!(json(&resumed)["status"], "completed");
    assert_file(&dir.out().join("a.bin"));

    let again = dir.run(&["resume", &id]);
    assert_eq!(again.status.code(), Some(0));
    assert!(!dir.out().join("a (1).bin").exists());
}

#[test]
fn add_now_downloads_with_the_given_connections() {
    for (segments, expected) in [("1", 1), ("3", 3)] {
        let (dir, server) = (Dir::new(), Server::start(0));
        let out = dir.run(&["add", &format!("{}/a.bin", server.url), "-o", "out", "--now", "-s", segments]);
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
        assert_eq!(json(&out)["segments"].as_array().unwrap().len(), expected);
        assert_eq!(server.ranges.lock().unwrap().len(), expected);
        assert_file(&dir.out().join("a.bin"));
        assert!(text(&out.stderr).contains("Downloading a.bin"));
    }
    let out = Dir::new().run(&["add", "http://127.0.0.1:9/a.bin", "-s", "3"]);
    assert_eq!(out.status.code(), Some(2), "--segments needs --now");
}

#[test]
fn failures_exit_with_1_and_are_recorded() {
    let dir = Dir::new();
    let server = Server::start(0);
    let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    for url in [format!("{}/missing.bin", server.url), format!("http://{closed}/a.bin")] {
        let out = dir.run(&["add", &url, "-o", "out", "--now"]);
        assert_eq!(out.status.code(), Some(1), "{url}");
        assert_eq!(json(&out)["status"], "failed", "{url}");
        assert!(json(&out)["error"].is_string());
    }
    assert!(dir.downloads().iter().all(|d| d["status"] == "failed"));
}

#[test]
fn a_queue_downloads_everything_in_it() {
    let (dir, server) = (Dir::new(), Server::start(0));
    let nil = "00000000-0000-0000-0000-000000000000";
    let empty = dir.run(&["queue", "start", nil]);
    assert_eq!((empty.status.code(), json(&empty)), (Some(0), serde_json::json!([])));
    // More than run at once, and one that was paused.
    for name in ["a", "b", "c", "d", "e"] {
        assert!(dir.run(&["add", &format!("{}/{name}.bin", server.url), "-o", "out"]).status.success());
    }
    let paused = dir.downloads()[0]["id"].as_str().unwrap().to_string();
    assert!(dir.run(&["pause", &paused]).status.success());

    let out = dir.run(&["queue", "start", nil]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_eq!(json(&out).as_array().unwrap().len(), 5);
    for name in ["a", "b", "c", "d", "e"] {
        assert_file(&dir.out().join(format!("{name}.bin")));
    }

    dir.run(&["add", &format!("{}/missing.bin", server.url), "-o", "out"]);
    dir.run(&["add", &format!("{}/f.bin", server.url), "-o", "out"]);
    let out = dir.run(&["queue", "start", nil]);
    assert_eq!(out.status.code(), Some(1), "one failed");
    assert_file(&dir.out().join("f.bin"));
}

#[test]
fn a_killed_download_continues() {
    let (dir, server) = (Dir::new(), Server::start(100));
    let mut child = dir.command(&["add", &format!("{}/a.bin", server.url), "-o", "out", "--now", "-s", "2"]).spawn().unwrap();
    let download = wait_for_progress(&dir);
    let id = download["id"].as_str().unwrap();
    assert_eq!(download["status"], "downloading", "other commands see it running");

    // While it runs, a second process must not touch the same parts.
    let second = dir.run(&["resume", id]);
    assert_eq!(second.status.code(), Some(1));
    assert!(text(&second.stderr).contains("Another fdownly"), "{}", text(&second.stderr));

    child.kill().unwrap();
    child.wait().unwrap();
    resume_the_rest(&dir, &server, id);
}

fn resume_the_rest(dir: &Dir, server: &Server, id: &str) {
    assert_eq!(dir.downloads()[0]["status"], "paused");
    let before = server.ranges.lock().unwrap().len();
    let out = dir.run(&["resume", id]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert_file(&dir.out().join("a.bin"));
    let ranges = server.ranges.lock().unwrap()[before..].to_vec();
    assert!(ranges.iter().all(|r| !r.starts_with("0-")), "continued, not restarted: {ranges:?}");
}

/// Ctrl+C on Unix; on Windows Ctrl+Break, the one a program can send to
/// another process group.
fn interrupt(child: &Child) {
    #[cfg(unix)]
    let status = Command::new("kill").args(["-INT", &child.id().to_string()]).status();
    #[cfg(windows)]
    let status = {
        #[link(name = "kernel32")]
        extern "system" {
            fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
        }
        // SAFETY: plain values; the group is the child's own.
        assert_ne!(unsafe { GenerateConsoleCtrlEvent(1, child.id()) }, 0, "no console");
        std::io::Result::Ok(())
    };
    status.unwrap();
}

#[test]
fn ctrl_c_pauses_and_keeps_the_progress() {
    let (dir, server) = (Dir::new(), Server::start(100));
    let mut command = dir.command(&["add", &format!("{}/a.bin", server.url), "-o", "out", "--now", "-s", "2"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x200); // CREATE_NEW_PROCESS_GROUP
    }
    let child = command.spawn().unwrap();
    let id = wait_for_progress(&dir)["id"].as_str().unwrap().to_string();
    interrupt(&child);
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(130), "{}", text(&out.stderr));
    assert_eq!(json(&out)["status"], "paused");
    resume_the_rest(&dir, &server, &id);
}
