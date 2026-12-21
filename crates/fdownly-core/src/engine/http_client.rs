//! The HTTP client every download uses, with the proxy from the settings.

use crate::error::FDownlyError;
use crate::export::strip_proxy_login;
use crate::network::Route;
use super::site_client::{SiteClient, SiteRequest};
use fdownly_types::{ProxySettings, Settings};
use reqwest::{redirect, Client, NoProxy, Proxy};
use std::sync::{Arc, RwLock};
use std::time::Duration;

fn invalid(address: &str, why: &str) -> FDownlyError {
    // Never the sign-in: this text is shown and logged.
    FDownlyError::InvalidOperation(format!("The proxy address \"{}\" {why}", strip_proxy_login(address)))
}

/// `proxy.test:8080` means `http://proxy.test:8080`.
fn proxy_url(address: &str) -> Result<String, FDownlyError> {
    let full = if address.contains("://") { address.to_string() } else { format!("http://{address}") };
    let url = url::Url::parse(&full).map_err(|_| invalid(address, "is not valid"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid(address, "is not supported: only HTTP proxies are"));
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(invalid(address, "is not valid"));
    }
    Ok(full)
}

/// Hosts that skip the proxy. `*.example.com` is written `.example.com` here.
fn bypass(list: &str) -> Option<NoProxy> {
    let list: Vec<&str> = list
        .split([',', ';', ' '])
        .map(|host| host.strip_prefix("*").filter(|rest| rest.starts_with('.')).unwrap_or(host))
        .filter(|host| !host.is_empty())
        .collect();
    NoProxy::from_string(&list.join(","))
}

/// Build the client. Manual mode uses exactly the proxies given: a kind of
/// link without one connects directly, and the system proxy is not used.
pub(super) fn build_client(
    route: &Route,
    proxy: &ProxySettings,
    user_agent: Option<&str>,
    redirects: Option<redirect::Policy>,
) -> Result<Client, FDownlyError> {
    let mut builder = route.bind(Client::builder())?
        .user_agent(user_agent.unwrap_or(crate::USER_AGENT))
        .connect_timeout(Duration::from_secs(30))
        // Idle time, not total time: a large or speed-limited segment may
        // rightly take much longer than any fixed total.
        .read_timeout(Duration::from_secs(60));
    if let Some(policy) = redirects {
        builder = builder.redirect(policy);
    }

    match proxy.mode.as_str() {
        "none" => builder = builder.no_proxy(),
        "manual" => {
            builder = builder.no_proxy();
            let kinds: [(&Option<String>, fn(String) -> reqwest::Result<Proxy>); 2] =
                [(&proxy.http_proxy, Proxy::http), (&proxy.https_proxy, Proxy::https)];
            for (address, for_kind) in kinds {
                let Some(address) = address.as_deref().map(str::trim).filter(|a| !a.is_empty()) else {
                    continue;
                };
                let mut p = for_kind(proxy_url(address)?).map_err(|_| invalid(address, "is not valid"))?;
                if let Some(user) = proxy.username.as_deref().filter(|u| !u.is_empty()) {
                    p = p.basic_auth(user, proxy.password.as_deref().unwrap_or_default());
                }
                builder = builder.proxy(p.no_proxy(bypass(proxy.no_proxy.as_deref().unwrap_or_default())));
            }
        }
        // "system": reqwest's default, the system's or the environment's proxy.
        _ => {}
    }

    builder.build().map_err(|e| FDownlyError::Unknown(e.to_string()))
}

/// How long to wait for the answer to a HEAD request.
const HEAD_TIMEOUT: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 5 });

/// Send a HEAD request. `None` when the server was reached but did not answer:
/// some ignore HEAD or hang up on it, while a GET works.
pub(crate) async fn send_head(request: SiteRequest) -> Result<Option<reqwest::Response>, FDownlyError> {
    match tokio::time::timeout(HEAD_TIMEOUT, request.send()).await {
        Ok(Ok(response)) => Ok(Some(response)),
        Ok(Err(e)) if e.is_connect() || e.is_builder() => Err(e.into()),
        Ok(Err(e)) => {
            tracing::info!("HEAD failed ({e}); trying GET");
            Ok(None)
        }
        Err(_) => {
            tracing::info!("No answer to HEAD; trying GET");
            Ok(None)
        }
    }
}

/// The answer is a web page to show, such as a sign-in form, not a file.
pub(crate) fn is_web_page(headers: &reqwest::header::HeaderMap) -> bool {
    let html = headers.get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).is_some_and(|t| {
        let t = t.trim_start().to_ascii_lowercase();
        t.starts_with("text/html") || t.starts_with("application/xhtml+xml")
    });
    // Not decoded: names may hold bytes that are not ASCII.
    let attachment = headers.contains_key(reqwest::header::CONTENT_DISPOSITION);
    html && !attachment
}

/// The `Referer` a browser sends by default: the whole address within a site,
/// only the origin to another one, nothing from https to http.
pub fn referrer_for(url: &str, referrer: &str) -> Option<String> {
    let target = url::Url::parse(url).ok()?;
    let mut from = url::Url::parse(referrer).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
    if from.scheme() == "https" && target.scheme() != "https" {
        return None;
    }
    if from.origin() != target.origin() {
        return Some(format!("{}/", from.origin().ascii_serialization()));
    }
    from.set_fragment(None);
    let _ = from.set_username("");
    let _ = from.set_password(None);
    Some(from.to_string())
}

/// The client in use, replaced when the proxy, a site rule or the network
/// adapter changes. Downloads that are running keep the one they started with.
#[derive(Clone)]
pub struct HttpClient(Arc<RwLock<(Route, Result<SiteClient, String>)>>);

fn reason(e: FDownlyError) -> String {
    tracing::warn!("Downloads cannot connect: {e}");
    match e {
        FDownlyError::InvalidOperation(why) => why,
        e => e.to_string(),
    }
}

impl HttpClient {
    /// With an unusable proxy or site rule, or without the chosen adapter, every
    /// request fails with the reason: connecting directly would show the user's
    /// address to the sites behind its back.
    pub fn new(settings: &Settings) -> Self {
        let route = Route::find(settings.network_adapter.as_deref());
        let client = SiteClient::new(settings, &route).map_err(reason);
        Self(Arc::new(RwLock::new((route, client))))
    }

    pub fn get(&self) -> Result<SiteClient, FDownlyError> {
        self.0.read().unwrap().1.clone().map_err(FDownlyError::InvalidOperation)
    }

    pub fn route(&self) -> Route {
        self.0.read().unwrap().0.clone()
    }

    pub fn replace(&self, route: Route, client: Result<SiteClient, FDownlyError>) {
        *self.0.write().unwrap() = (route, client.map_err(reason));
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_server::{pattern, ServerConfig, TestServer};
    use crate::{secrets::MemoryStore, FDownlyCore};
    use fdownly_types::{DownloadStatus, ProxySettings};
    use std::sync::Arc;
    use std::time::Duration;
    use uuid::Uuid;

    fn manual(address: &str) -> ProxySettings {
        ProxySettings { mode: "manual".into(), http_proxy: Some(address.into()), ..Default::default() }
    }

    async fn core() -> (FDownlyCore, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("fdownly-proxy-{}", Uuid::new_v4()));
        (FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new())).await.unwrap(), dir)
    }

    async fn set_proxy(core: &FDownlyCore, proxy: ProxySettings) {
        let mut s = core.get_settings().await;
        s.proxy = proxy;
        s.max_retries = 0;
        core.update_settings(s).await.unwrap();
    }

    async fn download(core: &FDownlyCore, url: &str, dir: &std::path::Path) -> DownloadStatus {
        let d = core.add_download(url, dir.join("out"), Uuid::nil(), None, None, false).await.unwrap();
        core.resume_download(d.id).await.unwrap();
        loop {
            let status = core.get_download(d.id).await.unwrap().status;
            if matches!(status, DownloadStatus::Completed | DownloadStatus::Failed) {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The names under `.test` do not exist: only the proxy can answer.
    #[tokio::test]
    async fn downloads_go_through_the_proxy_as_soon_as_it_is_set() {
        let proxy = TestServer::start(ServerConfig::new(pattern(50_000))).await;
        let address = proxy.url.trim_end_matches("/file.bin").to_string();
        let (core, dir) = core().await;

        let mut with_login = manual(address.trim_start_matches("http://"));
        with_login.username = Some("me".into());
        with_login.password = Some("pw".into());
        set_proxy(&core, with_login).await;
        assert_eq!(download(&core, "http://files.test/a.bin", &dir).await, DownloadStatus::Completed);
        let seen = proxy.requests();
        assert!(seen.iter().all(|r| r.host == "files.test"), "{seen:?}");
        assert!(seen.iter().all(|r| r.proxy_authorization.as_deref() == Some("Basic bWU6cHc=")), "{seen:?}");

        set_proxy(&core, manual(&address)).await;
        assert_eq!(download(&core, "http://files.test/b.bin", &dir).await, DownloadStatus::Completed);
        assert_eq!(proxy.requests().last().unwrap().proxy_authorization, None);

        // Link checks and streaming video use it too.
        assert!(core.probe_links(vec!["http://files.test/c.bin".into()]).await[0].error.is_none());
        let before = proxy.requests().len();
        let _ = core.add_download("http://video.test/v.m3u8", dir.join("out"), Uuid::nil(), None, None, false).await;
        assert!(proxy.requests()[before..].iter().any(|r| r.host == "video.test"));

        set_proxy(&core, ProxySettings { mode: "none".into(), ..manual(&address) }).await;
        assert!(core.probe_links(vec!["http://files.test/c.bin".into()]).await[0].error.is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_saved_proxy_is_used_after_a_restart() {
        let proxy = TestServer::start(ServerConfig::new(pattern(50_000))).await;
        let (first, dir) = core().await;
        set_proxy(&first, manual(proxy.url.trim_end_matches("/file.bin"))).await;
        drop(first);
        let core = FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new())).await.unwrap();
        assert_eq!(download(&core, "http://files.test/a.bin", &dir).await, DownloadStatus::Completed);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn listed_hosts_skip_the_proxy() {
        let proxy = TestServer::start(ServerConfig::new(pattern(50_000))).await;
        let site = TestServer::start(ServerConfig::new(pattern(50_000))).await;
        let (core, dir) = core().await;
        let mut p = manual(proxy.url.trim_end_matches("/file.bin"));
        p.no_proxy = Some("localhost, 127.0.0.1, *.direct.test".into());
        set_proxy(&core, p).await;
        assert_eq!(download(&core, &site.url, &dir).await, DownloadStatus::Completed);
        assert!(core.probe_links(vec!["http://a.direct.test/x.bin".into()]).await[0].error.is_some());
        assert!(proxy.requests().is_empty() && !site.requests().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn an_unusable_proxy_is_refused_and_never_bypassed() {
        let site = TestServer::start(ServerConfig::new(pattern(50_000))).await;
        let (first, dir) = core().await;
        for bad in ["socks5://me:s3cret@proxy.test:1080", "http://me:s3cret@", "http://me:s3cret@bad host"] {
            let mut s = first.get_settings().await;
            s.proxy = manual(bad);
            let error = first.update_settings(s).await.unwrap_err().to_string();
            assert!(error.contains("proxy") && !error.contains("s3cret"), "{error}");
            assert_ne!(first.get_settings().await.proxy.mode, "manual", "not saved");
        }

        // Saved by a version that did not check it: the app still starts.
        let mut s = first.get_settings().await;
        s.proxy = manual("socks5://proxy.test:1080");
        first.download_manager.db().save_settings(&s).await.unwrap();
        drop(first);
        let core = FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new())).await.unwrap();
        let info = core.probe_links(vec![site.url.clone()]).await;
        assert!(info[0].error.as_deref().unwrap().contains("socks5://proxy.test:1080"));
        // Other settings can still be changed.
        let mut s = core.get_settings().await;
        s.dev_mode = !s.dev_mode;
        core.update_settings(s).await.unwrap();
        assert!(site.requests().is_empty());
        set_proxy(&core, ProxySettings::default()).await;
        assert!(core.probe_links(vec![site.url.clone()]).await[0].error.is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
