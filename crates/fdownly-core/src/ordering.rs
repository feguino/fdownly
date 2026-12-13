//! Priority and manual order (design.md §9).
//!
//! Scheduling order within a queue: higher priority first, then persisted
//! manual rank, then oldest first. Reordering never preempts active transfers;
//! it only changes which eligible download starts next.

use crate::{FDownlyCore, FDownlyError};
use fdownly_types::{Download, DownloadScheduling, Priority};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Sort downloads into the order the scheduler should consider them.
pub fn sort_for_scheduling(downloads: &mut [Download], meta: &HashMap<Uuid, DownloadScheduling>) {
    downloads.sort_by(|a, b| scheduling_cmp(a, b, meta));
}

fn scheduling_cmp(a: &Download, b: &Download, meta: &HashMap<Uuid, DownloadScheduling>) -> Ordering {
    let pa = meta.get(&a.id).map(|m| m.priority).unwrap_or_default();
    let pb = meta.get(&b.id).map(|m| m.priority).unwrap_or_default();
    let ra = meta.get(&a.id).and_then(|m| m.rank);
    let rb = meta.get(&b.id).and_then(|m| m.rank);
    pb.cmp(&pa) // higher priority first
        .then_with(|| match (ra, rb) {
            (Some(x), Some(y)) => x.cmp(&y),
            (Some(_), None) => Ordering::Less, // ranked before unranked
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        })
        .then_with(|| a.created_at.cmp(&b.created_at))
}

impl FDownlyCore {
    pub async fn get_scheduling(&self) -> Result<Vec<DownloadScheduling>, FDownlyError> {
        Ok(self.download_manager.db().load_scheduling().await?.into_values().collect())
    }

    /// Change priority. Does not stop or start anything by itself.
    pub async fn set_download_priority(
        &self,
        ids: Vec<Uuid>,
        priority: Priority,
    ) -> Result<Vec<DownloadScheduling>, FDownlyError> {
        self.download_manager.db().set_priority(&ids, priority).await?;
        self.get_scheduling().await
    }

    /// Persist a queue's complete manual order. `ordered_ids` must contain every
    /// download of the queue exactly once, so ranks are unambiguous.
    pub async fn reorder_queue(
        &self,
        queue_id: Uuid,
        ordered_ids: Vec<Uuid>,
    ) -> Result<Vec<DownloadScheduling>, FDownlyError> {
        let db = self.download_manager.db();
        let in_queue: HashSet<Uuid> = db
            .get_downloads_by_queue(queue_id)
            .await?
            .into_iter()
            .map(|d| d.id)
            .collect();
        let requested: HashSet<Uuid> = ordered_ids.iter().copied().collect();
        if requested.len() != ordered_ids.len() {
            return Err(FDownlyError::InvalidOperation("Order contains duplicate downloads".into()));
        }
        if requested != in_queue {
            return Err(FDownlyError::InvalidOperation(
                "Order must list every download in the queue exactly once".into(),
            ));
        }
        db.set_ranks(&ordered_ids).await?;
        self.get_scheduling().await
    }

    /// Downloads of a queue in scheduling order.
    pub async fn queue_downloads_in_order(&self, queue_id: Uuid) -> Result<Vec<Download>, FDownlyError> {
        let db = self.download_manager.db();
        let mut downloads = db.get_downloads_by_queue(queue_id).await?;
        let meta = db.load_scheduling().await?;
        sort_for_scheduling(&mut downloads, &meta);
        Ok(downloads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Utc};
    use std::path::PathBuf;

    fn dl(age_secs: i64) -> Download {
        let mut d = Download::new("https://e.com/x".into(), PathBuf::from("/tmp"), Uuid::nil());
        d.created_at = Utc::now() - Duration::seconds(age_secs);
        d
    }

    fn meta(entries: &[(&Download, Priority, Option<i64>)]) -> HashMap<Uuid, DownloadScheduling> {
        entries
            .iter()
            .map(|(d, p, r)| (d.id, DownloadScheduling { download_id: d.id, priority: *p, rank: *r }))
            .collect()
    }

    #[test]
    fn defaults_to_fifo() {
        let (old, new) = (dl(100), dl(10));
        let mut v = vec![new.clone(), old.clone()];
        sort_for_scheduling(&mut v, &HashMap::new());
        assert_eq!(v[0].id, old.id);
    }

    #[test]
    fn priority_beats_rank_and_rank_beats_age() {
        let (a, b, c, d) = (dl(400), dl(300), dl(200), dl(100));
        let m = meta(&[
            (&a, Priority::Normal, Some(1)),
            (&b, Priority::Normal, Some(0)),
            (&c, Priority::High, None),
            (&d, Priority::Normal, None),
        ]);
        let mut v = vec![a.clone(), b.clone(), c.clone(), d.clone()];
        sort_for_scheduling(&mut v, &m);
        let ids: Vec<_> = v.iter().map(|x| x.id).collect();
        // c (High) first; then ranked b(0), a(1); then unranked d.
        assert_eq!(ids, vec![c.id, b.id, a.id, d.id]);
    }

    #[test]
    fn priority_levels_roundtrip() {
        for p in [Priority::Lowest, Priority::Low, Priority::Normal, Priority::High, Priority::Highest] {
            assert_eq!(Priority::from_i64(p.as_i64()), p);
        }
        assert!(Priority::Highest > Priority::Normal);
    }
}
