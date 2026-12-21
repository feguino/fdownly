//! Playing downloads that are not finished: a small server on this computer
//! only, which the player window, or another player, reads from.
//!
//! It starts with the first thing played. Every address holds a random token
//! that stands for one download, so other programs and web pages cannot guess
//! one, and there is nothing else to be had from it.

use crate::state::AppState;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use fdownly_core::playback::{MediaPart, Playable};
use fdownly_core::FDownlyCore;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use tauri::State as AppStateRef;
use tower_http::cors::{Any, CorsLayer};
use uuid::Uuid;

#[derive(Clone)]
struct Playing {
    core: FDownlyCore,
    id: Uuid,
    play: Playable,
}

#[derive(Default)]
pub struct Player {
    playing: Mutex<HashMap<String, Playing>>,
    port: tokio::sync::Mutex<Option<u16>>,
}

static PLAYER: LazyLock<Arc<Player>> = LazyLock::new(Default::default);

#[derive(Debug, Serialize)]
pub struct Opened {
    pub url: String,
    /// The sound, when it is not part of `url`.
    pub sound_url: Option<String>,
    #[serde(flatten)]
    pub play: Playable,
}

/// `bytes=a-b` of something `size` long, as the first and last byte.
fn wanted(headers: &HeaderMap, size: u64) -> Option<Result<(u64, u64), ()>> {
    let spec = headers.get(header::RANGE)?.to_str().ok()?.strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    let range = match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(a), Ok(b)) => (a, b.min(size.saturating_sub(1))),
        (Ok(a), Err(_)) if b.is_empty() => (a, size.saturating_sub(1)),
        (Err(_), Ok(last)) if a.is_empty() => (size.saturating_sub(last), size.saturating_sub(1)),
        _ => return None,
    };
    Some(if range.0 < size && range.0 <= range.1 { Ok(range) } else { Err(()) })
}

fn failed(e: fdownly_core::FDownlyError) -> Response {
    tracing::warn!("[player] {e}");
    (StatusCode::NOT_FOUND, e.to_string()).into_response()
}

impl Player {
    fn find(&self, token: &str) -> Option<Playing> {
        self.playing.lock().unwrap_or_else(|e| e.into_inner()).get(token).cloned()
    }

    fn router(self: Arc<Self>) -> Router {
        Router::new()
            .route("/:token/*what", get(answer))
            // The page is not from here; the token is what gives access.
            .layer(CorsLayer::new().allow_origin(Any).allow_headers(Any).expose_headers(Any))
            .with_state(self)
    }

    async fn port(self: &Arc<Self>) -> std::io::Result<u16> {
        let mut port = self.port.lock().await;
        if let Some(port) = *port {
            return Ok(port);
        }
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let new = listener.local_addr()?.port();
        let router = self.clone().router();
        tokio::spawn(async move {
            if let Err(e) = axum::serve(listener, router).await {
                tracing::error!("[player] {e}");
            }
        });
        *port = Some(new);
        Ok(new)
    }

    pub async fn open(self: &Arc<Self>, core: FDownlyCore, id: Uuid) -> Result<Opened, fdownly_core::FDownlyError> {
        let play = core.playable(id).await?;
        // The addresses of a stream's segments may have expired since.
        core.stop_playing(id).await;
        let mut token = [0u8; 16];
        getrandom::getrandom(&mut token).map_err(|e| std::io::Error::other(e.to_string()))?;
        let token: String = token.iter().map(|b| format!("{b:02x}")).collect();
        let base = format!("http://127.0.0.1:{}/{token}", self.port().await?);
        let playing = Playing { core, id, play: play.clone() };
        self.playing.lock().unwrap_or_else(|e| e.into_inner()).insert(token, playing);
        Ok(Opened {
            url: format!("{base}/{}", if play.stream { "main.m3u8" } else { "file" }),
            sound_url: play.sound.then(|| format!("{base}/sound")),
            play,
        })
    }
}

async fn answer(State(player): State<Arc<Player>>, Path((token, what)): Path<(String, String)>, headers: HeaderMap) -> Response {
    let Some(playing) = player.find(&token) else { return StatusCode::NOT_FOUND.into_response() };
    let words: Vec<&str> = what.split('/').collect();
    let number = |s: &str| s.parse::<usize>().ok();
    let part = match words[..] {
        ["file"] => Some(MediaPart::File),
        ["sound"] => Some(MediaPart::Sound),
        ["seg", track, n] => number(track).zip(number(n)).map(|(t, n)| MediaPart::Segment(t, n)),
        ["rec", track] => number(track).map(MediaPart::Recording),
        ["main.m3u8"] => return playlist(&playing, None).await,
        ["list", name] => match name.strip_suffix(".m3u8").and_then(number) {
            Some(track) => return playlist(&playing, Some(track)).await,
            None => None,
        },
        _ => None,
    };
    let Some(part) = part else { return StatusCode::NOT_FOUND.into_response() };
    media(&playing, part, &headers).await.unwrap_or_else(failed)
}

async fn playlist(playing: &Playing, track: Option<usize>) -> Response {
    match playing.core.media_playlist(playing.id, track).await {
        Ok(text) => {
            let kind = [(header::CONTENT_TYPE, "application/vnd.apple.mpegurl"), (header::CACHE_CONTROL, "no-store")];
            (kind, text).into_response()
        }
        Err(e) => failed(e),
    }
}

async fn media(playing: &Playing, part: MediaPart, headers: &HeaderMap) -> Result<Response, fdownly_core::FDownlyError> {
    let size = playing.core.media_size(playing.id, part, playing.play.finished).await?;
    let range = size.and_then(|size| wanted(headers, size));
    let mut response = Response::builder().header(header::CACHE_CONTROL, "no-store");
    let (start, end) = match (size, range) {
        (Some(size), Some(Err(()))) => {
            let all = format!("bytes */{size}");
            return Ok((StatusCode::RANGE_NOT_SATISFIABLE, [(header::CONTENT_RANGE, all)]).into_response());
        }
        (Some(size), Some(Ok((a, b)))) => {
            response = response.status(StatusCode::PARTIAL_CONTENT).header(header::CONTENT_RANGE, format!("bytes {a}-{b}/{size}"));
            (a, b)
        }
        (Some(size), None) => (0, size.saturating_sub(1)),
        (None, _) => (0, u64::MAX - 1),
    };
    if size.is_some() {
        response = response.header(header::ACCEPT_RANGES, "bytes").header(header::CONTENT_LENGTH, end + 1 - start);
    }
    let body = playing.core.read_media(playing.id, part, start, end).await?;
    let kind = HeaderValue::from_static("application/octet-stream");
    response
        .header(header::CONTENT_TYPE, kind)
        .body(Body::from_stream(body))
        .map_err(|e| fdownly_core::FDownlyError::Unknown(e.to_string()))
}

/// Open a download for playing, also before it is finished.
#[tauri::command]
pub async fn play_download(state: AppStateRef<'_, AppState>, id: String) -> Result<Opened, String> {
    let id = Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    state.with_core_async(|core| async move { PLAYER.open(core, id).await }).await
}

/// Hand what is being played to the computer's own player.
#[tauri::command]
pub async fn play_elsewhere(url: String, sound: Option<String>) -> Result<(), String> {
    let token = url.strip_prefix("http://127.0.0.1:").and_then(|u| u.split('/').nth(1)).unwrap_or_default().to_string();
    let playing = PLAYER.find(&token).ok_or("not_found")?;
    // Only addresses made here.
    if url.contains(char::is_whitespace) || sound.as_ref().is_some_and(|s| !s.contains(&token) || s.contains(char::is_whitespace)) {
        return Err("not_found".into());
    }
    let path = std::env::temp_dir().join(format!("fdownly-{}.m3u", &token[..8]));
    let name: String = playing.play.name.chars().filter(|c| !c.is_control()).collect();
    // VLC's way to say that the sound is a file of its own.
    let sound = sound.map(|s| format!("#EXTVLCOPT:input-slave={s}\n")).unwrap_or_default();
    tokio::fs::write(&path, format!("#EXTM3U\n#EXTINF:-1,{name}\n{sound}{url}\n")).await.map_err(|e| e.to_string())?;
    crate::file_actions::open_file(&path, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        let ask = |text: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::RANGE, text.parse().unwrap());
            wanted(&headers, 100)
        };
        assert_eq!(ask("bytes=0-"), Some(Ok((0, 99))));
        assert_eq!(ask("bytes=10-19"), Some(Ok((10, 19))));
        assert_eq!(ask("bytes=90-500"), Some(Ok((90, 99))));
        assert_eq!(ask("bytes=-5"), Some(Ok((95, 99))));
        assert_eq!(ask("bytes=100-"), Some(Err(())));
        assert_eq!(ask("bytes=9-3"), Some(Err(())));
        assert_eq!(ask("items=1-2"), None);
        assert_eq!(wanted(&HeaderMap::new(), 100), None);
    }

    #[tokio::test]
    async fn only_a_known_token_gets_an_answer() {
        use tower::ServiceExt;
        let request = axum::http::Request::get("/0123/file").body(Body::empty()).unwrap();
        let response = Arc::new(Player::default()).router().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
