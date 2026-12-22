//! Archive extraction (design.md §11): detection, tasks, worker and policy.
//!
//! Extraction runs on its own single worker, independent of network transfer
//! concurrency. Passwords are held in session memory, or in the OS credential
//! store when the user saves them; never in the database, logs, events or
//! exports.

pub mod detect;
pub mod extract;

use crate::error::FDownlyError;
use crate::packages::sanitize_folder_name;
use crate::FDownlyCore;
use chrono::Utc;
use fdownly_types::{
    ArchiveSet, ArchiveSetState, ConflictPolicy, CoreEvent, DownloadStatus, ExtractDestinationMode,
    ExtractionConflict, ExtractionPolicy, ExtractionStatus, ExtractionTask,
};
use parking_lot::{Mutex, RwLock};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{info, warn};
use uuid::Uuid;

/// In-memory extraction state shared by the core.
pub struct ExtractionManager {
    tasks: Mutex<HashMap<Uuid, ExtractionTask>>,
    /// Session-only passwords keyed by archive-set key.
    pub(crate) passwords: Mutex<HashMap<String, String>>,
    cancels: Mutex<HashMap<Uuid, Arc<AtomicBool>>>,
    /// Tasks paused on file conflicts (`NeedsDecision`), with the reply channel.
    decisions: Mutex<HashMap<Uuid, PendingDecision>>,
    policy: RwLock<ExtractionPolicy>,
    /// One extraction at a time; separate from download concurrency.
    worker: Arc<Semaphore>,
}

impl ExtractionManager {
    /// Load persisted tasks and recover from an unclean shutdown. Returns the
    /// manager and the ids of tasks that should be re-queued.
    pub(crate) async fn load(db: &crate::engine::DownloadDatabase) -> Result<(Self, Vec<Uuid>), FDownlyError> {
        let policy = db.load_extraction_policy().await?;
        let mut tasks = HashMap::new();
        let mut requeue = Vec::new();
        for mut task in db.load_extraction_tasks().await? {
            match task.status {
                ExtractionStatus::Extracting | ExtractionStatus::NeedsDecision => {
                    // Nothing was committed (output is staged), so only the staging folder remains.
                    let _ = std::fs::remove_dir_all(staging_dir(&task));
                    task.status = ExtractionStatus::Failed;
                    task.error = Some("Interrupted when FDownly closed. Retry to extract again.".into());
                    task.finished_at = Some(Utc::now());
                    db.upsert_extraction_task(&task).await?;
                }
                ExtractionStatus::Queued => requeue.push(task.id),
                _ => {}
            }
            tasks.insert(task.id, task);
        }
        let manager = Self {
            tasks: Mutex::new(tasks),
            passwords: Mutex::new(HashMap::new()),
            cancels: Mutex::new(HashMap::new()),
            decisions: Mutex::new(HashMap::new()),
            policy: RwLock::new(policy),
            worker: Arc::new(Semaphore::new(1)),
        };
        Ok((manager, requeue))
    }
}

struct PendingDecision {
    conflicts: Vec<ExtractionConflict>,
    reply: std::sync::mpsc::SyncSender<Vec<ConflictPolicy>>,
}

fn to_utc(t: Option<std::time::SystemTime>) -> Option<chrono::DateTime<Utc>> {
    t.map(chrono::DateTime::<Utc>::from)
}

/// A password to try on an archive.
#[derive(Clone)]
pub(crate) struct Candidate {
    pub(crate) value: String,
    /// The saved entry it came from, if any.
    entry: Option<String>,
    /// Typed or saved for this very archive.
    own: bool,
}

/// Extract with each candidate until one works. Returns which one did.
/// Without a password of its own the archive is first opened without any, so
/// saved passwords are only tried on archives that are really encrypted.
fn try_passwords(
    candidates: &[Candidate],
    mut attempt: impl FnMut(Option<&str>) -> Result<extract::Progress, extract::ExtractError>,
) -> Result<Option<usize>, extract::ExtractError> {
    use extract::ExtractError as E;
    let mut denied = None;
    if !candidates.first().is_some_and(|c| c.own) {
        match attempt(None) {
            Ok(_) => return Ok(None),
            Err(E::PasswordRequired) => denied = Some(E::PasswordRequired),
            Err(e) => return Err(e),
        }
    }
    for (i, c) in candidates.iter().enumerate() {
        match attempt(Some(&c.value)) {
            Ok(_) => return Ok(Some(i)),
            Err(e @ (E::WrongPassword | E::PasswordRequired)) => denied = Some(e),
            // Some formats report a wrong password as damaged data.
            Err(E::Corrupt(_)) if denied.is_some() => {}
            Err(e) => return Err(e),
        }
    }
    Err(denied.unwrap_or(E::PasswordRequired))
}

fn staging_dir(task: &ExtractionTask) -> PathBuf {
    task.destination.join(format!(".dlman-extract-{}", task.id.simple()))
}

fn is_active(status: ExtractionStatus) -> bool {
    matches!(
        status,
        ExtractionStatus::Queued | ExtractionStatus::Extracting | ExtractionStatus::NeedsDecision
    )
}

impl FDownlyCore {
    // ------------------------------------------------------------------
    // Detection
    // ------------------------------------------------------------------

    /// Detect archive sets among tracked downloads and sibling files on disk.
    pub async fn get_archive_sets(&self) -> Result<Vec<ArchiveSet>, FDownlyError> {
        let downloads = self.download_manager.db().load_all_downloads().await?;
        let mut candidates = Vec::new();
        let mut dirs: HashSet<PathBuf> = HashSet::new();
        for d in downloads {
            if d.status == DownloadStatus::Deleted || !detect::is_archive_name(&d.filename) {
                continue;
            }
            dirs.insert(d.destination.clone());
            candidates.push(detect::Candidate {
                on_disk: d.destination.join(&d.filename).is_file(),
                directory: d.destination,
                filename: d.filename,
                download_id: Some(d.id),
                download_status: Some(d.status),
            });
        }
        // Volumes downloaded elsewhere or added by hand still complete a set.
        let disk = tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            for dir in dirs {
                let Ok(entries) = std::fs::read_dir(&dir) else { continue };
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if entry.file_type().map(|t| t.is_file()).unwrap_or(false) && detect::is_archive_name(&name) {
                        found.push(detect::Candidate {
                            directory: dir.clone(),
                            filename: name,
                            download_id: None,
                            download_status: None,
                            on_disk: true,
                        });
                    }
                }
            }
            found
        })
        .await
        .unwrap_or_default();
        candidates.extend(disk);

        let mut sets = detect::group_sets(candidates);
        // Only sets that include at least one tracked download are FDownly's business.
        sets.retain(|s| s.parts.iter().any(|p| p.download_id.is_some()));
        let remembered: std::collections::HashSet<String> = self
            .download_manager
            .db()
            .remembered_archive_passwords()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        let passwords = self.extraction.passwords.lock();
        for s in &mut sets {
            s.has_password = passwords.contains_key(&s.key) || remembered.contains(&s.key);
        }
        Ok(sets)
    }

    async fn find_set(&self, key: &str) -> Result<ArchiveSet, FDownlyError> {
        self.get_archive_sets()
            .await?
            .into_iter()
            .find(|s| s.key == key)
            .ok_or_else(|| FDownlyError::InvalidOperation("Archive not found. Rescan and try again.".into()))
    }

    // ------------------------------------------------------------------
    // Policy
    // ------------------------------------------------------------------

    pub fn get_extraction_policy(&self) -> ExtractionPolicy {
        self.extraction.policy.read().clone()
    }

    pub async fn set_extraction_policy(&self, policy: ExtractionPolicy) -> Result<ExtractionPolicy, FDownlyError> {
        if policy.destination_mode == ExtractDestinationMode::Custom {
            match &policy.custom_destination {
                Some(p) if p.is_absolute() => {}
                _ => {
                    return Err(FDownlyError::InvalidOperation(
                        "Choose an absolute folder for the custom extraction destination.".into(),
                    ))
                }
            }
        }
        self.download_manager.db().save_extraction_policy(&policy).await?;
        *self.extraction.policy.write() = policy.clone();
        Ok(policy)
    }

    // ------------------------------------------------------------------
    // Tasks
    // ------------------------------------------------------------------

    pub fn get_extraction_tasks(&self) -> Vec<ExtractionTask> {
        let mut tasks: Vec<_> = self.extraction.tasks.lock().values().cloned().collect();
        tasks.sort_by_key(|t| t.created_at);
        tasks
    }

    async fn package_of(&self, set: &ArchiveSet) -> Option<Uuid> {
        let ids: HashSet<Uuid> = set.parts.iter().filter_map(|p| p.download_id).collect();
        let packages = self.download_manager.db().load_packages().await.ok()?;
        packages
            .into_iter()
            .find(|p| p.member_ids.iter().any(|m| ids.contains(m)))
            .map(|p| p.id)
    }

    async fn resolve_destination(&self, set: &ArchiveSet, package_id: Option<Uuid>) -> PathBuf {
        let policy = self.get_extraction_policy();
        let subfolder = || {
            let folder = sanitize_folder_name(detect::archive_stem(&set.name)).unwrap_or_else(|| "Extracted".into());
            set.directory.join(folder)
        };
        match policy.destination_mode {
            ExtractDestinationMode::Alongside => set.directory.clone(),
            ExtractDestinationMode::Subfolder => subfolder(),
            ExtractDestinationMode::PackageFolder => match package_id {
                Some(id) => self.package_destination(id).await.unwrap_or_else(|_| subfolder()),
                None => subfolder(),
            },
            ExtractDestinationMode::Custom => policy
                .custom_destination
                .map(|p| p.join(sanitize_folder_name(detect::archive_stem(&set.name)).unwrap_or_else(|| "Extracted".into())))
                .unwrap_or_else(subfolder),
        }
    }

    /// Where `extract_archive` would put this set's files (shown before extracting).
    pub async fn preview_extract_destination(&self, key: &str) -> Result<PathBuf, FDownlyError> {
        let set = self.find_set(key).await?;
        let package_id = self.package_of(&set).await;
        Ok(self.resolve_destination(&set, package_id).await)
    }

    /// Queue extraction of a ready archive set. Refuses a set that is already
    /// queued/extracting, and one already extracted unless `force` is set.
    pub async fn extract_archive(&self, key: &str, force: bool) -> Result<ExtractionTask, FDownlyError> {
        self.extract_archive_with(key, force, None).await
    }

    async fn extract_archive_with(
        &self,
        key: &str,
        force: bool,
        conflict_override: Option<ConflictPolicy>,
    ) -> Result<ExtractionTask, FDownlyError> {
        let set = self.find_set(key).await?;
        match set.state {
            ArchiveSetState::Ready => {}
            ArchiveSetState::Unsupported => {
                return Err(FDownlyError::InvalidOperation("This archive type cannot be extracted yet.".into()))
            }
            ArchiveSetState::WaitingForParts => {
                return Err(FDownlyError::InvalidOperation(
                    "Some parts are missing or still downloading.".into(),
                ))
            }
        }
        {
            let tasks = self.extraction.tasks.lock();
            if tasks.values().any(|t| t.archive_key == key && is_active(t.status)) {
                return Err(FDownlyError::InvalidOperation("This archive is already being extracted.".into()));
            }
            if !force && tasks.values().any(|t| t.archive_key == key && t.status == ExtractionStatus::Extracted) {
                return Err(FDownlyError::InvalidOperation("This archive was already extracted.".into()));
            }
        }

        let package_id = self.package_of(&set).await;
        let destination = self.resolve_destination(&set, package_id).await;
        let task = ExtractionTask {
            id: Uuid::new_v4(),
            archive_key: set.key.clone(),
            name: set.name.clone(),
            format: set.format,
            package_id,
            part_paths: set.parts.iter().map(|p| p.path.clone()).collect(),
            destination,
            conflict_policy: conflict_override.unwrap_or(self.get_extraction_policy().conflict_policy),
            status: ExtractionStatus::Queued,
            total_bytes: None,
            extracted_bytes: 0,
            total_entries: None,
            extracted_entries: 0,
            skipped_entries: 0,
            error: None,
            created_at: Utc::now(),
            started_at: None,
            finished_at: None,
        };
        self.download_manager.db().upsert_extraction_task(&task).await?;
        self.extraction.tasks.lock().insert(task.id, task.clone());
        self.emit(CoreEvent::ExtractionUpdated { task: task.clone() });
        self.spawn_extraction(task.id);
        Ok(task)
    }

    fn task(&self, id: Uuid) -> Result<ExtractionTask, FDownlyError> {
        self.extraction
            .tasks
            .lock()
            .get(&id)
            .cloned()
            .ok_or_else(|| FDownlyError::InvalidOperation("Extraction task not found.".into()))
    }

    /// Persist and broadcast a task change made with `f`.
    async fn update_task(&self, id: Uuid, f: impl FnOnce(&mut ExtractionTask)) -> Result<ExtractionTask, FDownlyError> {
        let task = {
            let mut tasks = self.extraction.tasks.lock();
            let t = tasks
                .get_mut(&id)
                .ok_or_else(|| FDownlyError::InvalidOperation("Extraction task not found.".into()))?;
            f(t);
            t.clone()
        };
        self.download_manager.db().upsert_extraction_task(&task).await?;
        self.emit(CoreEvent::ExtractionUpdated { task: task.clone() });
        Ok(task)
    }

    /// Re-queue a failed, cancelled or password-blocked task, refreshing its parts.
    pub async fn retry_extraction(&self, id: Uuid) -> Result<ExtractionTask, FDownlyError> {
        let current = self.task(id)?;
        if !matches!(
            current.status,
            ExtractionStatus::Failed | ExtractionStatus::Cancelled | ExtractionStatus::NeedsPassword
        ) {
            return Err(FDownlyError::InvalidOperation("Only stopped extractions can be retried.".into()));
        }
        let set = self.find_set(&current.archive_key).await?;
        if set.state != ArchiveSetState::Ready {
            return Err(FDownlyError::InvalidOperation(
                "Some parts are missing or still downloading.".into(),
            ));
        }
        let parts: Vec<PathBuf> = set.parts.iter().map(|p| p.path.clone()).collect();
        let task = self
            .update_task(id, |t| {
                t.part_paths = parts;
                t.status = ExtractionStatus::Queued;
                t.error = None;
                t.extracted_bytes = 0;
                t.extracted_entries = 0;
                t.skipped_entries = 0;
                t.started_at = None;
                t.finished_at = None;
            })
            .await?;
        self.spawn_extraction(id);
        Ok(task)
    }

    /// Cancel safely: a queued task stops at once; a running one stops at the
    /// next checkpoint and discards its staged output. Archives are kept.
    pub async fn cancel_extraction(&self, id: Uuid) -> Result<ExtractionTask, FDownlyError> {
        let current = self.task(id)?;
        match current.status {
            ExtractionStatus::Queued => {
                self.update_task(id, |t| {
                    t.status = ExtractionStatus::Cancelled;
                    t.finished_at = Some(Utc::now());
                })
                .await
            }
            ExtractionStatus::Extracting | ExtractionStatus::NeedsDecision => {
                if let Some(flag) = self.extraction.cancels.lock().get(&id) {
                    flag.store(true, Ordering::Relaxed);
                }
                Ok(current)
            }
            _ => Err(FDownlyError::InvalidOperation("This extraction is not running.".into())),
        }
    }

    /// The conflicts a `NeedsDecision` task is waiting on, in a stable order.
    pub fn get_extraction_conflicts(&self, id: Uuid) -> Result<Vec<ExtractionConflict>, FDownlyError> {
        self.extraction
            .decisions
            .lock()
            .get(&id)
            .map(|d| d.conflicts.clone())
            .ok_or_else(|| FDownlyError::InvalidOperation("This extraction is not waiting for a decision.".into()))
    }

    /// Answer a `NeedsDecision` task: one policy per conflict, in the order
    /// `get_extraction_conflicts` returned them. Extraction then commits.
    pub fn resolve_extraction_conflicts(&self, id: Uuid, decisions: Vec<ConflictPolicy>) -> Result<(), FDownlyError> {
        let pending = self
            .extraction
            .decisions
            .lock()
            .remove(&id)
            .ok_or_else(|| FDownlyError::InvalidOperation("This extraction is not waiting for a decision.".into()))?;
        if decisions.len() != pending.conflicts.len() {
            let expected = pending.conflicts.len();
            self.extraction.decisions.lock().insert(id, pending);
            return Err(FDownlyError::InvalidOperation(format!(
                "Expected {expected} decisions, got {}.",
                decisions.len()
            )));
        }
        pending
            .reply
            .send(decisions)
            .map_err(|_| FDownlyError::InvalidOperation("This extraction is no longer running.".into()))
    }

    /// Called from the blocking worker: park the task as `NeedsDecision`
    /// until the user answers or cancels.
    fn wait_for_decisions(
        &self,
        id: Uuid,
        conflicts: &[extract::Conflict],
        cancel: &AtomicBool,
    ) -> Result<Vec<ConflictPolicy>, extract::ExtractError> {
        let (reply, answers) = std::sync::mpsc::sync_channel(1);
        let conflicts = conflicts
            .iter()
            .map(|c| ExtractionConflict {
                path: c.path.to_string_lossy().into_owned(),
                existing_size: c.existing_size,
                existing_modified: to_utc(c.existing_modified),
                existing_is_dir: c.existing_is_dir,
                incoming_size: c.incoming_size,
                incoming_modified: to_utc(c.incoming_modified),
                incoming_is_dir: c.incoming_is_dir,
            })
            .collect();
        self.extraction.decisions.lock().insert(id, PendingDecision { conflicts, reply });
        self.set_status_in_memory(id, ExtractionStatus::NeedsDecision);
        let result = loop {
            if cancel.load(Ordering::Relaxed) {
                break Err(extract::ExtractError::Cancelled);
            }
            match answers.recv_timeout(std::time::Duration::from_millis(200)) {
                Ok(d) => break Ok(d),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break Err(extract::ExtractError::Cancelled),
            }
        };
        self.extraction.decisions.lock().remove(&id);
        self.set_status_in_memory(id, ExtractionStatus::Extracting);
        result
    }

    /// Status change that is not persisted (a pause inside a running task).
    fn set_status_in_memory(&self, id: Uuid, status: ExtractionStatus) {
        let task = {
            let mut tasks = self.extraction.tasks.lock();
            let Some(t) = tasks.get_mut(&id) else { return };
            t.status = status;
            t.clone()
        };
        self.emit(CoreEvent::ExtractionUpdated { task });
    }

    /// Set or clear the password for an archive set. A task waiting for a
    /// password is re-queued when one is provided. `remember` also keeps it
    /// in the OS credential store (issue #4) until it is deleted, or until it
    /// turns out wrong the first time it is used; clearing forgets a
    /// remembered one too.
    pub async fn set_archive_password(&self, key: &str, password: Option<String>, remember: bool) -> Result<(), FDownlyError> {
        match password.filter(|p| !p.is_empty()) {
            Some(p) => {
                if remember {
                    let name = self.find_set(key).await.map(|s| s.name).unwrap_or_else(|_| key.to_string());
                    let (k, v) = (crate::secrets::archive_key(key), p.clone());
                    crate::secrets::run(&self.secrets, move |s| {
                        if s.available() { s.set(&k, &v) } else { Err("The system credential store is not available.".into()) }
                    })
                    .await
                    .map_err(FDownlyError::InvalidOperation)?;
                    self.download_manager.db().remember_archive_password(key, &name, false).await?;
                }
                self.extraction.passwords.lock().insert(key.to_string(), p);
                let waiting: Vec<Uuid> = self
                    .extraction
                    .tasks
                    .lock()
                    .values()
                    .filter(|t| t.archive_key == key && t.status == ExtractionStatus::NeedsPassword)
                    .map(|t| t.id)
                    .collect();
                for id in waiting {
                    self.retry_extraction(id).await?;
                }
            }
            None => {
                self.extraction.passwords.lock().remove(key);
                self.forget_archive_password(key).await?;
            }
        }
        Ok(())
    }

    /// Remove a remembered archive password from the OS store.
    pub async fn forget_archive_password(&self, key: &str) -> Result<(), FDownlyError> {
        self.extraction.passwords.lock().remove(key);
        let k = crate::secrets::archive_key(key);
        let _ = crate::secrets::run(&self.secrets, move |s| if s.available() { s.delete(&k) } else { Ok(()) }).await;
        self.download_manager.db().forget_archive_password(key).await
    }

    /// (archive key, name) of the archive passwords kept in the OS store.
    pub async fn remembered_archive_passwords(&self) -> Result<Vec<(String, String)>, FDownlyError> {
        self.download_manager.db().remembered_archive_passwords().await
    }

    /// Add a saved password (`key` None: tried on every encrypted archive) or
    /// edit one. An empty password on edit keeps the saved value. Returns the
    /// entry's key.
    pub async fn save_archive_password(
        &self,
        key: Option<String>,
        name: &str,
        password: Option<String>,
    ) -> Result<String, FDownlyError> {
        let password = password.filter(|p| !p.is_empty());
        let key = match key {
            Some(key) => {
                if !self.remembered_archive_passwords().await?.iter().any(|(k, _)| *k == key) {
                    return Err(FDownlyError::InvalidOperation("This saved password no longer exists.".into()));
                }
                key
            }
            None if password.is_none() => return Err(FDownlyError::InvalidOperation("Enter a password.".into())),
            None => format!("manual:{}", Uuid::new_v4()),
        };
        if let Some(p) = password {
            let k = crate::secrets::archive_key(&key);
            crate::secrets::run(&self.secrets, move |s| {
                if s.available() { s.set(&k, &p) } else { Err("The system credential store is not available.".into()) }
            })
            .await
            .map_err(FDownlyError::InvalidOperation)?;
            // The saved value replaces one typed earlier this session.
            self.extraction.passwords.lock().remove(&key);
        }
        self.download_manager.db().remember_archive_password(&key, name.trim(), true).await?;
        Ok(key)
    }

    /// A saved password in clear text, for Settings when the user asks to see it.
    pub async fn reveal_archive_password(&self, key: &str) -> Result<String, FDownlyError> {
        if !self.remembered_archive_passwords().await?.iter().any(|(k, _)| k == key) {
            return Err(FDownlyError::InvalidOperation("This saved password no longer exists.".into()));
        }
        let k = crate::secrets::archive_key(key);
        crate::secrets::run(&self.secrets, move |s| s.get(&k))
            .await
            .map_err(FDownlyError::InvalidOperation)?
            .ok_or_else(|| FDownlyError::InvalidOperation("The system credential store no longer has this password.".into()))
    }

    /// Passwords to try for an archive set, best first: typed for it this
    /// session, saved for it, then every other saved or typed one.
    pub(crate) async fn password_candidates(&self, key: &str) -> Vec<Candidate> {
        let mut found: Vec<Candidate> = Vec::new();
        let mut add = |value: String, entry: Option<String>, own: bool| match found.iter_mut().find(|c| c.value == value) {
            Some(c) => c.entry = c.entry.take().or(entry),
            None => found.push(Candidate { value, entry, own }),
        };
        let (own, others): (Vec<_>, Vec<_>) =
            self.extraction.passwords.lock().clone().into_iter().partition(|(k, _)| k == key);
        for (_, value) in own {
            add(value, None, true);
        }
        let mut saved = self.remembered_archive_passwords().await.unwrap_or_default();
        saved.sort_by_key(|(k, _)| k != key); // stable: this archive's entry first
        let keys: Vec<String> = saved.into_iter().map(|(k, _)| k).collect();
        let values = crate::secrets::run(&self.secrets, move |s| {
            keys.into_iter()
                .filter_map(|k| s.get(&crate::secrets::archive_key(&k)).ok().flatten().map(|v| (k, v)))
                .collect::<Vec<_>>()
        })
        .await;
        for (k, value) in values {
            let own = k == key;
            add(value, Some(k), own);
        }
        for (_, value) in others {
            add(value, None, false);
        }
        found
    }

    /// Remove finished task records (never files). Active tasks are kept.
    pub async fn clear_extraction_tasks(&self, ids: &[Uuid]) -> Result<Vec<Uuid>, FDownlyError> {
        let removable: Vec<Uuid> = {
            let tasks = self.extraction.tasks.lock();
            ids.iter()
                .copied()
                .filter(|id| tasks.get(id).is_some_and(|t| !is_active(t.status)))
                .collect()
        };
        self.download_manager.db().delete_extraction_tasks(&removable).await?;
        let mut tasks = self.extraction.tasks.lock();
        for id in &removable {
            tasks.remove(id);
            self.emit(CoreEvent::ExtractionRemoved { id: *id });
        }
        Ok(removable)
    }

    // ------------------------------------------------------------------
    // Worker
    // ------------------------------------------------------------------

    pub(crate) fn spawn_extraction(&self, id: Uuid) {
        let core = self.clone();
        tokio::spawn(async move {
            if let Err(e) = core.run_extraction(id).await {
                warn!("Extraction task {id} failed to run: {e}");
            }
        });
    }

    async fn run_extraction(&self, id: Uuid) -> Result<(), FDownlyError> {
        let _permit = self
            .extraction
            .worker
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| FDownlyError::InvalidOperation("extraction worker closed".into()))?;

        // It may have been cancelled or cleared while waiting for the worker.
        if self.task(id).ok().map(|t| t.status) != Some(ExtractionStatus::Queued) {
            return Ok(());
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.extraction.cancels.lock().insert(id, cancel.clone());
        let task = self
            .update_task(id, |t| {
                t.status = ExtractionStatus::Extracting;
                t.started_at = Some(Utc::now());
                t.error = None;
            })
            .await?;
        info!("Extracting {} to {}", task.name, task.destination.display());

        let candidates = self.password_candidates(&task.archive_key).await;
        let tried = candidates.clone();
        let core = self.clone();
        let job = task.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            let staging = staging_dir(&job);
            try_passwords(&candidates, |password| {
                let req = extract::Request {
                    format: job.format,
                    parts: &job.part_paths,
                    destination: &job.destination,
                    staging: &staging,
                    password,
                    conflict: job.conflict_policy,
                    limits: extract::Limits::default(),
                };
                extract::extract_with(&req, &cancel, &mut |p| core.report_progress(job.id, p), &mut |c| {
                    core.wait_for_decisions(job.id, c, &cancel)
                })
            })
        })
        .await;
        self.extraction.cancels.lock().remove(&id);

        let (status, error) = match outcome {
            Ok(Ok(used)) => {
                if let Some(entry) = used.and_then(|i| tried[i].entry.as_deref()) {
                    let _ = self.download_manager.db().verify_archive_password(entry).await;
                }
                (ExtractionStatus::Extracted, None)
            }
            Ok(Err(e @ (extract::ExtractError::PasswordRequired | extract::ExtractError::WrongPassword))) => {
                let key = &task.archive_key;
                // Drop what was typed for this archive, unless it was replaced
                // while this ran. Saved passwords stay (they may fit other
                // archives), except one that has never worked.
                let typed = {
                    let mut passwords = self.extraction.passwords.lock();
                    let stale = passwords.get(key).is_some_and(|p| tried.iter().any(|c| c.value == *p));
                    if stale {
                        passwords.remove(key);
                    }
                    stale
                };
                if self.download_manager.db().archive_password_unverified(key).await.unwrap_or(false)
                    && tried.iter().any(|c| c.own)
                {
                    let _ = self.forget_archive_password(key).await;
                }
                let message = if !typed && !tried.is_empty() {
                    "None of the saved passwords opened this archive. Enter its password to extract it.".to_string()
                } else {
                    e.to_string()
                };
                (ExtractionStatus::NeedsPassword, Some(message))
            }
            Ok(Err(e @ extract::ExtractError::Cancelled)) => (ExtractionStatus::Cancelled, Some(e.to_string())),
            Ok(Err(e)) => (ExtractionStatus::Failed, Some(e.to_string())),
            Err(e) => (ExtractionStatus::Failed, Some(format!("Extraction worker crashed: {e}"))),
        };
        self.update_task(id, |t| {
            t.status = status;
            t.error = error;
            t.finished_at = Some(Utc::now());
        })
        .await?;
        Ok(())
    }

    /// Called from the blocking worker; updates memory and broadcasts only.
    fn report_progress(&self, id: Uuid, p: &extract::Progress) {
        let task = {
            let mut tasks = self.extraction.tasks.lock();
            let Some(t) = tasks.get_mut(&id) else { return };
            t.total_bytes = p.total_bytes;
            t.extracted_bytes = p.bytes;
            t.total_entries = p.total_entries;
            t.extracted_entries = p.entries;
            t.skipped_entries = p.skipped;
            t.clone()
        };
        self.emit(CoreEvent::ExtractionUpdated { task });
    }

    /// Re-queue tasks recovered at startup and start the auto-extract listener.
    pub(crate) fn start_extraction_services(&self, requeue: Vec<Uuid>) {
        for id in requeue {
            self.spawn_extraction(id);
        }
        let mut rx = self.subscribe();
        let core = self.clone();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(CoreEvent::DownloadStatusChanged { id, status: DownloadStatus::Completed, .. }) => {
                        // Check the hash first (DL-004); extract only files that
                        // were verified or had no hash to check.
                        // Spawned: hashing a large file must not hold up events.
                        let core = core.clone();
                        tokio::spawn(async move {
                            let checksum = core.verify_download_checksum(id).await.ok().flatten();
                            let trusted = !matches!(
                                checksum,
                                Some(fdownly_types::ChecksumStatus::Mismatch | fdownly_types::ChecksumStatus::Error)
                            );
                            if trusted && core.get_extraction_policy().auto_extract {
                                core.auto_extract_for(id).await;
                            }
                        });
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    _ => {}
                }
            }
        });
    }

    /// Unattended extraction for sets completed by `download_id`. Skips sets
    /// that already have any task, and never overwrites existing files.
    async fn auto_extract_for(&self, download_id: Uuid) {
        let Ok(sets) = self.get_archive_sets().await else { return };
        for set in sets {
            let ours = set.parts.iter().any(|p| p.download_id == Some(download_id));
            let known = self.extraction.tasks.lock().values().any(|t| t.archive_key == set.key);
            if !ours || known || set.state != ArchiveSetState::Ready {
                continue;
            }
            let conflict = match self.get_extraction_policy().conflict_policy {
                ConflictPolicy::Overwrite => ConflictPolicy::Rename,
                other => other,
            };
            if let Err(e) = self.extract_archive_with(&set.key, false, Some(conflict)).await {
                warn!("Auto-extract of {} skipped: {e}", set.name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use extract::ExtractError as E;

    fn saved(value: &str, own: bool) -> Candidate {
        Candidate { value: value.into(), entry: Some(value.into()), own }
    }

    fn open_with<'a>(
        right: Option<&'static str>,
        seen: &'a mut Vec<Option<String>>,
    ) -> impl FnMut(Option<&str>) -> Result<extract::Progress, E> + 'a {
        move |pw| {
            seen.push(pw.map(String::from));
            match (right, pw) {
                (None, _) => Ok(Default::default()),
                (Some(_), None) => Err(E::PasswordRequired),
                (Some(r), Some(p)) if r == p => Ok(Default::default()),
                _ => Err(E::WrongPassword),
            }
        }
    }

    #[test]
    fn saved_passwords_are_tried_only_on_encrypted_archives() {
        let list = [saved("a", false), saved("b", false)];
        let mut seen = vec![];
        assert_eq!(try_passwords(&list, open_with(None, &mut seen)), Ok(None));
        assert_eq!(seen, [None]);

        let mut seen = vec![];
        assert_eq!(try_passwords(&list, open_with(Some("b"), &mut seen)), Ok(Some(1)));
        assert_eq!(seen.len(), 3);

        assert_eq!(try_passwords(&list, open_with(Some("z"), &mut vec![])), Err(E::WrongPassword));
        assert_eq!(try_passwords(&[], open_with(Some("z"), &mut vec![])), Err(E::PasswordRequired));
    }

    #[test]
    fn an_archives_own_password_goes_first_and_other_errors_stop() {
        let mut seen = vec![];
        assert_eq!(try_passwords(&[saved("own", true), saved("x", false)], open_with(Some("own"), &mut seen)), Ok(Some(0)));
        assert_eq!(seen, [Some("own".to_string())]);
        let mut calls = 0;
        let r = try_passwords(&[saved("a", false)], |_| { calls += 1; Err(E::Io("disk full".into())) });
        assert_eq!((r, calls), (Err(E::Io("disk full".into())), 1));
    }
}
