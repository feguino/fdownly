//! The HTTP client with the user's site rules (Settings ▸ Site rules).
//!
//! A rule applies to its site, and to the servers that a download from the
//! site is redirected to ([`SiteClient::for_site`]). Its headers can hold a
//! key, so only the site itself gets them: at a redirect that leaves it, the
//! request goes on without them.

use super::http_client::build_client;
use crate::error::FDownlyError;
use fdownly_types::{site_matches, site_specificity, SiteCredential, SiteRule};
use reqwest::header::{self, HeaderMap, HeaderName, HeaderValue};
use reqwest::{redirect, Client, Request, RequestBuilder, Response};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

/// Most connections a rule can ask for.
pub const MAX_CONNECTIONS: u32 = 64;

/// Headers the downloads depend on; changing them breaks the file.
const RESERVED: [HeaderName; 13] = [
    header::HOST,
    header::RANGE,
    header::IF_RANGE,
    header::ACCEPT_ENCODING,
    header::CONTENT_LENGTH,
    header::TRANSFER_ENCODING,
    header::CONNECTION,
    header::UPGRADE,
    header::TE,
    header::TRAILER,
    header::EXPECT,
    header::PROXY_AUTHORIZATION,
    // Has a field of its own.
    header::USER_AGENT,
];

struct Rule {
    site: String,
    client: Client,
    /// Sends the headers; stops where a redirect leaves the site.
    on_site: Option<(Client, HeaderMap)>,
    connections: Option<u32>,
}

#[derive(Clone)]
pub struct SiteClient {
    base: Client,
    /// The most specific first.
    rules: Arc<Vec<Rule>>,
    /// The rule of the site a download is from, for the servers it leads to.
    from: Option<usize>,
    route: crate::network::Route,
}

impl From<Client> for SiteClient {
    fn from(base: Client) -> Self {
        Self { base, rules: Default::default(), from: None, route: Default::default() }
    }
}

/// Whether a request with the site's headers may go from `from` to `to`.
fn stays(site: &str, from: &url::Url, to: &url::Url) -> bool {
    site_matches(site, to.as_str()) && !(from.scheme() == "https" && to.scheme() != "https")
}

fn headers_of(rule: &SiteRule) -> Result<HeaderMap, FDownlyError> {
    // The value is never in the text: it can be a key.
    let bad = |name: &str, why: &str| {
        FDownlyError::InvalidOperation(format!("The header \"{name}\" in the rule for {} {why}", rule.site))
    };
    let mut headers = HeaderMap::new();
    for h in &rule.headers {
        let (name, value) = (h.name.trim(), h.value.trim());
        let parsed = HeaderName::from_bytes(name.as_bytes()).map_err(|_| bad(name, "is not a valid name"))?;
        if RESERVED.contains(&parsed) {
            return Err(bad(name, "cannot be changed"));
        }
        let mut value = HeaderValue::from_str(value).map_err(|_| bad(name, "has a value that cannot be sent"))?;
        value.set_sensitive(true);
        headers.append(parsed, value);
    }
    Ok(headers)
}

/// The rules as they are saved: site names in one form, empty fields gone.
pub fn normalize_rules(rules: &mut [SiteRule]) -> Result<(), FDownlyError> {
    let mut seen = HashSet::new();
    for rule in rules {
        rule.site = SiteCredential::normalize_domain(&rule.site)
            .ok_or_else(|| FDownlyError::InvalidOperation(format!("\"{}\" is not a site name", rule.site)))?;
        if !seen.insert(rule.site.clone()) {
            return Err(FDownlyError::InvalidOperation(format!("There are two rules for {}", rule.site)));
        }
        rule.user_agent = rule.user_agent.take().map(|a| a.trim().to_string()).filter(|a| !a.is_empty());
        rule.headers.retain(|h| !h.name.trim().is_empty() || !h.value.trim().is_empty());
        rule.connections = rule.connections.filter(|n| *n > 0).map(|n| n.min(MAX_CONNECTIONS));
    }
    Ok(())
}

impl SiteClient {
    /// Every rule is checked, also those switched off.
    pub fn new(settings: &fdownly_types::Settings, route: &crate::network::Route) -> Result<Self, FDownlyError> {
        let base = build_client(route, &settings.proxy, None, None)?;
        let mut rules = Vec::new();
        for rule in &settings.site_rules {
            let agent = rule.user_agent.as_deref();
            if agent.is_some_and(|a| HeaderValue::from_str(a).is_err()) {
                return Err(FDownlyError::InvalidOperation(format!(
                    "The User-Agent in the rule for {} cannot be sent",
                    rule.site
                )));
            }
            let proxy = rule.proxy.as_ref().unwrap_or(&settings.proxy);
            if rule.proxy.as_ref().is_some_and(|p| {
                p.mode == "manual" && p.http_proxy.as_deref().unwrap_or_default().trim().is_empty()
            }) {
                return Err(FDownlyError::InvalidOperation(format!("The rule for {} needs a proxy address", rule.site)));
            }
            let client = if agent.is_none() && rule.proxy.is_none() {
                base.clone()
            } else {
                build_client(route, proxy, agent, None)?
            };
            let headers = headers_of(rule)?;
            let on_site = if headers.is_empty() {
                None
            } else {
                let site = rule.site.clone();
                let policy = redirect::Policy::custom(move |attempt| {
                    if attempt.previous().len() >= 10 {
                        attempt.error("too many redirects")
                    } else if attempt.previous().last().is_some_and(|from| !stays(&site, from, attempt.url())) {
                        attempt.stop()
                    } else {
                        attempt.follow()
                    }
                });
                Some((build_client(route, proxy, agent, Some(policy))?, headers))
            };
            if rule.enabled {
                rules.push(Rule { site: rule.site.clone(), client, on_site, connections: rule.connections });
            }
        }
        rules.sort_by_key(|r| std::cmp::Reverse(site_specificity(&r.site)));
        Ok(Self { base, rules: Arc::new(rules), from: None, route: route.clone() })
    }

    /// For what connects without this client.
    pub(crate) fn route(&self) -> &crate::network::Route {
        &self.route
    }

    fn rule_of(&self, url: &str) -> Option<usize> {
        self.rules.iter().position(|r| site_matches(&r.site, url))
    }

    /// The client for one download: where `url` leads, its rule applies too.
    pub fn for_site(&self, url: &str) -> Self {
        Self { from: self.rule_of(url), ..self.clone() }
    }

    fn rule_for(&self, url: &str) -> Option<(&Rule, bool)> {
        match self.rule_of(url) {
            Some(i) => Some((&self.rules[i], true)),
            None => self.from.map(|i| (&self.rules[i], false)),
        }
    }

    /// The client for a site, with its User-Agent and proxy only.
    pub fn plain(&self, url: &str) -> Client {
        self.rule_for(url).map_or(&self.base, |(rule, _)| &rule.client).clone()
    }

    /// Most connections to open to this server, when a rule says so.
    pub fn connections(&self, url: &str) -> Option<u32> {
        self.rule_for(url)?.0.connections
    }

    fn request(&self, method: reqwest::Method, url: &str) -> SiteRequest {
        let off_site = self.plain(url);
        match self.rule_for(url) {
            Some((Rule { on_site: Some((client, headers)), .. }, true)) => {
                SiteRequest { request: client.request(method, url), on_site: Some((off_site, headers.clone())) }
            }
            _ => SiteRequest { request: off_site.request(method, url), on_site: None },
        }
    }

    pub fn get(&self, url: &str) -> SiteRequest {
        self.request(reqwest::Method::GET, url)
    }

    pub fn head(&self, url: &str) -> SiteRequest {
        self.request(reqwest::Method::HEAD, url)
    }
}

/// A request being built, as [`RequestBuilder`].
pub struct SiteRequest {
    request: RequestBuilder,
    /// The rule's headers, and the client to go on with after leaving the site.
    on_site: Option<(Client, HeaderMap)>,
}

impl SiteRequest {
    pub fn header<K, V>(mut self, name: K, value: V) -> Self
    where
        HeaderName: TryFrom<K>,
        <HeaderName as TryFrom<K>>::Error: Into<http::Error>,
        HeaderValue: TryFrom<V>,
        <HeaderValue as TryFrom<V>>::Error: Into<http::Error>,
    {
        self.request = self.request.header(name, value);
        self
    }

    pub fn basic_auth(mut self, user: &str, password: Option<&str>) -> Self {
        self.request = self.request.basic_auth(user, password);
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.request = self.request.timeout(timeout);
        self
    }

    pub fn try_clone(&self) -> Option<Self> {
        Some(Self { request: self.request.try_clone()?, on_site: self.on_site.clone() })
    }

    pub async fn send(self) -> reqwest::Result<Response> {
        let Some((off_site, headers)) = self.on_site else { return self.request.send().await };
        let (client, request) = self.request.build_split();
        let mut request = request?;
        let next = request.try_clone();
        // The rule wins over a cookie or sign-in from elsewhere.
        request.headers_mut().extend(headers);
        let response = client.execute(request).await?;
        match (left_for(&response), next) {
            (Some(target), Some(next)) => off_site.execute(without_login(next, target)).await,
            _ => Ok(response),
        }
    }
}

/// Where a redirect that was not followed points to.
fn left_for(response: &Response) -> Option<url::Url> {
    if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let target = response.headers().get(header::LOCATION)?.to_str().ok()?;
    response.url().join(target).ok().filter(|u| matches!(u.scheme(), "http" | "https"))
}

/// Cookies and logins stay with the site, as reqwest does on a redirect.
fn without_login(mut request: Request, target: url::Url) -> Request {
    *request.url_mut() = target;
    request.headers_mut().remove(header::COOKIE);
    request.headers_mut().remove(header::AUTHORIZATION);
    request
}

#[cfg(test)]
mod tests {
    use super::super::test_server::{pattern, ServerConfig, TestServer};
    use crate::{secrets::MemoryStore, FDownlyCore};
    use fdownly_types::{ConnectionLimits, DownloadStatus, ProxySettings, SiteHeader, SiteRule};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;
    use uuid::Uuid;

    fn rule(site: &str) -> SiteRule {
        SiteRule { site: site.into(), enabled: true, user_agent: None, headers: vec![], connections: None, proxy: None }
    }

    fn key(name: &str, value: &str) -> Vec<SiteHeader> {
        vec![SiteHeader { name: name.into(), value: value.into() }]
    }

    fn proxied(address: &str) -> Option<ProxySettings> {
        Some(ProxySettings { mode: "manual".into(), http_proxy: Some(address.into()), ..Default::default() })
    }

    async fn core() -> (FDownlyCore, PathBuf) {
        let dir = std::env::temp_dir().join(format!("fdownly-rules-{}", Uuid::new_v4()));
        (FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new())).await.unwrap(), dir)
    }

    async fn save(core: &FDownlyCore, rules: Vec<SiteRule>) -> Result<(), String> {
        let mut s = core.get_settings().await;
        s.site_rules = rules;
        s.max_retries = 0;
        core.update_settings(s).await.map_err(|e| e.to_string())
    }

    async fn download(core: &FDownlyCore, url: &str, dir: &Path) -> Uuid {
        let d = core.add_download(url, dir.join("out"), Uuid::nil(), None, None, false).await.unwrap();
        core.resume_download(d.id).await.unwrap();
        loop {
            let d = core.get_download(d.id).await.unwrap();
            match d.status {
                DownloadStatus::Completed => return d.id,
                DownloadStatus::Failed => panic!("{:?}", d.error),
                _ => tokio::time::sleep(Duration::from_millis(20)).await,
            }
        }
    }

    #[tokio::test]
    async fn headers_stay_with_the_site_and_the_rest_follows_a_redirect() {
        let cdn = TestServer::start(ServerConfig::new(pattern(50_000))).await;
        let mut config = ServerConfig::new(vec![]);
        // Another host name for the same machine.
        config.redirect = Some(cdn.url.replace("127.0.0.1", "localhost"));
        let site = TestServer::start(config).await;
        let (core, dir) = core().await;
        let mut r = rule("127.0.0.1");
        r.user_agent = Some("Mine/1.0".into());
        r.headers = key("X-Key", "s3cret");
        save(&core, vec![r]).await.unwrap();
        download(&core, &site.url, &dir).await;

        let seen = site.requests();
        assert!(!seen.is_empty() && seen.iter().all(|r| r.x_key.as_deref() == Some("s3cret")), "{seen:?}");
        let there = cdn.requests();
        assert!(there.iter().any(|r| r.method == "GET") && there.iter().all(|r| r.x_key.is_none()), "{there:?}");
        assert!(seen.iter().chain(&there).all(|r| r.user_agent.as_deref() == Some("Mine/1.0")), "{there:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn a_site_can_have_its_own_proxy() {
        let proxy = TestServer::start(ServerConfig::new(pattern(50_000))).await;
        let direct = TestServer::start(ServerConfig::new(pattern(50_000))).await;
        let (core, dir) = core().await;
        let mut any = rule("*.files.test");
        any.proxy = proxied(proxy.url.trim_end_matches("/file.bin"));
        // The exact host wins over the wildcard.
        let mut exact = rule("dead.files.test");
        exact.proxy = Some(ProxySettings { mode: "none".into(), ..Default::default() });
        save(&core, vec![any, exact]).await.unwrap();
        download(&core, "http://a.files.test/a.bin", &dir).await;
        download(&core, &direct.url, &dir).await;
        assert!(core.probe_links(vec!["http://dead.files.test/x".into()]).await[0].error.is_some());
        assert!(proxy.requests().iter().all(|r| r.host == "a.files.test"));
        assert!(!direct.requests().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn connections_replace_the_general_number_and_cap() {
        let mut config = ServerConfig::new(pattern(3 * 1024 * 1024));
        config.chunk_delay_ms = 2;
        let server = TestServer::start(config).await;
        let (core, dir) = core().await;
        let mut s = core.get_settings().await;
        s.connection_limits = ConnectionLimits { max_total: 32, max_per_host: 2 };
        core.update_settings(s).await.unwrap();
        let mut r = rule("127.0.0.1");
        r.connections = Some(6);
        save(&core, vec![r.clone()]).await.unwrap();
        let id = download(&core, &server.url, &dir).await;
        assert_eq!(core.get_download(id).await.unwrap().segments.len(), 6);
        assert_eq!(server.peak_connections.lock().unwrap().1, 6);

        // Switched off, the general settings count again.
        *server.peak_connections.lock().unwrap() = (0, 0);
        r.enabled = false;
        save(&core, vec![r]).await.unwrap();
        download(&core, &server.url, &dir).await;
        assert!(server.peak_connections.lock().unwrap().1 <= 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn unusable_rules_are_refused_without_showing_values() {
        let (core, dir) = core().await;
        let mut cases = vec![vec![rule("")], vec![rule("a.test"), rule("https://A.test/x")]];
        for (name, value) in [("Range", "bytes=0-1"), ("Host", "x"), ("bad name", "s3cret"), ("X-Key", "s3cret\nEvil: 1")] {
            let mut r = rule("a.test");
            r.headers = key(name, value);
            cases.push(vec![r]);
        }
        for proxy in ["", "socks5://me:s3cret@proxy.test:1"] {
            let mut r = rule("a.test");
            r.proxy = proxied(proxy);
            cases.push(vec![r]);
        }
        for rules in cases {
            let error = save(&core, rules.clone()).await.expect_err(&format!("{rules:?}"));
            assert!(!error.contains("s3cret"), "{error}");
        }
        assert!(core.get_settings().await.site_rules.is_empty());
        save(&core, vec![rule("https://A.test/x")]).await.unwrap();
        assert_eq!(core.get_settings().await.site_rules[0].site, "a.test");
        assert_eq!(core.download_manager.db().load_settings().await.unwrap().site_rules.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn exports_leave_out_header_values_and_imports_keep_them() {
        let (core, dir) = core().await;
        let mut r = rule("a.test");
        r.headers = key("X-Key", "s3cret");
        r.proxy = proxied("http://me:s3cret@proxy.test:80");
        save(&core, vec![r.clone()]).await.unwrap();
        let json = core.export_data().await.unwrap();
        assert!(json.contains("a.test") && !json.contains("s3cret"), "{json}");
        core.import_data(&json, false).await.unwrap();
        assert_eq!(core.get_settings().await.site_rules, vec![r]);
        // A file from before there were rules does not remove them.
        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old["settings"].as_object_mut().unwrap().remove("site_rules");
        core.import_data(&old.to_string(), false).await.unwrap();
        assert_eq!(core.get_settings().await.site_rules.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
