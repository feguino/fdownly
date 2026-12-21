//! Caps on simultaneous connections.
//!
//! Every segment worker holds a [`ConnectionPermit`] while its request is
//! open: one slot of the global cap and one of its server's cap. Workers
//! over a cap wait (still answering pause and cancel). Limits can change at
//! any time; open connections are never cut, new ones wait until the count
//! is under the new cap.

use crate::error::FDownlyError;
use fdownly_types::ConnectionLimits;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

#[derive(Default)]
struct State {
    limits: ConnectionLimits,
    total: u32,
    per_host: HashMap<String, u32>,
}

#[derive(Clone, Default)]
pub struct ConnectionLimiter {
    state: Arc<Mutex<State>>,
    freed: Arc<Notify>,
}

/// The server a URL connects to: `host:port`, lowercase.
pub fn host_key(url: &str) -> String {
    match url::Url::parse(url) {
        Ok(u) => format!(
            "{}:{}",
            u.host_str().unwrap_or("").to_ascii_lowercase(),
            u.port_or_known_default().unwrap_or(0)
        ),
        Err(_) => String::new(),
    }
}

impl ConnectionLimiter {
    pub fn new(limits: ConnectionLimits) -> Self {
        let limiter = Self::default();
        limiter.set_limits(limits);
        limiter
    }

    pub fn set_limits(&self, limits: ConnectionLimits) {
        self.state.lock().limits = limits;
        self.freed.notify_waiters();
    }

    fn try_take(&self, host: &str, host_cap: Option<u32>) -> bool {
        let mut s = self.state.lock();
        let ConnectionLimits { max_total, max_per_host } = s.limits;
        let max_per_host = host_cap.unwrap_or(max_per_host);
        let on_host = s.per_host.get(host).copied().unwrap_or(0);
        if (max_total != 0 && s.total >= max_total) || (max_per_host != 0 && on_host >= max_per_host) {
            return false;
        }
        s.total += 1;
        *s.per_host.entry(host.to_string()).or_insert(0) += 1;
        true
    }

    /// Wait for a slot on `url`'s server. Returns `Paused`/`Cancelled` if
    /// either flag is set while waiting.
    pub async fn acquire(
        &self,
        url: &str,
        paused: &AtomicBool,
        cancelled: &AtomicBool,
    ) -> Result<ConnectionPermit, FDownlyError> {
        self.acquire_up_to(None, url, paused, cancelled).await
    }

    /// As [`Self::acquire`], with a site rule's cap for the server, if any,
    /// in place of the general one.
    pub async fn acquire_up_to(
        &self,
        host_cap: Option<u32>,
        url: &str,
        paused: &AtomicBool,
        cancelled: &AtomicBool,
    ) -> Result<ConnectionPermit, FDownlyError> {
        let host = host_key(url);
        loop {
            // Register for wake-ups before checking, so a release between the
            // check and the wait is not missed.
            let freed = self.freed.notified();
            if self.try_take(&host, host_cap) {
                return Ok(ConnectionPermit { limiter: self.clone(), host });
            }
            if cancelled.load(Ordering::Acquire) {
                return Err(FDownlyError::Cancelled);
            }
            if paused.load(Ordering::Acquire) {
                return Err(FDownlyError::Paused);
            }
            let _ = tokio::time::timeout(Duration::from_millis(250), freed).await;
        }
    }

    /// `(total, on this url's server)` connections open now.
    pub fn open(&self, url: &str) -> (u32, u32) {
        let s = self.state.lock();
        (s.total, s.per_host.get(&host_key(url)).copied().unwrap_or(0))
    }
}

/// One open connection; released on drop.
pub struct ConnectionPermit {
    limiter: ConnectionLimiter,
    host: String,
}

impl Drop for ConnectionPermit {
    fn drop(&mut self) {
        {
            let mut s = self.limiter.state.lock();
            s.total = s.total.saturating_sub(1);
            if let Some(n) = s.per_host.get_mut(&self.host) {
                *n -= 1;
                if *n == 0 {
                    s.per_host.remove(&self.host);
                }
            }
        }
        self.limiter.freed.notify_waiters();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags() -> (AtomicBool, AtomicBool) {
        (AtomicBool::new(false), AtomicBool::new(false))
    }

    #[tokio::test]
    async fn caps_per_host_and_total() {
        let l = ConnectionLimiter::new(ConnectionLimits { max_total: 3, max_per_host: 2 });
        let (p, c) = flags();
        let a1 = l.acquire("https://a.com/x", &p, &c).await.unwrap();
        let _a2 = l.acquire("https://A.com:443/y", &p, &c).await.unwrap();
        assert!(!l.try_take(&host_key("https://a.com/z"), None), "per-host cap");
        let _b1 = l.acquire("https://b.com/", &p, &c).await.unwrap();
        assert!(!l.try_take(&host_key("https://c.com/"), None), "total cap");
        assert_eq!(l.open("https://a.com/"), (3, 2));
        // A waiter gets the slot as soon as one is released.
        let l2 = l.clone();
        let waiter = tokio::spawn(async move {
            let (p, c) = flags();
            l2.acquire("https://a.com/w", &p, &c).await.map(|_| ())
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!waiter.is_finished());
        drop(a1);
        tokio::time::timeout(Duration::from_secs(1), waiter).await.unwrap().unwrap().unwrap();
    }

    #[tokio::test]
    async fn zero_means_unlimited_and_waiters_honor_cancel() {
        let l = ConnectionLimiter::new(ConnectionLimits { max_total: 0, max_per_host: 0 });
        let (p, c) = flags();
        let held: Vec<_> = futures::future::join_all((0..50).map(|_| l.acquire("http://h/", &p, &c))).await;
        assert!(held.iter().all(|r| r.is_ok()));
        l.set_limits(ConnectionLimits { max_total: 1, max_per_host: 1 });
        c.store(true, Ordering::Release);
        assert!(matches!(l.acquire("http://h/", &p, &c).await, Err(FDownlyError::Cancelled)));
        drop(held);
        assert_eq!(l.open("http://h/"), (0, 0));
    }
}
