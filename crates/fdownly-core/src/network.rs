//! Downloads through one network adapter only (Settings > Proxy > Network
//! adapter), for people whose downloads must not leave a VPN.
//!
//! Every connection a download makes is bound to the adapter. When it goes
//! away nothing falls back to another one: downloads pause, torrents that
//! only share stop, and both go on once it is back.

use crate::engine::SiteClient;
use crate::slots::Block;
use crate::{FDownlyCore, FDownlyError};
use fdownly_types::NetworkAdapter;
use network_interface::{NetworkInterface, NetworkInterfaceConfig};
use std::net::IpAddr;
use std::time::Duration;

const CHECK_EVERY: Duration = Duration::from_secs(2);

/// How connections leave this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Route {
    /// As the system picks.
    #[default]
    Any,
    Via(Adapter),
    /// The chosen adapter is not there: nothing may connect.
    Missing(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adapter {
    pub name: String,
    pub ip: IpAddr,
}

/// An address that leads somewhere. Windows gives an adapter without a
/// connection a link-local one.
fn usable(ip: &IpAddr) -> bool {
    match ip {
        // Tests have their servers on this computer.
        ip if ip.is_loopback() => cfg!(test),
        IpAddr::V4(ip) => !ip.is_link_local() && !ip.is_unspecified(),
        IpAddr::V6(ip) => !ip.is_unspecified() && ip.segments()[0] & 0xffc0 != 0xfe80,
    }
}

fn connected() -> Vec<Adapter> {
    let all = NetworkInterface::show().unwrap_or_else(|e| {
        tracing::warn!("Could not list the network adapters: {e}");
        Vec::new()
    });
    let mut found: Vec<Adapter> = Vec::new();
    for nic in all {
        let mut ips: Vec<IpAddr> = nic.addr.iter().map(|a| a.ip()).filter(usable).collect();
        // Most servers and nearly all VPNs have IPv4.
        ips.sort_by_key(IpAddr::is_ipv6);
        let Some(ip) = ips.first().copied() else { continue };
        match found.iter_mut().find(|a| a.name == nic.name) {
            Some(same) if same.ip.is_ipv6() && ip.is_ipv4() => same.ip = ip,
            Some(_) => {}
            None => found.push(Adapter { name: nic.name, ip }),
        }
    }
    found
}

/// The adapters that can be chosen now.
pub fn adapters() -> Vec<NetworkAdapter> {
    let mut list: Vec<_> =
        connected().into_iter().map(|a| NetworkAdapter { name: a.name, address: a.ip.to_string() }).collect();
    list.sort_by_key(|a| a.name.to_lowercase());
    list
}

impl Route {
    pub(crate) fn find(adapter: Option<&str>) -> Self {
        let Some(name) = adapter.filter(|n| !n.is_empty()) else { return Self::Any };
        match connected().into_iter().find(|a| a.name == name) {
            Some(adapter) => Self::Via(adapter),
            None => Self::Missing(name.to_string()),
        }
    }

    /// The adapter to bind to, if one was chosen; an error when it is gone.
    pub(crate) fn adapter(&self) -> Result<Option<&Adapter>, FDownlyError> {
        match self {
            Self::Any => Ok(None),
            Self::Via(adapter) => Ok(Some(adapter)),
            Self::Missing(name) => {
                Err(FDownlyError::InvalidOperation(format!("The network adapter \"{name}\" is not connected")))
            }
        }
    }

    /// Bind what this builder's client connects with.
    pub(crate) fn bind(&self, builder: reqwest::ClientBuilder) -> Result<reqwest::ClientBuilder, FDownlyError> {
        let Some(adapter) = self.adapter()? else { return Ok(builder) };
        // Windows sends from the adapter that has the address. Elsewhere the
        // address alone does not decide it.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        let builder = builder.interface(&adapter.name);
        Ok(builder.local_address(adapter.ip))
    }
}

impl FDownlyCore {
    /// The adapter downloads are waiting for, if it was chosen and is gone.
    pub fn missing_adapter(&self) -> Option<String> {
        match self.download_manager.route() {
            Route::Missing(name) => Some(name),
            _ => None,
        }
    }

    /// Follow the setting and the adapter: called when either may have changed.
    pub(crate) async fn check_adapter(&self) -> Result<(), FDownlyError> {
        let _one = self.adapter_change.lock().await;
        let settings = self.get_settings().await;
        let chosen = settings.network_adapter.clone();
        let route = tokio::task::spawn_blocking(move || Route::find(chosen.as_deref()))
            .await
            .map_err(|e| FDownlyError::Unknown(e.to_string()))?;
        let missing = matches!(route, Route::Missing(_));
        if route == self.download_manager.route() {
            // Again, for a start that was already on its way.
            return if missing { self.set_blocked(Block::Adapter, true).await } else { Ok(()) };
        }
        match &route {
            Route::Any => tracing::info!("Downloads use any network adapter"),
            Route::Via(a) => tracing::info!("Downloads use the network adapter {} only", a.name),
            Route::Missing(name) => tracing::warn!("The network adapter {name} is gone; downloads wait for it"),
        }
        // From here nothing starts, and what runs lets go of its connections.
        self.set_blocked(Block::Adapter, true).await?;
        self.download_manager.set_client(route.clone(), SiteClient::new(&settings, &route));
        self.torrents.set_route(route).await;
        // Media links can be tied to the address that asked for them.
        crate::social::forget_lookups();
        if !missing {
            self.set_blocked(Block::Adapter, false).await?;
            self.resume_seeding_torrents();
        }
        Ok(())
    }

    pub(crate) fn watch_adapter(&self) {
        let core = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(CHECK_EVERY).await;
                if core.settings.read().await.network_adapter.is_none() {
                    continue;
                }
                if let Err(e) = core.check_adapter().await {
                    tracing::warn!("Could not follow the network adapter: {e}");
                }
            }
        });
    }
}

/// librqbit cannot bind its HTTP client for trackers on Windows, only send it
/// through a SOCKS proxy. This is one, open to this process alone, that
/// connects from the adapter. Everything else in librqbit is bound directly.
pub(crate) struct Relay {
    pub url: String,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Relay {
    pub async fn start(from: IpAddr) -> std::io::Result<Self> {
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
        let port = listener.local_addr()?.port();
        let password = uuid::Uuid::new_v4().simple().to_string();
        let url = format!("socks5://fdownly:{password}@127.0.0.1:{port}");
        let task = tokio::spawn(async move {
            // Dropped with this task, and the connections with it.
            let mut open = tokio::task::JoinSet::new();
            loop {
                tokio::select! {
                    accepted = listener.accept() => {
                        let Ok((stream, _)) = accepted else { continue };
                        let password = password.clone();
                        open.spawn(async move {
                            if let Err(e) = relay(stream, from, &password).await {
                                tracing::debug!("Relayed connection ended: {e}");
                            }
                        });
                    }
                    Some(_) = open.join_next() => {}
                }
            }
        });
        Ok(Self { url, task })
    }
}

/// One SOCKS 5 connection (RFC 1928, RFC 1929).
async fn relay(mut client: tokio::net::TcpStream, from: IpAddr, password: &str) -> std::io::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let refuse = |why: &str| Err(std::io::Error::other(why.to_string()));
    const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

    async fn counted(client: &mut tokio::net::TcpStream) -> std::io::Result<Vec<u8>> {
        let mut bytes = vec![0; client.read_u8().await? as usize];
        client.read_exact(&mut bytes).await?;
        Ok(bytes)
    }

    if client.read_u8().await? != 5 || !counted(&mut client).await?.contains(&2) {
        client.write_all(&[5, 0xff]).await?;
        return refuse("no sign-in offered");
    }
    client.write_all(&[5, 2]).await?;
    let _version = client.read_u8().await?;
    let _user = counted(&mut client).await?;
    if counted(&mut client).await? != password.as_bytes() {
        client.write_all(&[1, 1]).await?;
        return refuse("wrong password");
    }
    client.write_all(&[1, 0]).await?;

    let mut request = [0; 4];
    client.read_exact(&mut request).await?;
    let host = match request[3] {
        1 => IpAddr::from(<[u8; 4]>::try_from(read_n(&mut client, 4).await?).unwrap_or_default()).to_string(),
        4 => IpAddr::from(<[u8; 16]>::try_from(read_n(&mut client, 16).await?).unwrap_or_default()).to_string(),
        3 => String::from_utf8_lossy(&counted(&mut client).await?).into_owned(),
        _ => return refuse("unknown address type"),
    };
    let port = client.read_u16().await?;
    let connect = async {
        if request[1] != 1 {
            return refuse("only CONNECT is supported").map(|()| None);
        }
        let mut last = std::io::Error::other("no address on the adapter's kind of network");
        for to in tokio::net::lookup_host((host.as_str(), port)).await? {
            if to.is_ipv4() != from.is_ipv4() {
                continue;
            }
            let socket =
                if to.is_ipv4() { tokio::net::TcpSocket::new_v4()? } else { tokio::net::TcpSocket::new_v6()? };
            socket.bind((from, 0).into())?;
            match socket.connect(to).await {
                Ok(stream) => return Ok(Some(stream)),
                Err(e) => last = e,
            }
        }
        Err(last)
    };
    let connected = tokio::time::timeout(CONNECT_TIMEOUT, connect).await.unwrap_or_else(|_| Err(std::io::ErrorKind::TimedOut.into()));
    let reply = |code| [5, code, 0, 1, 0, 0, 0, 0, 0, 0];
    match connected {
        Ok(Some(mut server)) => {
            client.write_all(&reply(0)).await?;
            tokio::io::copy_bidirectional(&mut client, &mut server).await?;
            Ok(())
        }
        Ok(None) => Ok(()),
        Err(e) => {
            client.write_all(&reply(5)).await?;
            Err(e)
        }
    }
}

async fn read_n(client: &mut tokio::net::TcpStream, n: usize) -> std::io::Result<Vec<u8>> {
    use tokio::io::AsyncReadExt;
    let mut bytes = vec![0; n];
    client.read_exact(&mut bytes).await?;
    Ok(bytes)
}

/// The name of the adapter tests have their servers on.
#[cfg(test)]
pub(crate) fn loopback() -> String {
    connected().into_iter().find(|a| a.ip.is_loopback()).expect("a loopback adapter").name
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_server::{pattern, ServerConfig, TestServer};
    use crate::secrets::MemoryStore;
    use fdownly_types::DownloadStatus;
    use librqbit_dualstack_sockets::{BindDevice, BindOpts, UdpSocket};
    use std::net::SocketAddr;
    use std::sync::Arc;
    use uuid::Uuid;

    /// Connecting a UDP socket picks its route and sends nothing.
    #[tokio::test]
    async fn sockets_leave_through_the_chosen_adapter_or_not_at_all() {
        let out: SocketAddr = "192.0.2.1:9".parse().unwrap();
        for adapter in connected().into_iter().filter(|a| a.ip.is_ipv4()) {
            // As HTTP downloads are bound.
            let by_address = std::net::UdpSocket::bind((adapter.ip, 0)).unwrap();
            if by_address.connect(out).is_ok() {
                assert_eq!(by_address.local_addr().unwrap().ip(), adapter.ip);
            }
            // As torrents are. Linux may want more rights for it.
            let device = BindDevice::new_from_name(&adapter.name).unwrap();
            for (bind, to) in [("0.0.0.0:0", out), ("[::]:0", "[::ffff:192.0.2.1]:9".parse().unwrap())] {
                let opts = BindOpts { device: Some(&device), ..Default::default() };
                let Ok(socket) = UdpSocket::bind_udp(bind.parse().unwrap(), opts) else {
                    if cfg!(windows) {
                        panic!("{adapter:?}");
                    }
                    continue;
                };
                let connected = socket.socket().connect(to).await.is_ok();
                #[cfg(target_os = "linux")]
                {
                    // Linux can select a non-loopback source for a remote destination
                    // even when SO_BINDTODEVICE restricts the socket to lo.
                    let bound = socket.socket().device().unwrap();
                    assert_eq!(bound.as_deref(), Some(adapter.name.as_bytes()));
                    if adapter.ip.is_loopback() {
                        continue;
                    }
                }
                if connected {
                    let used = socket.socket().local_addr().unwrap().ip().to_canonical();
                    let own = NetworkInterface::show().unwrap().into_iter().filter(|n| n.name == adapter.name);
                    assert!(own.flat_map(|n| n.addr).any(|a| a.ip() == used), "{adapter:?} used {used}");
                }
            }
        }
    }

    #[test]
    fn an_unknown_adapter_connects_nowhere() {
        let route = Route::find(Some("No such adapter"));
        assert_eq!(route, Route::Missing("No such adapter".into()));
        assert!(route.bind(reqwest::Client::builder()).is_err());
        assert_eq!(Route::find(None), Route::Any);
        assert_eq!(Route::find(Some("")), Route::Any);
        assert!(!usable(&"169.254.1.1".parse().unwrap()));
        assert!(!usable(&"fe80::1".parse().unwrap()));
    }

    async fn choose(core: &FDownlyCore, adapter: Option<&str>) {
        let mut settings = core.get_settings().await;
        settings.network_adapter = adapter.map(Into::into);
        settings.max_retries = 0;
        core.update_settings(settings).await.unwrap();
    }

    async fn wait(core: &FDownlyCore, id: Uuid, wanted: DownloadStatus) {
        for _ in 0..1000 {
            if core.get_download(id).await.unwrap().status == wanted {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{:?}, not {wanted:?}", core.get_download(id).await.unwrap());
    }

    #[tokio::test]
    async fn downloads_pause_without_the_adapter_and_go_on_with_it() {
        let body = pattern(400_000);
        let mut config = ServerConfig::new(body.clone());
        config.chunk_delay_ms = 20;
        let server = TestServer::start(config).await;
        let dir = std::env::temp_dir().join(format!("fdownly-adapter-{}", Uuid::new_v4()));
        let store = Arc::new(MemoryStore::new());
        let core = FDownlyCore::with_secret_store(dir.clone(), store.clone()).await.unwrap();
        choose(&core, Some(&loopback())).await;
        assert_eq!(core.missing_adapter(), None);

        async fn add(core: &FDownlyCore, url: &str, dir: &std::path::Path) -> Uuid {
            let mut d = fdownly_types::Download::new(url.into(), dir.join("out"), Uuid::nil());
            d.filename = format!("{}.bin", d.id);
            d.status = DownloadStatus::Queued;
            core.download_manager.db().upsert_download(&d).await.unwrap();
            d.id
        }
        let id = add(&core, &server.url, &dir).await;
        core.resume_download(id).await.unwrap();
        wait(&core, id, DownloadStatus::Downloading).await;

        // Gone: what runs pauses, nothing starts, nothing is looked up.
        choose(&core, Some("Unplugged")).await;
        wait(&core, id, DownloadStatus::Paused).await;
        assert_eq!(core.missing_adapter().as_deref(), Some("Unplugged"));
        let other = add(&core, &server.url, &dir).await;
        core.resume_download(other).await.unwrap();
        // The connection policy has nothing against the network: still no.
        core.set_network_blocked(false).await.unwrap();
        let before = server.requests().len();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(core.get_download(other).await.unwrap().status, DownloadStatus::Queued);
        assert_eq!(core.get_download(id).await.unwrap().status, DownloadStatus::Paused);
        assert!(core.download_manager.client().is_err());
        assert_eq!(server.requests().len(), before, "something connected");

        // Started again while it is away: the same.
        drop(core);
        let core = FDownlyCore::with_secret_store(dir.clone(), store).await.unwrap();
        assert_eq!(core.missing_adapter().as_deref(), Some("Unplugged"));
        core.resume_download(id).await.unwrap();
        core.resume_download(other).await.unwrap();
        assert_eq!(core.get_download(id).await.unwrap().status, DownloadStatus::Queued);

        // Back.
        choose(&core, Some(&loopback())).await;
        for id in [id, other] {
            wait(&core, id, DownloadStatus::Completed).await;
            let d = core.get_download(id).await.unwrap();
            assert!(std::fs::read(d.destination.join(&d.filename)).unwrap() == body);
        }
        choose(&core, None).await;
        assert!(core.download_manager.client().is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn the_relay_serves_only_who_knows_its_password() {
        let server = TestServer::start(ServerConfig::new(pattern(5000))).await;
        let relay = Relay::start("127.0.0.1".parse().unwrap()).await.unwrap();
        let through = |url: String| {
            let mut parts = url.trim_start_matches("socks5://").split('@').map(str::to_string);
            let (user, address) = (parts.next().unwrap(), parts.next().unwrap());
            let to: SocketAddr = server.url.split('/').nth(2).unwrap().parse().unwrap();
            async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let password = user.split(':').nth(1).unwrap().to_string();
                let mut s = tokio::net::TcpStream::connect(address).await?;
                s.write_all(&[5, 1, 2]).await?;
                s.read_exact(&mut [0; 2]).await?;
                let mut login = vec![1, 1, b'x', password.len() as u8];
                login.extend(password.as_bytes());
                s.write_all(&login).await?;
                let mut ok = [0; 2];
                s.read_exact(&mut ok).await?;
                if ok[1] != 0 {
                    return Err(std::io::Error::other("refused"));
                }
                let mut request = vec![5, 1, 0, 1, 127, 0, 0, 1];
                request.extend(to.port().to_be_bytes());
                s.write_all(&request).await?;
                let mut reply = [0; 10];
                s.read_exact(&mut reply).await?;
                s.write_all(b"HEAD / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").await?;
                let mut answer = [0; 4];
                s.read_exact(&mut answer).await?;
                Ok(answer)
            }
        };
        assert_eq!(&through(relay.url.clone()).await.unwrap(), b"HTTP");
        let wrong = relay.url.replace("fdownly:", "fdownly:x");
        assert!(through(wrong).await.is_err());
    }
}
