//! YouTube Music, bound to local profiles: each user connects their own
//! cookies, and every search, stream and cache entry is keyed by user id.
//! Nothing a user does with YouTube Music is visible to or reusable by others.

pub mod cookies;
pub mod innertube;

use anyhow::{anyhow, Result};
use axum::{
    body::Body,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use bytes::Bytes;
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;

use crate::config::Config;
use cookies::Cookie;
use innertube::{Account, Song};

pub const ID_PREFIX: &str = "ytm-";
/// googlevideo throttles long un-ranged downloads to real-time speed, but
/// serves small ranges at full speed, so everything is fetched in chunks.
const CHUNK: u64 = 1024 * 1024;
const RESOLVE_TTL: Duration = Duration::from_secs(4 * 3600);
const YTDLP_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone)]
struct Resolved {
    url: String,
    ext: String,
    size: u64,
    at: Instant,
}

pub struct YtmState {
    client: reqwest::Client,
    resolved: Mutex<HashMap<(String, String), Resolved>>,
    downloading: Arc<Mutex<HashSet<(String, String)>>>,
}

impl YtmState {
    pub fn new(proxy: Option<&str>) -> Result<Self> {
        let mut builder = reqwest::Client::builder()
            .user_agent(innertube::USER_AGENT)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30));
        // YouTube is unreachable from some networks; a proxy fixes both the
        // API calls and the audio CDN.
        if let Some(proxy) = proxy.filter(|proxy| !proxy.trim().is_empty()) {
            builder = builder.proxy(reqwest::Proxy::all(proxy)?);
        }
        Ok(Self {
            client: builder.build()?,
            resolved: Mutex::new(HashMap::new()),
            downloading: Arc::new(Mutex::new(HashSet::new())),
        })
    }
}

/// `ytm-<videoId>` -> `<videoId>`, only for well-formed ids. The id ends up in
/// file names and yt-dlp arguments, so anything unexpected is rejected.
pub fn video_id(id: &str) -> Option<&str> {
    let video_id = id.strip_prefix(ID_PREFIX)?;
    let valid = video_id.len() == 11
        && video_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    valid.then_some(video_id)
}

fn content_type(ext: &str) -> &'static str {
    match ext {
        "m4a" | "mp4" => "audio/mp4",
        "webm" => "audio/webm",
        "opus" | "ogg" => "audio/ogg",
        "mp3" => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

// ---------------------------------------------------------------------------
// Per-user connection
// ---------------------------------------------------------------------------

pub async fn load_cookies(db: &SqlitePool, user_id: &str) -> Result<Option<Vec<Cookie>>> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT ytm_cookies_enc FROM users WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    let Some((Some(encrypted),)) = row else {
        return Ok(None);
    };
    let header = crate::auth::decrypt_secret(db, &encrypted).await?;
    Ok(Some(cookies::from_header(&header)))
}

/// Validate pasted cookies against YouTube and store them encrypted.
pub async fn connect(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    input: &str,
) -> Result<Account, ConnectError> {
    let parsed = cookies::parse(input).map_err(|error| ConnectError::Invalid(error.to_string()))?;
    let account = innertube::account(&state.client, &parsed)
        .await
        .map_err(ConnectError::Upstream)?
        .ok_or(ConnectError::NotLoggedIn)?;

    let encrypted = crate::auth::encrypt_secret(db, &cookies::to_header(&parsed))
        .await
        .map_err(ConnectError::Upstream)?;
    let account_json =
        serde_json::to_string(&account).map_err(|error| ConnectError::Upstream(error.into()))?;
    sqlx::query(
        "UPDATE users SET ytm_cookies_enc = ?, ytm_account = ?, ytm_updated_at = ? WHERE user_id = ?",
    )
    .bind(encrypted)
    .bind(account_json)
    .bind(chrono::Utc::now().timestamp())
    .bind(user_id)
    .execute(db)
    .await
    .map_err(|error| ConnectError::Upstream(error.into()))?;

    forget_resolved(state, user_id).await;
    Ok(account)
}

#[derive(Debug)]
pub enum ConnectError {
    Invalid(String),
    NotLoggedIn,
    Upstream(anyhow::Error),
}

/// Remove the user's cookies, cached metadata and cached audio.
pub async fn disconnect(
    state: &YtmState,
    db: &SqlitePool,
    config: &Config,
    user_id: &str,
) -> Result<()> {
    sqlx::query(
        "UPDATE users SET ytm_cookies_enc = NULL, ytm_account = NULL, ytm_updated_at = NULL WHERE user_id = ?",
    )
    .bind(user_id)
    .execute(db)
    .await?;
    purge_user(db, config, user_id).await?;
    forget_resolved(state, user_id).await;
    Ok(())
}

/// Drop cached tracks and files of a user (also used when deleting a user).
pub async fn purge_user(db: &SqlitePool, config: &Config, user_id: &str) -> Result<()> {
    sqlx::query("DELETE FROM ytm_tracks WHERE user_id = ?")
        .bind(user_id)
        .execute(db)
        .await?;
    let dir = user_dir(config, user_id);
    match tokio::fs::remove_dir_all(&dir).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(anyhow!("cannot remove {}: {error}", dir.display())),
    }
}

async fn forget_resolved(state: &YtmState, user_id: &str) {
    state
        .resolved
        .lock()
        .await
        .retain(|(owner, _), _| owner != user_id);
}

pub async fn status(db: &SqlitePool, user_id: &str) -> Result<Value> {
    let row: Option<(Option<String>, Option<String>, Option<i64>)> = sqlx::query_as(
        "SELECT ytm_cookies_enc, ytm_account, ytm_updated_at FROM users WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let Some((Some(_), account, updated_at)) = row else {
        return Ok(json!({ "connected": false, "account": null, "updatedAt": null }));
    };
    let account: Option<Account> = account.and_then(|text| serde_json::from_str(&text).ok());
    Ok(json!({ "connected": true, "account": account, "updatedAt": updated_at }))
}

// ---------------------------------------------------------------------------
// Catalogue
// ---------------------------------------------------------------------------

pub enum Listing {
    Search(String),
    Liked,
}

pub async fn list(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    listing: Listing,
    limit: usize,
) -> Result<Option<Vec<Value>>> {
    let Some(cookies) = load_cookies(db, user_id).await? else {
        return Ok(None);
    };
    let songs = match listing {
        Listing::Search(query) => innertube::search(&state.client, &cookies, &query, limit).await?,
        Listing::Liked => innertube::liked(&state.client, &cookies, limit).await?,
    };
    remember(db, user_id, &songs).await?;
    Ok(Some(songs.iter().map(song_json).collect()))
}

/// Store metadata so stream, cover and scrobble requests can find the song
/// later without asking YouTube again.
async fn remember(db: &SqlitePool, user_id: &str, songs: &[Song]) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    let mut tx = db.begin().await?;
    for song in songs {
        sqlx::query(
            "INSERT INTO ytm_tracks (user_id, video_id, title, artist, album, duration_ms, thumbnail, created_at, last_used_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (user_id, video_id) DO UPDATE SET
                title = excluded.title, artist = excluded.artist, album = excluded.album,
                duration_ms = excluded.duration_ms, thumbnail = excluded.thumbnail",
        )
        .bind(user_id)
        .bind(&song.video_id)
        .bind(&song.title)
        .bind(&song.artist)
        .bind(&song.album)
        .bind(song.duration_secs * 1000)
        .bind(&song.thumbnail)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Сколько треков понадобилось поменять, чтобы лайки совпали с аккаунтом.
pub async fn sync_likes(state: &YtmState, db: &SqlitePool, user_id: &str) -> Result<Option<Value>> {
    let Some(cookies) = load_cookies(db, user_id).await? else {
        return Ok(None);
    };
    let remote = innertube::liked(&state.client, &cookies, 500).await?;
    remember(db, user_id, &remote).await?;

    let remote_ids: HashSet<&str> = remote.iter().map(|song| song.video_id.as_str()).collect();
    let starred: Vec<String> = sqlx::query_scalar(
        "SELECT item_id FROM stars WHERE user_id = ? AND item_type = 'track' AND item_id LIKE 'ytm-%'",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let local_ids: HashSet<&str> = starred
        .iter()
        .filter_map(|item_id| item_id.strip_prefix(ID_PREFIX))
        .collect();

    let (to_add_local, to_push) = like_plan(&remote_ids, &local_ids);

    let now = chrono::Utc::now().timestamp();
    let mut added_local = 0;
    for video_id in to_add_local {
        sqlx::query(
            "INSERT OR IGNORE INTO stars (user_id, item_id, item_type, created_at)
             VALUES (?, ?, 'track', ?)",
        )
        .bind(user_id)
        .bind(format!("{ID_PREFIX}{video_id}"))
        .bind(now)
        .execute(db)
        .await?;
        added_local += 1;
    }

    let mut added_youtube = 0;
    let mut failed = 0;
    for video_id in to_push {
        match innertube::set_like(&state.client, &cookies, video_id, true).await {
            Ok(()) => added_youtube += 1,
            Err(error) => {
                tracing::warn!("YouTube Music: не удалось поставить лайк {video_id}: {error:#}");
                failed += 1;
            }
        }
    }

    Ok(Some(json!({
        "likedOnYouTube": remote_ids.len(),
        "addedLocal": added_local,
        "addedYouTube": added_youtube,
        "failed": failed,
    })))
}

/// Что именно должен поменять обмен лайками: треки, которых нет в профиле,
/// и профильные звёзды, которых нет в аккаунте YouTube.
pub(crate) fn like_plan<'a>(
    remote: &HashSet<&'a str>,
    local: &HashSet<&'a str>,
) -> (Vec<&'a str>, Vec<&'a str>) {
    (
        remote
            .iter()
            .copied()
            .filter(|id| !local.contains(id))
            .collect(),
        local
            .iter()
            .copied()
            .filter(|id| !remote.contains(id))
            .collect(),
    )
}

/// One rating from the panel, forwarded to the connected account.
pub async fn push_like(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
    liked: bool,
) -> Result<()> {
    if let Some(cookies) = load_cookies(db, user_id).await? {
        innertube::set_like(&state.client, &cookies, video_id, liked).await?;
    }
    Ok(())
}

/// Треки YouTube, которые этот профиль уже слушал или находил.
/// Живёт в локальной БД, поэтому доступен без похода в YouTube —
/// это и есть «главная» вкладки YouTube до первого поиска.
pub async fn history(db: &SqlitePool, user_id: &str, limit: usize) -> Result<Vec<Value>> {
    let rows: Vec<(String, String, String, String, i64)> = sqlx::query_as(
        "SELECT video_id, title, artist, album, duration_ms
         FROM ytm_tracks
         WHERE user_id = ?
         ORDER BY last_used_at DESC
         LIMIT ?",
    )
    .bind(user_id)
    .bind(limit as i64)
    .fetch_all(db)
    .await?;

    Ok(rows
        .into_iter()
        .map(|(video_id, title, artist, album, duration_ms)| {
            let id = format!("{ID_PREFIX}{video_id}");
            json!({
                "id": id,
                "parent": "",
                "isDir": false,
                "title": title,
                "album": album,
                "artist": artist,
                "coverArt": id,
                "duration": duration_ms / 1000,
                "suffix": "m4a",
                "contentType": "audio/mp4",
                "isVideo": false,
                "type": "music",
                "source": "ytm",
            })
        })
        .collect())
}

/// Subsonic-shaped track for a known YouTube video, shared by search, history
/// and the Live queue so every client sees the same fields.
pub fn track_json(
    video_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
) -> Value {
    let id = format!("{ID_PREFIX}{video_id}");
    json!({
        "id": id,
        "parent": "",
        "isDir": false,
        "title": title,
        "album": album,
        "artist": artist,
        "coverArt": id,
        "duration": duration_ms / 1000,
        "suffix": "m4a",
        "contentType": "audio/mp4",
        "isVideo": false,
        "type": "music",
        "source": "ytm",
    })
}

fn song_json(song: &Song) -> Value {
    let id = format!("{ID_PREFIX}{}", song.video_id);
    json!({
        "id": id,
        "parent": "",
        "isDir": false,
        "title": song.title,
        "album": song.album,
        "artist": song.artist,
        "coverArt": id,
        "duration": song.duration_secs,
        "suffix": "m4a",
        "contentType": "audio/mp4",
        "isVideo": false,
        "type": "music",
        "source": "ytm",
    })
}

#[derive(Debug, Clone)]
pub struct TrackMeta {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    thumbnail: String,
    file_path: Option<String>,
}

pub async fn track_meta(db: &SqlitePool, user_id: &str, video_id: &str) -> Option<TrackMeta> {
    let row: Option<(String, String, String, i64, String, Option<String>)> = sqlx::query_as(
        "SELECT title, artist, album, duration_ms, thumbnail, file_path
         FROM ytm_tracks WHERE user_id = ? AND video_id = ?",
    )
    .bind(user_id)
    .bind(video_id)
    .fetch_optional(db)
    .await
    .ok()?;
    row.map(
        |(title, artist, album, duration_ms, thumbnail, file_path)| TrackMeta {
            title,
            artist,
            album,
            duration_ms,
            thumbnail,
            file_path,
        },
    )
}

// ---------------------------------------------------------------------------
// Covers
// ---------------------------------------------------------------------------

pub async fn serve_cover(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
) -> Response {
    let Some(meta) = track_meta(db, user_id, video_id).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(url) = reqwest::Url::parse(&meta.thumbnail) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // Only fetch image CDNs: the URL comes from YouTube's response, and this
    // keeps the server from being used to reach arbitrary hosts.
    let host_ok = url.scheme() == "https"
        && url.host_str().is_some_and(|host| {
            host.ends_with(".googleusercontent.com")
                || host.ends_with(".ytimg.com")
                || host == "i.ytimg.com"
        });
    if !host_ok {
        return StatusCode::NOT_FOUND.into_response();
    }

    match state.client.get(url).send().await {
        Ok(response) if response.status().is_success() => {
            let content_type = response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or("image/jpeg")
                .to_string();
            match response.bytes().await {
                Ok(bytes) => (
                    [
                        (header::CONTENT_TYPE, content_type),
                        (header::CACHE_CONTROL, "private, max-age=604800".to_string()),
                    ],
                    bytes,
                )
                    .into_response(),
                Err(_) => StatusCode::BAD_GATEWAY.into_response(),
            }
        }
        _ => StatusCode::BAD_GATEWAY.into_response(),
    }
}

// ---------------------------------------------------------------------------
// Streaming
// ---------------------------------------------------------------------------

fn user_dir(config: &Config, user_id: &str) -> PathBuf {
    Path::new(&config.ytm_cache_dir).join(user_id)
}

pub async fn serve_stream(
    state: &YtmState,
    db: &SqlitePool,
    config: &Config,
    user_id: &str,
    video_id: &str,
    headers: &HeaderMap,
) -> Result<Response, StatusCode> {
    if !config.ytm_enabled {
        return Err(StatusCode::NOT_FOUND);
    }
    // Unknown to this user means "not found", even if another user has it.
    let meta = track_meta(db, user_id, video_id)
        .await
        .ok_or(StatusCode::NOT_FOUND)?;

    sqlx::query("UPDATE ytm_tracks SET last_used_at = ? WHERE user_id = ? AND video_id = ?")
        .bind(chrono::Utc::now().timestamp())
        .bind(user_id)
        .bind(video_id)
        .execute(db)
        .await
        .ok();

    if let Some(path) = meta.file_path.as_deref() {
        let path = Path::new(path);
        if tokio::fs::try_exists(path).await.unwrap_or(false) {
            let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
            return crate::streaming::serve_file(path, content_type(ext), headers).await;
        }
    }

    let cookies = load_cookies(db, user_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::FORBIDDEN)?;
    let resolved = resolve(state, config, user_id, video_id, &cookies)
        .await
        .map_err(|error| {
            tracing::warn!("YouTube Music resolve failed for {video_id}: {error}");
            StatusCode::BAD_GATEWAY
        })?;

    if config.ytm_cache_max_mb > 0 {
        spawn_download(state, db, config, user_id, video_id, &resolved).await;
    }
    Ok(proxy(state, &resolved, headers))
}

async fn resolve(
    state: &YtmState,
    config: &Config,
    user_id: &str,
    video_id: &str,
    cookies: &[Cookie],
) -> Result<Resolved> {
    let key = (user_id.to_string(), video_id.to_string());
    if let Some(found) = state.resolved.lock().await.get(&key) {
        if found.at.elapsed() < RESOLVE_TTL {
            return Ok(found.clone());
        }
    }

    let cookie_file = write_cookie_file(cookies).await?;
    let first = run_ytdlp(config, video_id, Some(&cookie_file)).await;
    tokio::fs::remove_file(&cookie_file).await.ok();

    // Cookies из профиля могут протухнуть (SAPISID легко инвалидируется
    // сменой пароля или выходом из аккаунта). Тогда yt-dlp завершается с
    // ошибкой, хотя публичный трек прекрасно резолвится анонимно. Поэтому
    // вторая попытка — без cookies: пользователь получает звук, а не 502.
    let output = match first {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let reason = stderr
                .trim()
                .lines()
                .next()
                .unwrap_or("exit != 0")
                .to_string();
            if cookies.is_empty() {
                return Err(anyhow!("yt-dlp failed: {}", stderr.trim()));
            }
            tracing::warn!(
                "YouTube Music: cookies профиля не сработали ({reason}); повторяю без cookies"
            );
            let retry = run_ytdlp(config, video_id, None).await?;
            if !retry.status.success() {
                let stderr = String::from_utf8_lossy(&retry.stderr);
                return Err(anyhow!("yt-dlp failed без cookies: {}", stderr.trim()));
            }
            retry
        }
        Err(error) => {
            if cookies.is_empty() {
                return Err(error);
            }
            tracing::warn!(
                "YouTube Music: cookies профиля не сработали ({error}); повторяю без cookies"
            );
            let retry = run_ytdlp(config, video_id, None).await?;
            if !retry.status.success() {
                let stderr = String::from_utf8_lossy(&retry.stderr);
                return Err(anyhow!("yt-dlp failed без cookies: {}", stderr.trim()));
            }
            retry
        }
    };

    #[derive(serde::Deserialize)]
    struct Info {
        url: String,
        ext: String,
        filesize: Option<u64>,
        filesize_approx: Option<u64>,
    }
    let info: Info = serde_json::from_slice(&output.stdout)?;
    let size = match info.filesize {
        Some(size) => size,
        // Approximate sizes break Content-Range; ask the CDN instead.
        None => probe_size(&state.client, &info.url)
            .await
            .or(info.filesize_approx)
            .ok_or_else(|| anyhow!("unknown stream size"))?,
    };

    let resolved = Resolved {
        url: info.url,
        ext: info.ext,
        size,
        at: Instant::now(),
    };
    state.resolved.lock().await.insert(key, resolved.clone());
    Ok(resolved)
}

async fn probe_size(client: &reqwest::Client, url: &str) -> Option<u64> {
    let response = client
        .get(url)
        .header(header::RANGE, "bytes=0-0")
        .send()
        .await
        .ok()?;
    let range = response
        .headers()
        .get(header::CONTENT_RANGE)?
        .to_str()
        .ok()?;
    range.rsplit_once('/')?.1.parse().ok()
}

/// yt-dlp reads cookies only from a file. It lives for one invocation and is
/// readable by the server user only.
/// Один запуск yt-dlp. `cookies` = `None` → анонимный резолв.
async fn run_ytdlp(
    config: &Config,
    video_id: &str,
    cookies: Option<&Path>,
) -> Result<std::process::Output> {
    let mut command = tokio::process::Command::new(&config.ytdlp_path);
    command.args([
        "--quiet",
        "--no-warnings",
        "--no-playlist",
        "--no-cache-dir",
        // Fail fast when the CDN is unreachable instead of hanging the player.
        "--socket-timeout",
        "15",
        "-f",
        "bestaudio[ext=m4a]/bestaudio",
        "-O",
        "%(.{url,ext,filesize,filesize_approx})j",
    ]);
    if let Some(path) = cookies {
        command.arg("--cookies").arg(path);
    }
    if let Some(proxy) = config
        .ytm_proxy
        .as_deref()
        .filter(|proxy| !proxy.trim().is_empty())
    {
        command.arg("--proxy").arg(proxy);
    }
    command.arg(format!("https://music.youtube.com/watch?v={video_id}"));
    command.kill_on_drop(true);

    tokio::time::timeout(YTDLP_TIMEOUT, command.output())
        .await
        .map_err(|_| anyhow!("yt-dlp timed out"))?
        .map_err(|error| anyhow!("cannot run {}: {error}", config.ytdlp_path))
}

async fn write_cookie_file(cookies: &[Cookie]) -> Result<PathBuf> {
    let path =
        std::env::temp_dir().join(format!("rustream-ytm-{}.txt", crate::auth::random_hex(12)));
    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create_new(true).mode(0o600);
    let mut file = options.open(&path).await?;
    file.write_all(cookies::to_netscape(cookies).as_bytes())
        .await?;
    file.flush().await?;
    Ok(path)
}

async fn fetch_chunk(client: &reqwest::Client, url: &str, start: u64, end: u64) -> Result<Bytes> {
    let response = client
        .get(url)
        .header(header::RANGE, format!("bytes={start}-{end}"))
        .send()
        .await?;
    if response.status() != StatusCode::PARTIAL_CONTENT && response.status() != StatusCode::OK {
        return Err(anyhow!("upstream returned {}", response.status()));
    }
    Ok(response.bytes().await?)
}

/// Serve the requested byte range by fetching it from the CDN in chunks.
fn proxy(state: &YtmState, resolved: &Resolved, headers: &HeaderMap) -> Response {
    let size = resolved.size;
    let requested = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
        .map(|value| crate::streaming::parse_range(value, size));
    let (start, end, partial) = match requested {
        Some(Some((start, end))) => (start, end, true),
        Some(None) => {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{size}"))
                .body(Body::empty())
                .unwrap_or_else(|_| StatusCode::RANGE_NOT_SATISFIABLE.into_response());
        }
        None => (0, size.saturating_sub(1), false),
    };

    let client = state.client.clone();
    let url = resolved.url.clone();
    let stream = futures_util::stream::unfold(start, move |position| {
        let client = client.clone();
        let url = url.clone();
        async move {
            if position > end {
                return None;
            }
            let chunk_end = (position + CHUNK - 1).min(end);
            match fetch_chunk(&client, &url, position, chunk_end).await {
                Ok(bytes) if !bytes.is_empty() => {
                    let next = position + bytes.len() as u64;
                    Some((Ok::<Bytes, std::io::Error>(bytes), next))
                }
                Ok(_) => None,
                Err(error) => Some((Err(std::io::Error::other(error.to_string())), end + 1)),
            }
        }
    });

    let mut builder = Response::builder()
        .header(header::CONTENT_TYPE, content_type(&resolved.ext))
        .header(header::CONTENT_LENGTH, end - start + 1)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-cache");
    builder = if partial {
        builder
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"))
    } else {
        builder.status(StatusCode::OK)
    };
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn spawn_download(
    state: &YtmState,
    db: &SqlitePool,
    config: &Config,
    user_id: &str,
    video_id: &str,
    resolved: &Resolved,
) {
    let key = (user_id.to_string(), video_id.to_string());
    if !state.downloading.lock().await.insert(key.clone()) {
        return;
    }
    let dir = user_dir(config, user_id);
    let target = dir.join(format!("{video_id}.{}", resolved.ext));
    let client = state.client.clone();
    let resolved = resolved.clone();
    let db = db.clone();
    let max_bytes = config.ytm_cache_max_mb * 1024 * 1024;
    let cache_dir = PathBuf::from(&config.ytm_cache_dir);
    let downloading = state.downloading.clone();

    tokio::spawn(async move {
        let result = download(&client, &resolved, &dir, &target).await;
        match result {
            Ok(written) => {
                let path = target.to_string_lossy().to_string();
                let saved = sqlx::query(
                    "UPDATE ytm_tracks SET file_path = ?, file_size = ? WHERE user_id = ? AND video_id = ?",
                )
                .bind(&path)
                .bind(written as i64)
                .bind(&key.0)
                .bind(&key.1)
                .execute(&db)
                .await;
                if let Err(error) = saved {
                    tracing::warn!("Cannot record cached YouTube Music file: {error}");
                }
                if let Err(error) = evict(&db, &cache_dir, max_bytes).await {
                    tracing::warn!("YouTube Music cache eviction failed: {error}");
                }
            }
            Err(error) => tracing::warn!("YouTube Music download of {} failed: {error}", key.1),
        }
        downloading.lock().await.remove(&key);
    });
}

async fn download(
    client: &reqwest::Client,
    resolved: &Resolved,
    dir: &Path,
    target: &Path,
) -> Result<u64> {
    tokio::fs::create_dir_all(dir).await?;
    let partial = target.with_extension("part");
    let mut file = tokio::fs::File::create(&partial).await?;
    let mut position = 0;
    while position < resolved.size {
        let end = (position + CHUNK - 1).min(resolved.size - 1);
        let bytes = match fetch_chunk(client, &resolved.url, position, end).await {
            Ok(bytes) if !bytes.is_empty() => bytes,
            Ok(_) => break,
            Err(error) => {
                tokio::fs::remove_file(&partial).await.ok();
                return Err(error);
            }
        };
        file.write_all(&bytes).await?;
        position += bytes.len() as u64;
    }
    file.flush().await?;
    drop(file);
    if position != resolved.size {
        tokio::fs::remove_file(&partial).await.ok();
        return Err(anyhow!(
            "short download: {position} of {} bytes",
            resolved.size
        ));
    }
    tokio::fs::rename(&partial, target).await?;
    Ok(position)
}

/// Keep the cache under `max_bytes`, removing the least recently played files.
async fn evict(db: &SqlitePool, cache_dir: &Path, max_bytes: u64) -> Result<()> {
    let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT user_id, video_id, file_path, file_size FROM ytm_tracks
         WHERE file_path IS NOT NULL ORDER BY last_used_at DESC",
    )
    .fetch_all(db)
    .await?;

    let mut total: u64 = 0;
    for (user_id, video_id, path, size) in rows {
        total += size.max(0) as u64;
        if total <= max_bytes {
            continue;
        }
        let path = PathBuf::from(path);
        // Never delete outside the cache directory, whatever the DB says.
        if path.starts_with(cache_dir) {
            tokio::fs::remove_file(&path).await.ok();
        }
        sqlx::query("UPDATE ytm_tracks SET file_path = NULL, file_size = NULL WHERE user_id = ? AND video_id = ?")
            .bind(&user_id)
            .bind(&video_id)
            .execute(db)
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// End-to-end check of the parts that touch the real CDN. Needs network
    /// access and yt-dlp: `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore = "needs network and yt-dlp"]
    async fn resolves_proxies_and_caches_real_audio() {
        let config = Config {
            ytdlp_path: "yt-dlp".into(),
            ..Config::default()
        };
        let state = YtmState::new(None).unwrap();
        let resolved = resolve(&state, &config, "u", "9RfVp-GhKfs", &[])
            .await
            .unwrap();
        assert!(resolved.size > 100_000, "size {}", resolved.size);

        let mut headers = HeaderMap::new();
        headers.insert(header::RANGE, "bytes=0-1023".parse().unwrap());
        let response = proxy(&state, &resolved, &headers);
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_RANGE)
                .and_then(|value| value.to_str().ok()),
            Some(format!("bytes 0-1023/{}", resolved.size).as_str())
        );
        let head = axum::body::to_bytes(response.into_body(), 8192)
            .await
            .unwrap();
        assert_eq!(head.len(), 1024);

        // A range far past the first chunk, to prove chunk chaining works.
        let start = resolved.size - 2048;
        headers.insert(
            header::RANGE,
            format!("bytes={start}-{}", resolved.size - 1)
                .parse()
                .unwrap(),
        );
        let response = proxy(&state, &resolved, &headers);
        let tail = axum::body::to_bytes(response.into_body(), 8192)
            .await
            .unwrap();
        assert_eq!(tail.len(), 2048);

        let dir =
            std::env::temp_dir().join(format!("rustream-test-{}", crate::auth::random_hex(6)));
        let target = dir.join(format!("cache.{}", resolved.ext));
        let written = download(&state.client, &resolved, &dir, &target)
            .await
            .unwrap();
        assert_eq!(written, resolved.size);
        assert_eq!(
            tokio::fs::metadata(&target).await.unwrap().len(),
            resolved.size
        );
        tokio::fs::remove_dir_all(&dir).await.ok();
    }

    #[test]
    fn video_id_validation() {
        assert_eq!(video_id("ytm-9RfVp-GhKfs"), Some("9RfVp-GhKfs"));
        assert_eq!(video_id("ytm-../../etc/x"), None);
        assert_eq!(video_id("ytm-short"), None);
        assert_eq!(video_id("9RfVp-GhKfs"), None);
        assert_eq!(video_id("ytm-abc.def/ghi"), None);
    }

    #[test]
    fn like_plan_adds_both_directions() {
        let remote: HashSet<&str> = ["aaa", "bbb", "ccc"].into_iter().collect();
        let local: HashSet<&str> = ["bbb", "ccc", "ddd"].into_iter().collect();
        let (mut to_add_local, mut to_push) = like_plan(&remote, &local);
        to_add_local.sort_unstable();
        to_push.sort_unstable();
        assert_eq!(to_add_local, vec!["aaa"]);
        assert_eq!(to_push, vec!["ddd"]);
    }

    #[test]
    fn like_plan_is_empty_when_likes_match() {
        let both: HashSet<&str> = ["aaa", "bbb"].into_iter().collect();
        let (to_add_local, to_push) = like_plan(&both, &both);
        assert!(to_add_local.is_empty());
        assert!(to_push.is_empty());
    }
}
