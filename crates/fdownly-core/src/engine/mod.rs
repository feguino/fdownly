//! Download Engine - The heart of FDownly
//!
//! This module implements a robust, IDM-style download engine with:
//! - Multi-segment parallel downloads
//! - Atomic persistence (SQLite)
//! - Token bucket rate limiting
//! - Clean pause/resume/cancel
//! - Crash-safe resume

pub mod http_client;
mod persistence;
mod package_store;
mod scheduling_store;
mod extraction_store;
mod mirror_store;
mod stream_store;
pub use stream_store::StreamChoice;
mod mirror_probe;
pub use mirror_probe::probe_mirror;
#[cfg(test)]
mod upgrade_tests;
#[cfg(test)]
pub(crate) mod test_server;
#[cfg(test)]
mod engine_tests;
#[cfg(test)]
mod stream_tests;
mod rate_limiter;
mod connection_limiter;
mod site_client;
mod segment_worker;
mod download_task;
pub use download_task::same_origin;
mod manager;

pub use persistence::*;
pub use rate_limiter::*;
pub use site_client::{normalize_rules, SiteClient};
pub use connection_limiter::{host_key, ConnectionLimiter, ConnectionPermit};
pub use segment_worker::*;
pub use download_task::*;
pub use manager::*;
