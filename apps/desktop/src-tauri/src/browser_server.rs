//! Browser Extension Integration Server
//!
//! HTTP + WebSocket server for browser extension communication.
//! Runs on localhost:<port> (default 7899).
//!
//! Architecture:
//! - HTTP REST is the PRIMARY transport (always reliable if server is up)
//! - WebSocket is OPTIONAL for real-time progress events only
//! - No deep links, no protocol handlers — just direct HTTP calls
//! - Extension sends URLs → server emits Tauri events → frontend opens dialogs
//!
//! Security: the server is reachable from every web
//! page the user opens, so every request passes [`check_request`]:
//! - `Host` must be this loopback port (blocks DNS rebinding);
//! - an `Origin`, when sent, must be a browser-extension origin (web pages
//!   cannot forge one);
//! - everything except `/ping` and `/pair` needs the pairing token
//!   (`Authorization: Bearer`, or the `dlman.token.*` WebSocket subprotocol,
//!   because browsers cannot set headers on a WebSocket).
//! Responses never include cookies, full URLs or local paths.

use crate::integration::{IntegrationMonitor, WsClient, EXTENSION_VERSION_HEADER, PROTOCOL_HEADER};
use crate::pairing::{Pairing, RedeemError};
use axum::{
    extract::{
        ws::{Message, WebSocket},
        DefaultBodyLimit, Request, State, WebSocketUpgrade,
    },
    http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use chrono::{DateTime, Utc};
use fdownly_core::{referrer_for, FDownlyCore};
use fdownly_types::{
    CoreEvent, Download, DownloadStatus, MediaDownloadRequest, MediaDownloadResponse, MediaProtocol, Queue,
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{broadcast, mpsc, RwLock};
use tower_http::cors::{AllowOrigin, CorsLayer};
use uuid::Uuid;

/// Request bodies above this are refused (413).
pub const MAX_BODY_BYTES: usize = 1024 * 1024;
/// Most URLs one batch request may carry.
pub const MAX_BATCH_URLS: usize = 500;
pub const MAX_URL_LEN: usize = 16 * 1024;
/// The WebSocket subprotocol the server answers with.
pub const WS_PROTOCOL: &str = "dlman.v1";
/// The client offers `dlman.token.<token>` next to [`WS_PROTOCOL`].
pub const WS_TOKEN_PREFIX: &str = "dlman.token.";
const EXTENSION_SCHEMES: &[&str] = &["chrome-extension://", "moz-extension://", "safari-web-extension://"];

// ============================================================================
// Request/Response types
// ============================================================================

/// Request to show the download dialog (single URL)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowDialogRequest {
    pub url: String,
    pub referrer: Option<String>,
    pub filename: Option<String>,
    pub cookies: Option<String>,
}

/// Whether the app gets the file the browser is downloading
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanFetchResponse {
    pub can_fetch: bool,
}

/// Request to show the batch download dialog (multiple URLs)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowBatchDialogRequest {
    pub urls: Vec<String>,
    pub referrer: Option<String>,
}

/// Response after requesting a dialog
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShowDialogResponse {
    pub success: bool,
    pub error: Option<String>,
}

/// Status response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusResponse {
    pub connected: bool,
    pub version: String,
    pub active_downloads: usize,
    pub queues: usize,
}

/// Simple response for control operations
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlResponse {
    pub success: bool,
    pub error: Option<String>,
}

// ============================================================================
// WebSocket message types (simple JSON — no tagged enums, no flattening)
// ============================================================================

/// Outbound WS event sent from server → extension
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloaded: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eta: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

// ============================================================================
// Shared state — holds FDownlyCore + Tauri AppHandle
// ============================================================================

pub struct ServerState {
    pub core: FDownlyCore,
    pub app_handle: AppHandle,
    pub pairing: Arc<Pairing>,
    pub monitor: Arc<IntegrationMonitor>,
}

/// What `/api/downloads` returns: enough for the popup, nothing sensitive
/// (no cookies, URLs, local paths or segment details).
#[derive(Debug, Clone, Serialize)]
pub struct DownloadSummary {
    pub id: Uuid,
    pub filename: String,
    /// Shown with the torrent icon, as in the app.
    pub is_torrent: bool,
    pub status: DownloadStatus,
    pub size: Option<u64>,
    pub downloaded: u64,
    pub queue_id: Uuid,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

impl From<&Download> for DownloadSummary {
    fn from(d: &Download) -> Self {
        Self {
            id: d.id,
            // Before probing, a name is still the URL's last segment and can
            // carry a signed query string.
            filename: d.filename.split(['?', '#']).next().unwrap_or_default().to_string(),
            is_torrent: d.torrent.is_some(),
            status: d.status,
            size: d.size,
            downloaded: d.downloaded,
            queue_id: d.queue_id,
            error: d.error.as_deref().map(strip_url_queries),
            created_at: d.created_at,
            completed_at: d.completed_at,
        }
    }
}

/// What `/api/queues` returns (no schedules or post-download commands).
#[derive(Debug, Clone, Serialize)]
pub struct QueueSummary {
    pub id: Uuid,
    pub name: String,
    pub color: String,
}

impl From<&Queue> for QueueSummary {
    fn from(q: &Queue) -> Self {
        Self { id: q.id, name: q.name.clone(), color: q.color.clone() }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PairRequest {
    pub code: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairResponse {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

// ============================================================================
// Request guard
// ============================================================================

/// Why a request was refused. The body says only this, never more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    BadHost,
    BadOrigin,
    Unauthorized,
}

impl Refusal {
    fn status(self) -> StatusCode {
        match self {
            Refusal::BadHost | Refusal::BadOrigin => StatusCode::FORBIDDEN,
            Refusal::Unauthorized => StatusCode::UNAUTHORIZED,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Refusal::BadHost => "bad_host",
            Refusal::BadOrigin => "bad_origin",
            Refusal::Unauthorized => "unauthorized",
        }
    }
}

/// `localhost`, `127.0.0.1` or `[::1]` on our port. Anything else is a
/// rebinding attempt (a hostile domain resolved to 127.0.0.1).
pub fn is_allowed_host(host: &str, port: u16) -> bool {
    let host = host.trim().to_ascii_lowercase();
    let (name, rest) = if host.starts_with('[') {
        match host.find(']') {
            Some(end) => host.split_at(end + 1),
            None => return false,
        }
    } else {
        match host.find(':') {
            Some(i) => host.split_at(i),
            None => (host.as_str(), ""),
        }
    };
    let port_ok = rest == format!(":{port}") || (rest.is_empty() && port == 80);
    port_ok && matches!(name, "localhost" | "127.0.0.1" | "[::1]")
}

pub fn is_extension_origin(origin: &str) -> bool {
    EXTENSION_SCHEMES
        .iter()
        .any(|scheme| origin.len() > scheme.len() && origin[..scheme.len()].eq_ignore_ascii_case(scheme))
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    value.strip_prefix("Bearer ").map(str::trim)
}

fn ws_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::SEC_WEBSOCKET_PROTOCOL)?
        .to_str()
        .ok()?
        .split(',')
        .find_map(|p| p.trim().strip_prefix(WS_TOKEN_PREFIX))
}

/// The whole access policy, as a pure function so it can be tested directly.
pub fn check_request(headers: &HeaderMap, path: &str, port: u16, pairing: &Pairing) -> Result<(), Refusal> {
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    if !is_allowed_host(host, port) {
        return Err(Refusal::BadHost);
    }
    if let Some(origin) = headers.get(header::ORIGIN) {
        if !origin.to_str().map(is_extension_origin).unwrap_or(false) {
            return Err(Refusal::BadOrigin);
        }
    }
    if path == "/ping" || path == "/pair" {
        return Ok(());
    }
    let token = if path == "/ws" { ws_token(headers) } else { bearer_token(headers) };
    match token {
        Some(token) if pairing.verify_token(token) => Ok(()),
        _ => Err(Refusal::Unauthorized),
    }
}

#[derive(Clone)]
struct GuardState {
    pairing: Arc<Pairing>,
    monitor: Arc<IntegrationMonitor>,
    port: u16,
}

async fn guard(State(g): State<GuardState>, req: Request, next: Next) -> Response {
    match check_request(req.headers(), req.uri().path(), g.port, &g.pairing) {
        Ok(()) => {
            let path = req.uri().path();
            if path != "/ping" && path != "/pair" {
                // A paired extension: note it for Settings → Browser integration.
                let h = req.headers();
                let get = |name: &str| h.get(name).and_then(|v| v.to_str().ok());
                g.monitor.contact(get("user-agent"), get(EXTENSION_VERSION_HEADER), get(PROTOCOL_HEADER));
                // It may have got the token without a code (native messaging).
                g.pairing.note_used();
            }
            next.run(req).await
        }
        Err(refusal) => {
            tracing::debug!("Browser server refused {} {}: {}", req.method(), req.uri().path(), refusal.code());
            let body = serde_json::json!({ "success": false, "error": refusal.code() });
            (refusal.status(), axum::Json(body)).into_response()
        }
    }
}

/// Wrap `routes` in the access policy, body limit and CORS. CORS is outermost
/// so preflights (which carry no token) are answered before the guard.
pub fn secure<S: Clone + Send + Sync + 'static>(
    routes: Router<S>,
    pairing: Arc<Pairing>,
    monitor: Arc<IntegrationMonitor>,
    port: u16,
) -> Router<S> {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin: &HeaderValue, _| {
            origin.to_str().map(is_extension_origin).unwrap_or(false)
        }))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            HeaderName::from_static(EXTENSION_VERSION_HEADER),
            HeaderName::from_static(PROTOCOL_HEADER),
        ]);
    routes
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware::from_fn_with_state(GuardState { pairing, monitor, port }, guard))
        .layer(cors)
}

// ============================================================================
// Input validation
// ============================================================================

/// A URL the app may download: http(s) or ftp, parseable, not huge.
pub fn valid_download_url(raw: &str) -> Option<String> {
    if raw.len() > MAX_URL_LEN {
        return None;
    }
    let url = url::Url::parse(raw.trim()).ok()?;
    matches!(url.scheme(), "http" | "https" | "ftp").then(|| url.to_string())
}

const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1",
    "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A plain file name from untrusted input: last path component only, no
/// control or reserved characters, no `.`/`..`, no Windows device names.
pub fn sanitize_filename(raw: &str) -> Option<String> {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = last
        .chars()
        .map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']).trim_start_matches(' ');
    let cleaned: String = cleaned.chars().take(200).collect();
    if cleaned.is_empty() || cleaned.chars().all(|c| c == '.') {
        return None;
    }
    let stem = cleaned.split('.').next().unwrap_or("").to_ascii_uppercase();
    if WINDOWS_RESERVED.contains(&stem.as_str()) {
        return Some(format!("_{cleaned}"));
    }
    Some(cleaned)
}

/// Drop query strings and fragments from URLs inside an error message
/// (signed links carry tokens there).
pub fn strip_url_queries(message: &str) -> String {
    message
        .split(' ')
        .map(|word| {
            if word.contains("://") {
                word.split(['?', '#']).next().unwrap_or(word).to_string()
            } else {
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// ============================================================================
// Browser Server
// ============================================================================

pub struct BrowserServer {
    core: FDownlyCore,
    app_handle: AppHandle,
    pairing: Arc<Pairing>,
    monitor: Arc<IntegrationMonitor>,
    port: u16,
    shutdown_tx: Option<broadcast::Sender<()>>,
}

impl BrowserServer {
    pub fn new(core: FDownlyCore, app_handle: AppHandle, pairing: Arc<Pairing>, monitor: Arc<IntegrationMonitor>, port: u16) -> Self {
        Self {
            core,
            app_handle,
            pairing,
            monitor,
            port,
            shutdown_tx: None,
        }
    }

    pub async fn start(&mut self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let (shutdown_tx, _) = broadcast::channel::<()>(1);
        self.shutdown_tx = Some(shutdown_tx.clone());

        let shared_state = Arc::new(RwLock::new(ServerState {
            core: self.core.clone(),
            app_handle: self.app_handle.clone(),
            pairing: self.pairing.clone(),
            monitor: self.monitor.clone(),
        }));

        let routes = Router::new()
            // Health check — extension pings this to check if app is running,
            // and learns the app's language, paired or not
            .route("/ping", get(handle_ping))
            // Exchange a one-time code (shown in Settings) for the token
            .route("/pair", post(handle_pair))
            // Dialog endpoints — extension sends URLs, app shows dialogs
            .route("/api/show-dialog", post(handle_show_dialog))
            // Asked first for a download the browser already started
            .route("/api/can-fetch", post(handle_can_fetch))
            .route("/api/show-dialog/batch", post(handle_show_batch_dialog))
            // A magnet link clicked in the browser: opens Add Torrent
            .route("/api/torrent", post(handle_open_torrent))
            // REST API (data queries, download control)
            .route("/api/status", get(handle_status))
            .route("/api/queues", get(handle_get_queues))
            .route("/api/downloads", get(handle_get_downloads))
            // Download control
            .route("/api/downloads/:id/pause", post(handle_pause_download))
            .route("/api/downloads/:id/resume", post(handle_resume_download))
            .route("/api/downloads/:id/cancel", post(handle_cancel_download))
            // Media download — handles video streams from extension
            .route("/api/media/download", post(handle_media_download))
            // YouTube / Facebook / TikTok — extension-only (see from_extension)
            .route("/api/social/resolve", post(handle_social_resolve))
            .route("/api/social/download", post(handle_social_download))
            .route("/api/social/open", post(handle_social_open))
            // WebSocket for real-time events (optional)
            .route("/ws", get(handle_websocket))
            .with_state(shared_state);
        let app = secure(routes, self.pairing.clone(), self.monitor.clone(), self.port);

        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        tracing::info!("Browser integration server starting on http://{}", addr);

        let listener = tokio::net::TcpListener::bind(addr).await.map_err(|e| {
            format!("Could not listen on 127.0.0.1:{} ({e}). Another program may be using the port.", self.port)
        })?;
        self.monitor.listening(self.port);

        let mut shutdown_rx = shutdown_tx.subscribe();
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = shutdown_rx.recv().await;
            })
            .await?;

        Ok(())
    }

    pub fn stop(&self) {
        if let Some(tx) = &self.shutdown_tx {
            let _ = tx.send(());
        }
    }
}

// ============================================================================
// HTTP Handlers
// ============================================================================

type SharedState = Arc<RwLock<ServerState>>;

/// Helper: bring the app window to attention (dock bounce on macOS, taskbar flash on Windows)
fn request_attention(app_handle: &AppHandle) {
    if let Some(window) = app_handle.get_webview_window("main") {
        // Show the window if hidden
        let _ = window.show();
        let _ = window.unminimize();
        // Request user attention (bounces dock icon on macOS, flashes taskbar on Windows)
        let _ = window.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
}

/// GET /ping — the app is running, in this language.
async fn handle_ping(State(state): State<SharedState>) -> axum::Json<serde_json::Value> {
    let core = state.read().await.core.clone();
    axum::Json(serde_json::json!({ "language": core.get_settings().await.language }))
}

fn dialog_error(message: &str) -> axum::Json<ShowDialogResponse> {
    axum::Json(ShowDialogResponse { success: false, error: Some(message.to_string()) })
}

/// POST /pair — exchange the one-time code from Settings for the token.
async fn handle_pair(
    State(state): axum::extract::State<SharedState>,
    axum::Json(req): axum::Json<PairRequest>,
) -> Response {
    let state = state.read().await;
    match state.pairing.redeem(&req.code) {
        Ok(token) => {
            tracing::info!("Browser extension paired");
            let _ = state.app_handle.emit("browser-pairing-changed", state.pairing.status());
            axum::Json(PairResponse { success: true, token: Some(token), error: None }).into_response()
        }
        Err(e) => {
            let error = match e {
                RedeemError::NoActiveCode => "no_active_code",
                RedeemError::WrongCode => "wrong_code",
            };
            let body = PairResponse { success: false, token: None, error: Some(error.to_string()) };
            (StatusCode::UNAUTHORIZED, axum::Json(body)).into_response()
        }
    }
}

/// POST /api/can-fetch — does the link give the app the file, or a sign-in
/// page? If not, the extension leaves the download to the browser.
async fn handle_can_fetch(
    State(state): axum::extract::State<SharedState>,
    axum::Json(req): axum::Json<ShowDialogRequest>,
) -> axum::Json<CanFetchResponse> {
    let Some(url) = valid_download_url(&req.url) else {
        return axum::Json(CanFetchResponse { can_fetch: false });
    };
    let referrer = req.referrer.as_deref().and_then(|r| referrer_for(&url, r));
    // Cloned: the site may take seconds to answer.
    let core = state.read().await.core.clone();
    let can_fetch = core.can_fetch(&url, req.cookies.as_deref(), referrer.as_deref()).await;
    axum::Json(CanFetchResponse { can_fetch })
}

/// POST /api/show-dialog — single download dialog
async fn handle_show_dialog(
    State(state): axum::extract::State<SharedState>,
    axum::Json(mut req): axum::Json<ShowDialogRequest>,
) -> impl axum::response::IntoResponse {
    let Some(url) = valid_download_url(&req.url) else {
        return dialog_error("Unsupported or invalid URL");
    };
    req.url = url;
    req.referrer = req.referrer.as_deref().and_then(valid_download_url);
    req.filename = req.filename.as_deref().and_then(sanitize_filename);

    let state = state.read().await;
    let app_handle = &state.app_handle;

    // Auto-detect HLS/DASH streaming URLs and include media metadata
    // so the frontend dialog routes to start_media_download instead of add_download.
    let url_lower = req.url.split('?').next().unwrap_or(&req.url).to_lowercase();
    let media_protocol = if url_lower.ends_with(".m3u8") || url_lower.contains(".m3u8/") {
        Some("hls")
    } else if url_lower.ends_with(".mpd") || url_lower.contains(".mpd/") {
        Some("dash")
    } else {
        None
    };
    if media_protocol.is_none() {
        req.referrer = req.referrer.as_deref().and_then(|r| referrer_for(&req.url, r));
    }

    // Emit event to frontend with the full request (url, referrer, filename, cookies)
    let payload = serde_json::json!({
        "url": req.url,
        "referrer": req.referrer,
        "filename": req.filename,
        "cookies": req.cookies,
        // Include media metadata when URL is a streaming manifest
        "media_protocol": media_protocol,
        "media_master_url": if media_protocol.is_some() { Some(&req.url) } else { None },
    });
    if let Err(e) = app_handle.emit("show-new-download-dialog", payload) {
        tracing::error!("Failed to emit show-new-download-dialog: {}", e);
        return axum::Json(ShowDialogResponse {
            success: false,
            error: Some(format!("Failed to open dialog: {}", e)),
        });
    }

    // Bounce dock / flash taskbar
    request_attention(app_handle);

    axum::Json(ShowDialogResponse {
        success: true,
        error: None,
    })
}

#[derive(Debug, Deserialize)]
pub struct OpenTorrentRequest {
    pub magnet: String,
}

/// POST /api/torrent — open the Add Torrent dialog for a magnet link.
/// Nothing is downloaded until the user confirms in the dialog.
async fn handle_open_torrent(
    State(state): axum::extract::State<SharedState>,
    axum::Json(req): axum::Json<OpenTorrentRequest>,
) -> impl axum::response::IntoResponse {
    let magnet = req.magnet.trim();
    if !crate::torrent_links::is_magnet(magnet) {
        return dialog_error("Not a magnet link");
    }
    let state = state.read().await;
    crate::torrent_links::deliver(
        &state.app_handle,
        vec![crate::torrent_links::TorrentRequest { magnet: Some(magnet.to_string()), file_path: None }],
    );
    request_attention(&state.app_handle);
    axum::Json(ShowDialogResponse { success: true, error: None })
}

/// POST /api/show-dialog/batch — bulk download dialog
async fn handle_show_batch_dialog(
    State(state): axum::extract::State<SharedState>,
    axum::Json(mut req): axum::Json<ShowBatchDialogRequest>,
) -> impl axum::response::IntoResponse {
    if req.urls.len() > MAX_BATCH_URLS {
        return dialog_error(&format!("Too many URLs (at most {MAX_BATCH_URLS})"));
    }
    req.urls = req.urls.iter().filter_map(|u| valid_download_url(u)).collect();
    req.referrer = req.referrer.as_deref().and_then(valid_download_url);
    if req.urls.is_empty() {
        return dialog_error("No valid URLs provided");
    }

    let state = state.read().await;
    let app_handle = &state.app_handle;

    // If single URL, use the single dialog
    if req.urls.len() == 1 {
        let payload = serde_json::json!({
            "url": req.urls[0],
            "referrer": req.referrer,
        });
        if let Err(e) = app_handle.emit("show-new-download-dialog", payload) {
            tracing::error!("Failed to emit show-new-download-dialog: {}", e);
            return axum::Json(ShowDialogResponse {
                success: false,
                error: Some(format!("Failed to open dialog: {}", e)),
            });
        }
    } else {
        // Multiple URLs → batch dialog
        let payload = serde_json::json!(req.urls);
        if let Err(e) = app_handle.emit("show-batch-download-dialog", payload) {
            tracing::error!("Failed to emit show-batch-download-dialog: {}", e);
            return axum::Json(ShowDialogResponse {
                success: false,
                error: Some(format!("Failed to open dialog: {}", e)),
            });
        }
    }

    // Bounce dock / flash taskbar
    request_attention(app_handle);

    axum::Json(ShowDialogResponse {
        success: true,
        error: None,
    })
}

async fn handle_status(
    State(state): axum::extract::State<SharedState>,
) -> impl axum::response::IntoResponse {
    let state = state.read().await;
    let downloads = state.core.get_all_downloads().await.unwrap_or_default();
    let queues = state.core.get_queues().await;

    let active = downloads
        .iter()
        .filter(|d| {
            matches!(
                d.status,
                fdownly_types::DownloadStatus::Downloading | fdownly_types::DownloadStatus::Pending
            )
        })
        .count();

    axum::Json(StatusResponse {
        connected: true,
        version: env!("CARGO_PKG_VERSION").to_string(),
        active_downloads: active,
        queues: queues.len(),
    })
}

async fn handle_get_queues(
    State(state): axum::extract::State<SharedState>,
) -> impl axum::response::IntoResponse {
    let state = state.read().await;
    let queues = state.core.get_queues().await;
    axum::Json(queues.iter().map(QueueSummary::from).collect::<Vec<_>>())
}

async fn handle_get_downloads(
    State(state): axum::extract::State<SharedState>,
) -> impl axum::response::IntoResponse {
    let state = state.read().await;
    let downloads = state.core.get_all_downloads().await.unwrap_or_default();
    axum::Json(downloads.iter().map(DownloadSummary::from).collect::<Vec<_>>())
}

async fn handle_pause_download(
    State(state): axum::extract::State<SharedState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> impl axum::response::IntoResponse {
    let Ok(uuid) = uuid::Uuid::parse_str(&id) else {
        return axum::Json(ControlResponse {
            success: false,
            error: Some("Invalid download ID".to_string()),
        });
    };

    let state = state.write().await;
    match state.core.pause_download(uuid).await {
        Ok(_) => axum::Json(ControlResponse {
            success: true,
            error: None,
        }),
        Err(e) => axum::Json(ControlResponse {
            success: false,
            error: Some(e.to_string()),
        }),
    }
}

async fn handle_resume_download(
    State(state): axum::extract::State<SharedState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> impl axum::response::IntoResponse {
    let Ok(uuid) = uuid::Uuid::parse_str(&id) else {
        return axum::Json(ControlResponse {
            success: false,
            error: Some("Invalid download ID".to_string()),
        });
    };

    let state = state.write().await;
    match state.core.resume_download(uuid).await {
        Ok(_) => axum::Json(ControlResponse {
            success: true,
            error: None,
        }),
        Err(e) => axum::Json(ControlResponse {
            success: false,
            error: Some(e.to_string()),
        }),
    }
}

async fn handle_cancel_download(
    State(state): axum::extract::State<SharedState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> impl axum::response::IntoResponse {
    let Ok(uuid) = uuid::Uuid::parse_str(&id) else {
        return axum::Json(ControlResponse {
            success: false,
            error: Some("Invalid download ID".to_string()),
        });
    };

    let state = state.write().await;
    match state.core.cancel_download(uuid).await {
        Ok(_) => axum::Json(ControlResponse {
            success: true,
            error: None,
        }),
        Err(e) => axum::Json(ControlResponse {
            success: false,
            error: Some(e.to_string()),
        }),
    }
}

// ============================================================================
// Media Download — handles video stream downloads from extension
// ============================================================================

/// POST /api/media/download — show dialog for detected media stream
///
/// UNIFIED PIPELINE: ALL protocols (Direct, HLS, DASH) go through the
/// download dialog first. The user must approve before any download starts.
/// This matches the standard download flow and enables pause/cancel.
async fn handle_media_download(
    State(state): axum::extract::State<SharedState>,
    axum::Json(req): axum::Json<MediaDownloadRequest>,
) -> impl axum::response::IntoResponse {
    let media_error = |message: &str| {
        axum::Json(MediaDownloadResponse { success: false, download_id: None, error: Some(message.to_string()) })
    };
    let state = state.read().await;
    let app_handle = &state.app_handle;

    // For ALL protocols, show the download dialog first.
    // The dialog will call /api/media/start when the user confirms.
    let download_url = match req.media.protocol {
        MediaProtocol::Direct => {
            // For direct files, use variant URL if specified
            if let Some(idx) = req.variant_index {
                req.media
                    .variants
                    .get(idx)
                    .map(|v| v.url.clone())
                    .unwrap_or(req.media.master_url.clone())
            } else {
                req.media.master_url.clone()
            }
        }
        MediaProtocol::Hls | MediaProtocol::Dash => {
            // For streaming protocols, use the master URL
            req.media.master_url.clone()
        }
    };
    let (Some(download_url), Some(master_url)) =
        (valid_download_url(&download_url), valid_download_url(&req.media.master_url))
    else {
        return media_error("Unsupported or invalid media URL");
    };

    // Build a human-readable filename from page title or URL.
    // Filter out manifest filenames (master.m3u8 etc.) — they're not useful.
    let clean_filename = req.output_filename.clone()
        .or_else(|| req.media.filename.clone())
        .and_then(|f| {
            let lower = f.to_lowercase();
            if lower.ends_with(".m3u8") || lower.ends_with(".mpd")
                || lower == "master" || lower == "index" || lower == "playlist"
            {
                None // useless manifest name, skip it
            } else {
                sanitize_filename(&f)
            }
        });
    let filename = clean_filename
        .or_else(|| {
            req.media.page_title.as_ref().map(|title| {
                // A title is not a path: replace separators instead of cutting at them.
                sanitize_filename(&title.replace(['/', '\\'], "_")).unwrap_or_else(|| "video".to_string())
            })
        });

    let payload = serde_json::json!({
        "url": download_url,
        "referrer": req.media.referrer.as_deref().and_then(valid_download_url),
        "filename": filename,
        "cookies": req.media.cookies,
        // Pass media metadata for HLS/DASH so the start command has full context
        "media_protocol": format!("{:?}", req.media.protocol).to_lowercase(),
        "media_master_url": master_url,
        "media_page_title": req.media.page_title,
        "variant_index": req.variant_index,
    });

    if let Err(e) = app_handle.emit("show-new-download-dialog", payload) {
        return axum::Json(MediaDownloadResponse {
            success: false,
            download_id: None,
            error: Some(format!("Failed to open download dialog: {}", e)),
        });
    }

    request_attention(app_handle);

    axum::Json(MediaDownloadResponse {
        success: true,
        download_id: None,
        error: None,
    })
}

// ============================================================================
// WebSocket — real-time event streaming only
// ============================================================================

async fn handle_websocket(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(state): State<SharedState>,
) -> impl IntoResponse {
    // The guard already checked this token; keep it to notice a revoke.
    let token = ws_token(&headers).unwrap_or_default().to_string();
    ws.protocols([WS_PROTOCOL]).on_upgrade(|socket| handle_ws_connection(socket, state, token))
}

/// The extension speaks the app's language: tell it now and on each change.
async fn send_language(core: FDownlyCore, tx: mpsc::Sender<String>) {
    let mut saved = core.settings_saved();
    let mut sent = None;
    loop {
        let current = Some(core.get_settings().await.language);
        if current != sent {
            let event = serde_json::json!({ "type": "language", "message": current });
            if tx.send(event.to_string()).await.is_err() {
                return; // WS closed
            }
            sent = current;
        }
        if saved.changed().await.is_err() {
            return;
        }
    }
}

async fn handle_ws_connection(socket: WebSocket, state: SharedState, token: String) {
    let monitor = state.read().await.monitor.clone();
    let _client = WsClient::new(&monitor);
    let (mut ws_sender, mut ws_receiver) = socket.split();

    // Create an mpsc channel so the event-forwarding task can send to the WS sender
    let (tx, mut rx) = mpsc::channel::<String>(128);

    // Task 1: Drain mpsc → WebSocket sender
    let send_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if ws_sender.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    // Task 2: Forward core events → mpsc channel
    let server_state = state.read().await;
    let mut event_rx = server_state.core.subscribe();
    let pairing = server_state.pairing.clone();
    let core = server_state.core.clone();
    drop(server_state);

    let event_tx = tx.clone();
    let forward_token = token.clone();
    let forward_task = tokio::spawn(async move {
        use tokio::sync::broadcast::error::RecvError;
        loop {
            let event = match event_rx.recv().await {
                Ok(event) => event,
                // A slow client missed some; the next ones still count.
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            };
            if !pairing.verify_token(&forward_token) {
                break; // Revoked in Settings: stop streaming.
            }
            let ws_event = match &event {
                CoreEvent::DownloadProgress {
                    id,
                    downloaded,
                    total,
                    speed,
                    eta,
                } => Some(WsEvent {
                    event_type: "progress".to_string(),
                    id: Some(id.to_string()),
                    downloaded: Some(*downloaded),
                    total: *total,
                    speed: Some(*speed),
                    eta: *eta,
                    status: None,
                    message: None,
                }),
                CoreEvent::DownloadStatusChanged { id, status, error } => Some(WsEvent {
                    event_type: "status_changed".to_string(),
                    id: Some(id.to_string()),
                    downloaded: None,
                    total: None,
                    speed: None,
                    eta: None,
                    status: Some(format!("{:?}", status).to_lowercase()),
                    message: error.clone(),
                }),
                CoreEvent::DownloadAdded { download } => Some(WsEvent {
                    event_type: "download_added".to_string(),
                    id: Some(download.id.to_string()),
                    downloaded: None,
                    total: download.size,
                    speed: None,
                    eta: None,
                    status: Some(format!("{:?}", download.status).to_lowercase()),
                    message: Some(download.filename.clone()),
                }),
                CoreEvent::Error { message, .. } => Some(WsEvent {
                    event_type: "error".to_string(),
                    id: None,
                    downloaded: None,
                    total: None,
                    speed: None,
                    eta: None,
                    status: None,
                    message: Some(message.clone()),
                }),
                _ => None,
            };

            if let Some(evt) = ws_event {
                if let Ok(json) = serde_json::to_string(&evt) {
                    if event_tx.send(json).await.is_err() {
                        break; // WS closed
                    }
                }
            }
        }
    });

    // Only paired sockets can receive a request or supply a candidate.
    let mut requests = renewal_requests().subscribe();
    let language_task = tokio::spawn(send_language(core, tx.clone()));
    // Task 3: Handle keepalives and short-lived renewal requests.
    let ping_tx = tx.clone();
    loop {
        let result = tokio::select! {
            event = requests.recv() => {
                if !state.read().await.pairing.verify_token(&token) { break; }
                if let Ok(json) = event {
                    if ping_tx.send(json).await.is_err() { break; }
                }
                continue;
            }
            next = ws_receiver.next() => match next { Some(msg) => msg, None => break },
        };
        // The extension pings every 25 s, so a revoke closes the socket soon.
        if !state.read().await.pairing.verify_token(&token) {
            break;
        }
        match result {
            Ok(Message::Text(text)) => {
                // Simple ping/pong for keepalive
                let text_str: &str = &text;
                if text_str.trim() == "\"ping\"" || text_str.trim() == "ping" {
                    let _ = ping_tx.send("\"pong\"".to_string()).await;
                }
                if text_str.len() <= 65536 {
                    if let Ok(reply) = serde_json::from_str::<RenewalReply>(text_str) {
                        let _ = renewal_replies().send(reply);
                    }
                }
            }
            Ok(Message::Ping(data)) => {
                let _ = ping_tx.send(String::from_utf8_lossy(&data).to_string()).await;
            }
            Ok(Message::Close(_)) => break,
            Err(_) => break,
            _ => {}
        }
    }

    // Cleanup (also reached when the forwarder stops after a revoke)
    language_task.abort();
    forward_task.abort();
    send_task.abort();
}

#[derive(Clone, serde::Deserialize)]
struct RenewalReply {
    request: uuid::Uuid,
    url: String,
}

fn renewal_requests() -> &'static tokio::sync::broadcast::Sender<String> {
    static CHANNEL: std::sync::OnceLock<tokio::sync::broadcast::Sender<String>> = std::sync::OnceLock::new();
    CHANNEL.get_or_init(|| tokio::sync::broadcast::channel(16).0)
}

fn renewal_replies() -> &'static tokio::sync::broadcast::Sender<RenewalReply> {
    static CHANNEL: std::sync::OnceLock<tokio::sync::broadcast::Sender<RenewalReply>> = std::sync::OnceLock::new();
    CHANNEL.get_or_init(|| tokio::sync::broadcast::channel(16).0)
}

#[tauri::command]
pub async fn renew_download_link(state: tauri::State<'_, crate::AppState>, id: uuid::Uuid) -> Result<(), String> {
    let key = state.with_core_async(|core| async move { core.renewal_key(id).await }).await?;
    let request = uuid::Uuid::new_v4();
    let mut replies = renewal_replies().subscribe();
    renewal_requests().send(serde_json::json!({
        "type": "renew_link", "id": request, "message": key,
    }).to_string()).map_err(|_| "Connect the paired extension first.")?;
    let reply = tokio::time::timeout(std::time::Duration::from_secs(8), async {
        loop {
            let response = replies.recv().await.map_err(|_| "Retry link renewal.")?;
            if response.request == request { return Ok::<_, &str>(response); }
        }
    }).await.map_err(|_| "No unique fresh link found. Refresh the original page in your paired browser and try again.")??;
    state.with_core_async(|core| async move { core.renew_link(id, reply.url).await }).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use tower::ServiceExt;

    const PORT: u16 = 7899;

    /// The real guard and limits around stub handlers.
    fn app(pairing: Arc<Pairing>) -> Router {
        let routes = Router::new()
            .route("/ping", get(|| async { "pong" }))
            .route("/pair", post(|| async { "paired" }))
            .route("/ws", get(|| async { "upgrade" }))
            .route("/api/downloads", get(|| async { "list" }))
            .route("/api/show-dialog", post(|_: axum::Json<serde_json::Value>| async { "shown" }));
        secure(routes, pairing, Arc::new(IntegrationMonitor::default()), PORT)
    }

    fn req(method: &str, path: &str) -> axum::http::request::Builder {
        HttpRequest::builder().method(method).uri(path).header(header::HOST, format!("127.0.0.1:{PORT}"))
    }

    async fn status(pairing: &Arc<Pairing>, request: HttpRequest<Body>) -> StatusCode {
        app(pairing.clone()).oneshot(request).await.unwrap().status()
    }

    fn bearer(token: &str) -> String {
        format!("Bearer {token}")
    }

    #[tokio::test]
    async fn only_paired_requests_count_as_extension_contact() {
        let pairing = Arc::new(Pairing::ephemeral());
        let monitor = Arc::new(IntegrationMonitor::default());
        let routes = Router::new()
            .route("/ping", get(|| async { "pong" }))
            .route("/api/downloads", get(|| async { "list" }));
        let app = secure(routes, pairing.clone(), monitor.clone(), PORT);
        let ua = "Mozilla/5.0 Gecko/20100101 Firefox/133.0";
        let ping = req("GET", "/ping").header("user-agent", ua).body(Body::empty()).unwrap();
        app.clone().oneshot(ping).await.unwrap();
        let wrong = req("GET", "/api/downloads").header(header::AUTHORIZATION, bearer("nope")).header("user-agent", ua);
        app.clone().oneshot(wrong.body(Body::empty()).unwrap()).await.unwrap();
        assert!(monitor.status(true).last_seen.is_none(), "ping and refused requests are not contact");

        let ok = req("GET", "/api/downloads")
            .header(header::AUTHORIZATION, bearer(&pairing.token_for_tests()))
            .header("user-agent", ua)
            .header(EXTENSION_VERSION_HEADER, "1.11.0")
            .header(PROTOCOL_HEADER, "2");
        assert_eq!(app.oneshot(ok.body(Body::empty()).unwrap()).await.unwrap().status(), StatusCode::OK);
        let s = monitor.status(true);
        assert!(s.last_seen.is_some());
        assert_eq!(s.browser.as_deref(), Some("Firefox 133"));
        assert_eq!((s.extension_version.as_deref(), s.extension_protocol), (Some("1.11.0"), Some(2)));
    }

    #[tokio::test]
    async fn api_needs_the_token() {
        let p = Arc::new(Pairing::ephemeral());
        let token = p.token_for_tests();
        let none = req("GET", "/api/downloads").body(Body::empty()).unwrap();
        assert_eq!(status(&p, none).await, StatusCode::UNAUTHORIZED);
        let wrong = req("GET", "/api/downloads").header(header::AUTHORIZATION, bearer(&"0".repeat(64)));
        assert_eq!(status(&p, wrong.body(Body::empty()).unwrap()).await, StatusCode::UNAUTHORIZED);
        let right = req("GET", "/api/downloads").header(header::AUTHORIZATION, bearer(&token));
        assert_eq!(status(&p, right.body(Body::empty()).unwrap()).await, StatusCode::OK);
        // After a revoke the old token stops working.
        p.revoke();
        let old = req("GET", "/api/downloads").header(header::AUTHORIZATION, bearer(&token));
        assert_eq!(status(&p, old.body(Body::empty()).unwrap()).await, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn web_origins_are_refused_even_with_the_token() {
        let p = Arc::new(Pairing::ephemeral());
        let token = p.token_for_tests();
        for origin in ["https://evil.example", "http://localhost:3000", "null"] {
            let r = req("GET", "/api/downloads")
                .header(header::ORIGIN, origin)
                .header(header::AUTHORIZATION, bearer(&token));
            assert_eq!(status(&p, r.body(Body::empty()).unwrap()).await, StatusCode::FORBIDDEN, "{origin}");
            let ping = req("GET", "/ping").header(header::ORIGIN, origin);
            assert_eq!(status(&p, ping.body(Body::empty()).unwrap()).await, StatusCode::FORBIDDEN, "{origin}");
        }
        for origin in ["chrome-extension://abcdefghijklmnop", "moz-extension://1234-5678"] {
            let r = req("GET", "/api/downloads")
                .header(header::ORIGIN, origin)
                .header(header::AUTHORIZATION, bearer(&token));
            assert_eq!(status(&p, r.body(Body::empty()).unwrap()).await, StatusCode::OK, "{origin}");
        }
    }

    #[tokio::test]
    async fn rebinding_hosts_are_refused() {
        let p = Arc::new(Pairing::ephemeral());
        let token = p.token_for_tests();
        for host in ["evil.example:7899", "127.0.0.1:8080", "127.0.0.1", "localhost.evil.example:7899", ""] {
            let r = HttpRequest::builder()
                .uri("/api/downloads")
                .header(header::HOST, host)
                .header(header::AUTHORIZATION, bearer(&token));
            assert_eq!(status(&p, r.body(Body::empty()).unwrap()).await, StatusCode::FORBIDDEN, "{host:?}");
        }
        for host in ["localhost:7899", "LOCALHOST:7899", "[::1]:7899"] {
            let r = HttpRequest::builder()
                .uri("/api/downloads")
                .header(header::HOST, host)
                .header(header::AUTHORIZATION, bearer(&token));
            assert_eq!(status(&p, r.body(Body::empty()).unwrap()).await, StatusCode::OK, "{host:?}");
        }
    }

    #[tokio::test]
    async fn the_extension_hears_the_language_at_once_and_when_it_changes() {
        let dir = std::env::temp_dir().join(format!("fdownly-language-{}", Uuid::new_v4()));
        let core = FDownlyCore::new(dir.clone()).await.unwrap();
        let (tx, mut rx) = mpsc::channel(8);
        let task = tokio::spawn(send_language(core.clone(), tx));
        let next = |message: String| serde_json::from_str::<serde_json::Value>(&message).unwrap();
        assert_eq!(next(rx.recv().await.unwrap()), serde_json::json!({ "type": "language", "message": "en" }));

        let mut settings = core.get_settings().await;
        core.update_settings(settings.clone()).await.unwrap(); // Same language: nothing to say.
        settings.language = "fa".into();
        core.update_settings(settings).await.unwrap();
        assert_eq!(next(rx.recv().await.unwrap())["message"], "fa");
        assert!(rx.try_recv().is_err());
        task.abort();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn ping_and_pair_are_open_but_nothing_else() {
        let p = Arc::new(Pairing::ephemeral());
        assert_eq!(status(&p, req("GET", "/ping").body(Body::empty()).unwrap()).await, StatusCode::OK);
        assert_eq!(status(&p, req("POST", "/pair").body(Body::empty()).unwrap()).await, StatusCode::OK);
        let ws = req("GET", "/ws").body(Body::empty()).unwrap();
        assert_eq!(status(&p, ws).await, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn websocket_takes_the_token_as_a_subprotocol() {
        let p = Arc::new(Pairing::ephemeral());
        let token = p.token_for_tests();
        let ok = req("GET", "/ws")
            .header(header::ORIGIN, "chrome-extension://abc")
            .header(header::SEC_WEBSOCKET_PROTOCOL, format!("{WS_PROTOCOL}, {WS_TOKEN_PREFIX}{token}"));
        assert_eq!(status(&p, ok.body(Body::empty()).unwrap()).await, StatusCode::OK);
        let wrong = req("GET", "/ws")
            .header(header::SEC_WEBSOCKET_PROTOCOL, format!("{WS_PROTOCOL}, {WS_TOKEN_PREFIX}{}", "f".repeat(64)));
        assert_eq!(status(&p, wrong.body(Body::empty()).unwrap()).await, StatusCode::UNAUTHORIZED);
        // A page cannot open the socket: its Origin is refused first.
        let page = req("GET", "/ws")
            .header(header::ORIGIN, "https://evil.example")
            .header(header::SEC_WEBSOCKET_PROTOCOL, format!("{WS_PROTOCOL}, {WS_TOKEN_PREFIX}{token}"));
        assert_eq!(status(&p, page.body(Body::empty()).unwrap()).await, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn oversized_bodies_are_refused() {
        let p = Arc::new(Pairing::ephemeral());
        let token = p.token_for_tests();
        let big = format!("{{\"url\":\"{}\"}}", "a".repeat(MAX_BODY_BYTES + 1));
        let r = req("POST", "/api/show-dialog")
            .header(header::AUTHORIZATION, bearer(&token))
            .header(header::CONTENT_TYPE, "application/json");
        assert_eq!(status(&p, r.body(Body::from(big)).unwrap()).await, StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[tokio::test]
    async fn cors_preflight_only_for_extensions() {
        let p = Arc::new(Pairing::ephemeral());
        let preflight = |origin: &str| {
            req("OPTIONS", "/api/downloads")
                .header(header::ORIGIN, origin)
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "authorization")
                .body(Body::empty())
                .unwrap()
        };
        let ext = app(p.clone()).oneshot(preflight("chrome-extension://abc")).await.unwrap();
        assert_eq!(ext.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], "chrome-extension://abc");
        let web = app(p.clone()).oneshot(preflight("https://evil.example")).await.unwrap();
        assert!(web.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
    }

    #[test]
    fn download_summary_has_no_secrets() {
        let mut d = Download::new(
            "https://cdn.example/f.zip?sig=SECRET".into(),
            std::path::PathBuf::from("C:/Users/me/Downloads"),
            Uuid::new_v4(),
        );
        d.cookies = Some("session=SECRET".into());
        d.final_url = Some("https://cdn2.example/f.zip?sig=SECRET".into());
        d.error = Some("HTTP 403 for https://cdn.example/f.zip?sig=SECRET".into());
        let json = serde_json::to_value(DownloadSummary::from(&d)).unwrap();
        let text = json.to_string();
        assert!(!text.contains("SECRET"), "{text}");
        assert!(!text.contains("Users"), "{text}");
        for key in ["cookies", "url", "final_url", "destination", "segments"] {
            assert!(json.get(key).is_none(), "{key}");
        }
        assert_eq!(json["error"], "HTTP 403 for https://cdn.example/f.zip");
        assert_eq!(json["filename"], "f.zip");
    }

    #[test]
    fn urls_are_validated() {
        assert!(valid_download_url("https://example.com/a.zip").is_some());
        assert!(valid_download_url("ftp://example.com/a.zip").is_some());
        for bad in ["javascript:alert(1)", "file:///C:/Windows/win.ini", "data:text/plain,hi", "not a url", ""] {
            assert!(valid_download_url(bad).is_none(), "{bad}");
        }
        assert!(valid_download_url(&format!("https://e.com/{}", "a".repeat(MAX_URL_LEN))).is_none());
    }

    #[test]
    fn filenames_are_sanitized() {
        assert_eq!(sanitize_filename("movie.mp4").as_deref(), Some("movie.mp4"));
        assert_eq!(sanitize_filename("../../etc/passwd").as_deref(), Some("passwd"));
        assert_eq!(sanitize_filename("..\\..\\Windows\\evil.exe").as_deref(), Some("evil.exe"));
        assert_eq!(sanitize_filename("a:b*c?.txt").as_deref(), Some("a_b_c_.txt"));
        assert_eq!(sanitize_filename("name.  ").as_deref(), Some("name"));
        assert_eq!(sanitize_filename("CON.txt").as_deref(), Some("_CON.txt"));
        assert_eq!(sanitize_filename("tab\there").as_deref(), Some("tab_here"));
        for bad in ["", "..", "dir/", "   "] {
            assert!(sanitize_filename(bad).is_none(), "{bad:?}");
        }
        assert_eq!(sanitize_filename(&"é".repeat(300)).unwrap().chars().count(), 200);
    }

    #[test]
    fn hosts() {
        assert!(is_allowed_host("127.0.0.1:7899", 7899));
        assert!(!is_allowed_host("127.0.0.1:78990", 7899));
        assert!(!is_allowed_host("[::1", 7899));
        assert!(!is_allowed_host("0.0.0.0:7899", 7899));
    }
}



// ============================================================================
// Social video (YouTube / Facebook / TikTok) — the extension's download button
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct SocialRequest {
    pub url: String,
    pub format_id: Option<String>,
    /// Asked before the user opens the menu: look up, but never install a tool.
    #[serde(default)]
    pub prefetch: bool,
}

/// These start downloads without a dialog, so only the extension may call them:
/// a web page's fetch to localhost carries its own https:// Origin, which it can't forge.
fn from_extension(headers: &axum::http::HeaderMap) -> bool {
    headers
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .is_some_and(is_extension_origin)
}

fn social_error(status: axum::http::StatusCode, msg: String) -> axum::response::Response {
    (status, axum::Json(serde_json::json!({ "success": false, "error": msg }))).into_response()
}

/// POST /api/social/resolve — the qualities offered for a video page
async fn handle_social_resolve(
    State(state): axum::extract::State<SharedState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<SocialRequest>,
) -> axum::response::Response {
    if !from_extension(&headers) {
        return social_error(axum::http::StatusCode::FORBIDDEN, "extension only".into());
    }
    let (core, app) = {
        let state = state.read().await;
        (state.core.clone(), state.app_handle.clone())
    };
    if req.prefetch {
        if crate::tools::lookup_tool_missing(&req.url) {
            return social_error(axum::http::StatusCode::OK, "not ready".into());
        }
    } else if core.get_settings().await.auto_install_tools {
        if let Some(reply) = crate::tools::prepare(&app, &req.url, None) {
            return axum::Json(reply).into_response();
        }
    }
    match core.look_up_video(&req.url).await {
        Ok(v) => axum::Json(serde_json::json!({ "success": true, "video": v })).into_response(),
        Err(e) => social_error(axum::http::StatusCode::OK, e.to_string()),
    }
}

/// POST /api/social/open — show the video or playlist in the app's own dialog,
/// where the user chooses.
async fn handle_social_open(
    State(state): axum::extract::State<SharedState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<SocialRequest>,
) -> axum::response::Response {
    if !from_extension(&headers) {
        return social_error(axum::http::StatusCode::FORBIDDEN, "extension only".into());
    }
    if fdownly_core::social::link_kind(&req.url).is_none() {
        return social_error(axum::http::StatusCode::BAD_REQUEST, "not a video link".into());
    }
    let app = state.read().await.app_handle.clone();
    if let Err(e) = app.emit("open-video", &req.url) {
        return social_error(axum::http::StatusCode::OK, e.to_string());
    }
    request_attention(&app);
    axum::Json(serde_json::json!({ "success": true })).into_response()
}

/// POST /api/social/download — download one quality into the default folder, now
async fn handle_social_download(
    State(state): axum::extract::State<SharedState>,
    headers: axum::http::HeaderMap,
    axum::Json(req): axum::Json<SocialRequest>,
) -> axum::response::Response {
    if !from_extension(&headers) {
        return social_error(axum::http::StatusCode::FORBIDDEN, "extension only".into());
    }
    let Some(format_id) = req.format_id else {
        return social_error(axum::http::StatusCode::BAD_REQUEST, "format_id missing".into());
    };
    let core = state.read().await.core.clone();
    let settings = core.get_settings().await;
    if settings.auto_install_tools {
        let app = state.read().await.app_handle.clone();
        if let Some(reply) = crate::tools::prepare(&app, &req.url, Some(&format_id)) {
            return axum::Json(reply).into_response();
        }
    }
    let dest = settings.default_download_path;
    match core.add_social_download(&req.url, &format_id, dest, uuid::Uuid::nil()).await {
        Ok(ds) => axum::Json(serde_json::json!({
            "success": true,
            "filename": ds.first().map(|d| d.filename.clone()),
        }))
        .into_response(),
        Err(e) => social_error(axum::http::StatusCode::OK, e.to_string()),
    }
}
