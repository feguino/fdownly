//! Mirrors in a running download (docs/multi-mirror.md §1–3, §5).
//!
//! A child module of `download_task`, so it works on the task's state.
//!
//! - Verified downloads (with an expected checksum) and compatible mirrors:
//!   [`DownloadTask::download_pooled`] lets every usable source pull segments
//!   from one queue; faster sources take more.
//! - Unverified downloads: [`DownloadTask::failover_restart`] switches to the
//!   next usable mirror and downloads the whole file again from it, so bytes
//!   from two sources never meet in one file.

use super::*;
use crate::engine::{probe_mirror, SegmentResult};
use fdownly_types::{DownloadMirror, MirrorStrategy, MirrorValidation, SourceActivity, SourceState};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// One URL the pool can download from.
struct Source {
    mirror_id: Option<Uuid>,
    url: String,
    max_connections: u32,
    active: u32,
    failures: u32,
    wait_until: Option<Instant>,
    /// Why it is out for this run.
    out: Option<String>,
    bytes: Arc<AtomicU64>,
    last_bytes: u64,
    speed: f64,
    completed: u32,
}

impl Source {
    fn state(&self, now: Instant) -> SourceState {
        if self.out.is_some() {
            SourceState::Out
        } else if self.active > 0 {
            SourceState::Active
        } else if self.wait_until.is_some_and(|w| w > now) {
            SourceState::Waiting
        } else {
            SourceState::Idle
        }
    }
}

/// Errors that show the source serves something else.
fn is_incompatible(e: &FDownlyError) -> bool {
    matches!(
        e,
        FDownlyError::RangeIgnored(_) | FDownlyError::SourceChanged(_) | FDownlyError::SizeMismatch { .. }
    )
}

/// Pieces for a pooled download: about `segments × sources × 2`, each
/// 1–32 MiB, at most 128.
pub(super) fn piece_ranges(size: u64, segments: u32, sources: usize) -> Vec<(u64, u64)> {
    const MIB: u64 = 1024 * 1024;
    if size == 0 {
        return vec![(0, 0)];
    }
    let target = (segments.max(1) as u64) * (sources.max(1) as u64) * 2;
    let mut piece = (size / target).clamp(MIB, 32 * MIB);
    if size.div_ceil(piece) > 128 {
        piece = size.div_ceil(128);
    }
    let mut out = Vec::new();
    let mut start = 0;
    while start < size {
        let end = (start + piece).min(size) - 1;
        out.push((start, end));
        start = end + 1;
    }
    out
}

impl DownloadTask {
    /// Mirrors that may be tested and used now.
    fn enabled_mirrors(&self) -> impl Iterator<Item = &DownloadMirror> {
        self.mirror_set.mirrors.iter().filter(|m| m.enabled)
    }

    /// The download has an expected hash: bytes from several sources can be
    /// combined, because the final check proves the result.
    fn verified(&self) -> bool {
        self.download.checksum.is_some()
    }

    /// Credentials and cookies go only to the primary's origin (and its
    /// redirect target), never to another mirror.
    pub(super) fn credentials_for(&self, url: &str) -> Option<(String, String)> {
        let primary = same_origin(&self.download.url, url)
            || self.download.final_url.as_deref().is_some_and(|f| same_origin(f, url));
        if primary { self.credentials.clone() } else { None }
    }

    pub(super) async fn emit_mirrors(&mut self) {
        if let Ok(set) = self.db.load_mirror_set(self.download.id).await {
            self.mirror_set = set.clone();
            let _ = self.event_tx.send(CoreEvent::MirrorsChanged { download_id: self.download.id, set });
        }
    }

    /// Load the mirror list; for an unverified download that failed over
    /// earlier, continue on that mirror.
    pub(super) async fn load_mirrors(&mut self) -> Result<(), FDownlyError> {
        self.mirror_set = self.db.load_mirror_set(self.download.id).await?;
        if self.download.segments.is_empty() && self.mirror_set.active_source.is_some() {
            // A fresh start goes back to the primary URL.
            self.db.set_active_source(self.download.id, None).await?;
            self.mirror_set.active_source = None;
        }
        self.active_url = self.mirror_set.active_source.and_then(|id| {
            self.mirror_set.mirrors.iter().find(|m| m.id == id).map(|m| m.url.clone())
        });
        Ok(())
    }

    /// Test every enabled mirror that is not known to be unusable.
    pub(super) async fn test_mirrors(&mut self) {
        let size = self.download.size;
        let candidates: Vec<DownloadMirror> = self
            .enabled_mirrors()
            .filter(|m| !matches!(m.validation, MirrorValidation::Incompatible | MirrorValidation::Failed))
            .cloned()
            .collect();
        if candidates.is_empty() {
            return;
        }
        let probes = candidates.iter().map(|m| {
            let cookies = self.cookies_for(&m.url);
            let credentials = self.credentials_for(&m.url);
            let client = self.client.clone();
            let url = m.url.clone();
            async move { probe_mirror(&client, &url, size, cookies.as_deref(), credentials.as_ref()).await }
        });
        let results = futures::future::join_all(probes).await;
        for (m, p) in candidates.iter().zip(results) {
            let _ = self.db.set_mirror_validation(m.id, p.validation, p.size, p.error.as_deref()).await;
        }
        self.emit_mirrors().await;
    }

    /// Use the pool: verified, known size, ranges, and a mirror that serves them.
    pub(super) fn use_pool(&self) -> bool {
        self.verified()
            && self.active_url.is_none()
            && self.download.size.is_some_and(|s| s > 0)
            && self.download.segments.iter().all(|s| !s.is_unknown_size())
            && self.enabled_mirrors().any(|m| m.validation.serves_ranges())
    }

    /// Re-split a download that has not started into pieces for the pool.
    async fn plan_pieces(&mut self, sources: usize) -> Result<(), FDownlyError> {
        let size = self.download.size.unwrap_or(0);
        let pieces = piece_ranges(size, self.segment_count, sources);
        if pieces.len() == self.download.segments.len() {
            return Ok(());
        }
        for segment in &self.download.segments {
            let _ = tokio::fs::remove_file(self.part_path(segment)).await;
        }
        self.download.segments = pieces
            .into_iter()
            .enumerate()
            .map(|(i, (start, end))| Segment::new(i as u32, start, end))
            .collect();
        self.total_downloaded.store(0, Ordering::Release);
        self.db.save_transfer(&self.download).await?;
        let _ = self.event_tx.send(CoreEvent::DownloadUpdated { download: self.download.clone() });
        Ok(())
    }

    /// Every usable source pulls segments from one queue.
    pub(super) async fn download_pooled(&mut self) -> Result<(), FDownlyError> {
        let primary_url = self.effective_url().to_string();
        let default_connections = self.segment_count.max(1);
        let mut sources = vec![Source {
            mirror_id: None,
            url: primary_url,
            max_connections: default_connections,
            active: 0,
            failures: 0,
            wait_until: None,
            out: None,
            bytes: Arc::new(AtomicU64::new(0)),
            last_bytes: 0,
            speed: 0.0,
            completed: 0,
        }];
        for m in self.enabled_mirrors().filter(|m| m.validation.serves_ranges()) {
            sources.push(Source {
                mirror_id: Some(m.id),
                url: m.url.clone(),
                max_connections: m.max_connections.unwrap_or(default_connections).max(1),
                active: 0,
                failures: 0,
                wait_until: None,
                out: None,
                bytes: Arc::new(AtomicU64::new(0)),
                last_bytes: 0,
                speed: 0.0,
                completed: 0,
            });
        }
        let failover = self.mirror_set.strategy == MirrorStrategy::Failover;

        self.sync_parts().await?;
        if self.total_downloaded.load(Ordering::Acquire) == 0 {
            self.plan_pieces(sources.len()).await?;
        }
        let mut queue: VecDeque<usize> =
            (0..self.download.segments.len()).filter(|&i| !self.download.segments[i].complete).collect();
        info!(
            "{}: {} segments from {} sources ({:?})",
            self.download.filename,
            queue.len(),
            sources.len(),
            self.mirror_set.strategy
        );

        let reporter = self.spawn_progress_reporter();
        let mut set: JoinSet<(usize, usize, Result<SegmentResult, FDownlyError>)> = JoinSet::new();
        let mut last_error: Option<FDownlyError> = None;
        let mut last_emit = Instant::now();
        let mut mirrors_changed = false;

        let result = loop {
            if self.cancelled.load(Ordering::Acquire) {
                break Err(FDownlyError::Cancelled);
            }
            if self.paused.load(Ordering::Acquire) {
                break Err(FDownlyError::Paused);
            }

            // Hand out work. Failover: only the first source that is not out.
            let now = Instant::now();
            let first_in = sources.iter().position(|s| s.out.is_none());
            for (si, source) in sources.iter_mut().enumerate() {
                let eligible = source.out.is_none()
                    && source.wait_until.is_none_or(|w| now >= w)
                    && (!failover || Some(si) == first_in);
                while eligible && source.active < source.max_connections {
                    let Some(seg) = queue.pop_front() else { break };
                    let worker = self
                        .worker_for(self.download.segments[seg].clone(), &source.url)
                        .with_source_counter(source.bytes.clone());
                    source.active += 1;
                    set.spawn(async move { (seg, si, worker.run().await) });
                }
            }

            if queue.is_empty() && set.is_empty() {
                break Ok(());
            }
            if set.is_empty() && sources.iter().all(|s| s.out.is_some()) {
                break Err(last_error.take().unwrap_or_else(|| FDownlyError::Unknown("no source left".into())));
            }

            let joined = tokio::select! {
                j = set.join_next(), if !set.is_empty() => j,
                _ = tokio::time::sleep(Duration::from_millis(250)) => None,
            };
            if let Some(joined) = joined {
                let (seg, si, outcome) = match joined {
                    Ok(v) => v,
                    Err(e) if e.is_cancelled() => continue,
                    Err(e) => break Err(FDownlyError::Unknown(format!("Segment task panicked: {e}"))),
                };
                let source = &mut sources[si];
                source.active -= 1;
                match outcome {
                    Ok(_) => {
                        source.completed += 1;
                        source.failures = 0;
                        let segment = &mut self.download.segments[seg];
                        segment.downloaded = segment.size();
                        segment.complete = true;
                    }
                    Err(FDownlyError::Paused) => {
                        self.paused.store(true, Ordering::Release);
                        break Err(FDownlyError::Paused);
                    }
                    Err(FDownlyError::Cancelled) => break Err(FDownlyError::Cancelled),
                    Err(e) => {
                        // The segment keeps what it wrote and goes back to the queue.
                        let path = self.part_path(&self.download.segments[seg]);
                        self.download.segments[seg].downloaded =
                            tokio::fs::metadata(&path).await.map(|m| m.len()).unwrap_or(0);
                        queue.push_front(seg);
                        let host = crate::engine::host_key(&source.url);
                        let (out, validation) = if is_incompatible(&e) {
                            (true, Some(MirrorValidation::Incompatible))
                        } else if Self::should_retry(&e) {
                            source.failures += 1;
                            if source.failures > self.max_retries {
                                (true, Some(MirrorValidation::Unreachable))
                            } else {
                                let delay = self.retry_delay(source.failures, &e);
                                warn!("Source {host} failed ({e}); retrying in {delay:?}");
                                source.wait_until = Some(Instant::now() + delay);
                                (false, None)
                            }
                        } else {
                            (true, Some(MirrorValidation::Failed))
                        };
                        if out {
                            warn!("Source {host} is out for this download: {e}");
                            source.out = Some(e.to_string());
                            if let (Some(id), Some(v)) = (source.mirror_id, validation) {
                                let _ = self.db.set_mirror_validation(id, v, None, Some(&e.to_string())).await;
                                mirrors_changed = true;
                            }
                        }
                        last_error = Some(e);
                    }
                }
            }

            if last_emit.elapsed() >= Duration::from_secs(1) {
                let elapsed = last_emit.elapsed().as_secs_f64();
                last_emit = Instant::now();
                self.emit_activity(&mut sources, elapsed);
                if mirrors_changed {
                    mirrors_changed = false;
                    self.emit_mirrors().await;
                }
            }
        };

        set.abort_all();
        while set.join_next().await.is_some() {}
        reporter.stop().await;
        for s in &mut sources {
            s.active = 0;
            s.speed = 0.0;
        }
        self.emit_activity(&mut sources, 1.0);
        if mirrors_changed {
            self.emit_mirrors().await;
        }
        self.sync_parts().await?;
        result
    }

    fn emit_activity(&self, sources: &mut [Source], elapsed: f64) {
        let now = Instant::now();
        let activity = sources
            .iter_mut()
            .map(|s| {
                let bytes = s.bytes.load(Ordering::Relaxed);
                let instant = bytes.saturating_sub(s.last_bytes) as f64 / elapsed.max(0.001);
                s.last_bytes = bytes;
                s.speed = if s.active == 0 { 0.0 } else { 0.4 * instant + 0.6 * s.speed };
                SourceActivity {
                    mirror_id: s.mirror_id,
                    state: s.state(now),
                    active_connections: s.active,
                    speed: s.speed as u64,
                    segments_completed: s.completed,
                    error: s.out.clone(),
                }
            })
            .collect();
        let _ = self.event_tx.send(CoreEvent::MirrorActivity { download_id: self.download.id, sources: activity });
    }

    /// Unverified download: the current source failed for good. Start the
    /// whole file again on the next usable mirror, by priority.
    pub(super) async fn failover_restart(&mut self, mut err: FDownlyError) -> Result<(), FDownlyError> {
        let mut tried: Vec<Uuid> = self.mirror_set.active_source.into_iter().collect();
        loop {
            if matches!(err, FDownlyError::Paused | FDownlyError::Cancelled | FDownlyError::Io(_)) {
                return Err(err);
            }
            let next = self
                .enabled_mirrors()
                .filter(|m| m.validation.usable() && !tried.contains(&m.id))
                .min_by_key(|m| m.priority)
                .cloned();
            let Some(mirror) = next else { return Err(err) };
            tried.push(mirror.id);
            warn!("{}: {err}; starting again from mirror {}", self.download.filename, crate::engine::host_key(&mirror.url));

            for segment in &self.download.segments {
                let _ = tokio::fs::remove_file(self.part_path(segment)).await;
            }
            self.active_url = Some(mirror.url.clone());
            self.if_range = None;
            self.db.set_active_source(self.download.id, Some(mirror.id)).await?;
            if mirror.size.is_some() {
                self.download.size = mirror.size;
            }
            let size = self.download.size;
            let ranged = mirror.validation == MirrorValidation::Compatible;
            self.download.segments = match size {
                Some(s) if ranged && s > 1024 * 1024 && self.segment_count > 1 => {
                    self.calculate_segments(self.segment_count as usize)
                }
                Some(s) if s > 0 => vec![Segment::new(0, 0, s - 1)],
                _ => vec![Segment::new(0, 0, u64::MAX)],
            };
            self.total_downloaded.store(0, Ordering::Release);
            self.db.save_transfer(&self.download).await?;
            let _ = self.event_tx.send(CoreEvent::DownloadUpdated { download: self.download.clone() });
            self.emit_mirrors().await;

            let mut result = self.download_parts().await;
            if let Err(FDownlyError::RangeIgnored(_)) = result {
                self.fallback_to_single_connection().await?;
                result = self.download_parts().await;
            }
            match result {
                Ok(()) => return Ok(()),
                Err(e) => {
                    let _ = self
                        .db
                        .set_mirror_validation(
                            mirror.id,
                            if is_incompatible(&e) { MirrorValidation::Incompatible } else { MirrorValidation::Unreachable },
                            mirror.size,
                            Some(&e.to_string()),
                        )
                        .await;
                    err = e;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::piece_ranges;

    #[test]
    fn pieces_cover_the_file_exactly() {
        const MIB: u64 = 1024 * 1024;
        for (size, segs, srcs) in [(10 * MIB + 3, 4, 3), (MIB / 2, 8, 2), (5_000 * MIB, 8, 4), (1, 1, 1)] {
            let p = piece_ranges(size, segs, srcs);
            assert_eq!(p[0].0, 0);
            assert_eq!(p.last().unwrap().1, size - 1);
            assert!(p.windows(2).all(|w| w[0].1 + 1 == w[1].0), "contiguous");
            assert!(p.len() <= 128);
        }
        assert_eq!(piece_ranges(10 * MIB, 4, 3).len(), 10, "1 MiB minimum");
    }
}
