//! What Settings → Browser integration shows (issue #20): whether the local
//! server listens, and when a paired extension last talked to it, with which
//! browser and extension version. Nothing here is secret: no token, no URL.

use chrono::{DateTime, Utc};
use std::sync::{Mutex, MutexGuard};
use serde::Serialize;

/// Version of the app ↔ extension protocol. 2 = pairing token (Phase A).
/// The extension sends it as `X-DLMan-Protocol`.
pub const PROTOCOL_VERSION: u32 = 2;
pub const EXTENSION_VERSION_HEADER: &str = "x-dlman-extension";
pub const PROTOCOL_HEADER: &str = "x-dlman-protocol";

#[derive(Debug, Clone, Default)]
struct Contact {
    at: Option<DateTime<Utc>>,
    browser: Option<String>,
    extension_version: Option<String>,
    protocol: Option<u32>,
}

#[derive(Debug, Default)]
struct Inner {
    listening_port: Option<u16>,
    error: Option<String>,
    contact: Contact,
    ws_clients: usize,
}

#[derive(Debug, Default)]
pub struct IntegrationMonitor {
    inner: Mutex<Inner>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationStatus {
    /// The port the server listens on, if it does.
    pub listening_port: Option<u16>,
    /// Why it does not (e.g. the port is in use).
    pub error: Option<String>,
    pub paired: bool,
    pub last_seen: Option<DateTime<Utc>>,
    pub browser: Option<String>,
    pub extension_version: Option<String>,
    pub extension_protocol: Option<u32>,
    pub protocol: u32,
    pub app_version: String,
    /// Open live-update connections from extensions.
    pub ws_clients: usize,
}

impl IntegrationMonitor {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn listening(&self, port: u16) {
        let mut i = self.lock();
        i.listening_port = Some(port);
        i.error = None;
    }

    pub fn failed(&self, error: String) {
        let mut i = self.lock();
        i.listening_port = None;
        i.error = Some(error);
    }

    /// An authenticated request from a paired extension. WebSocket upgrades
    /// cannot carry the version headers, so missing ones keep the last values.
    pub fn contact(&self, user_agent: Option<&str>, extension_version: Option<&str>, protocol: Option<&str>) {
        let mut i = self.lock();
        let c = &mut i.contact;
        c.at = Some(Utc::now());
        if let Some(b) = user_agent.and_then(browser_name) {
            c.browser = Some(b);
        }
        if let Some(v) = extension_version.map(clean_version).filter(|v| !v.is_empty()) {
            c.extension_version = Some(v);
        }
        if let Some(p) = protocol.and_then(|p| p.trim().parse().ok()) {
            c.protocol = Some(p);
        }
    }

    /// Forget the last contact (after the pairing is revoked).
    pub fn reset_contact(&self) {
        self.lock().contact = Contact::default();
    }

    pub fn ws_opened(&self) {
        self.lock().ws_clients += 1;
    }

    pub fn ws_closed(&self) {
        let mut i = self.lock();
        i.ws_clients = i.ws_clients.saturating_sub(1);
    }

    pub fn status(&self, paired: bool) -> IntegrationStatus {
        let i = self.lock();
        IntegrationStatus {
            listening_port: i.listening_port,
            error: i.error.clone(),
            paired,
            last_seen: i.contact.at,
            browser: i.contact.browser.clone(),
            extension_version: i.contact.extension_version.clone(),
            extension_protocol: i.contact.protocol,
            protocol: PROTOCOL_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            ws_clients: i.ws_clients,
        }
    }
}

/// Counts an open WebSocket while it lives.
pub struct WsClient<'a>(&'a IntegrationMonitor);

impl<'a> WsClient<'a> {
    pub fn new(monitor: &'a IntegrationMonitor) -> Self {
        monitor.ws_opened();
        Self(monitor)
    }
}

impl Drop for WsClient<'_> {
    fn drop(&mut self) {
        self.0.ws_closed();
    }
}

fn clean_version(v: &str) -> String {
    v.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+')).take(32).collect()
}

/// "Edge 131", "Firefox 133", … from a User-Agent. Brave and some others
/// look exactly like Chrome, so Chrome is reported as "Chrome (Chromium)".
pub fn browser_name(ua: &str) -> Option<String> {
    let major = |token: &str| -> Option<String> {
        let rest = &ua[ua.find(token)? + token.len()..];
        let v: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        Some(v).filter(|v| !v.is_empty())
    };
    let named = |name: &str, token: &str| major(token).map(|v| format!("{name} {v}")).or_else(|| Some(name.to_string()));
    if ua.contains("Firefox/") {
        named("Firefox", "Firefox/")
    } else if ua.contains("Edg/") {
        named("Edge", "Edg/")
    } else if ua.contains("OPR/") {
        named("Opera", "OPR/")
    } else if ua.contains("Vivaldi/") {
        named("Vivaldi", "Vivaldi/")
    } else if ua.contains("Chrome/") {
        major("Chrome/").map(|v| format!("Chrome {v} (Chromium)"))
    } else if ua.contains("Safari/") {
        Some("Safari".into())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsers_are_named() {
        let chrome = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
        assert_eq!(browser_name(chrome).as_deref(), Some("Chrome 131 (Chromium)"));
        assert_eq!(browser_name(&format!("{chrome} Edg/131.0.2903.70")).as_deref(), Some("Edge 131"));
        assert_eq!(browser_name(&format!("{chrome} OPR/115.0.0.0")).as_deref(), Some("Opera 115"));
        assert_eq!(
            browser_name("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:133.0) Gecko/20100101 Firefox/133.0").as_deref(),
            Some("Firefox 133")
        );
        assert_eq!(browser_name("curl/8.0"), None);
    }

    #[test]
    fn contact_and_clients_are_tracked() {
        let m = IntegrationMonitor::default();
        assert!(m.status(false).last_seen.is_none());
        m.listening(7899);
        m.contact(Some("Firefox/133.0"), Some("1.11.0<script>"), Some("2"));
        let s = m.status(true);
        assert_eq!(s.listening_port, Some(7899));
        assert_eq!(s.extension_version.as_deref(), Some("1.11.0script"));
        assert_eq!(s.extension_protocol, Some(2));
        m.contact(Some("Firefox/133.0"), None, None); // a WebSocket upgrade
        assert_eq!(m.status(true).extension_version.as_deref(), Some("1.11.0script"));
        {
            let _a = WsClient::new(&m);
            let _b = WsClient::new(&m);
            assert_eq!(m.status(true).ws_clients, 2);
        }
        assert_eq!(m.status(true).ws_clients, 0);
        m.failed("port in use".into());
        assert_eq!(m.status(true).listening_port, None);
        m.reset_contact();
        assert!(m.status(true).browser.is_none());
    }
}
