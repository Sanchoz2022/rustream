//! ListenBrainz целиком на стороне сервера: клиенты (Tempus, Feishin, WebUI)
//! шлют только стандартный OpenSubsonic /rest/scrobble, а сервер сам разводит
//! прослушивания по пользователям — через личные токены каждого профиля либо
//! через общий сервисный токен для рекомендаций.
//!
//! Три роли этого модуля:
//! 1. API-клиент (submit-listens, validate-token, createdfor, lb-radio);
//! 2. воркер очереди скробблов (доставка с ретраями и бэкоффом на 429);
//! 3. воркер рекомендаций (плейлисты createdfor + lb-radio, резолв треков
//!    в локальную фонотеку или YouTube Music через теневую БД).

// Строки очереди читаются кортежами, как и в остальном коде проекта.
#![allow(clippy::type_complexity)]

use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

use crate::config::Config;
use crate::AppState;

const JSPF_PLAYLIST_EXT: &str = "https://musicbrainz.org/doc/jspf#playlist";
const JSPF_TRACK_EXT: &str = "https://musicbrainz.org/doc/jspf#track";
const RECORDING_URL_PREFIX: &str = "https://musicbrainz.org/recording/";
const PLIST_URL_PREFIX: &str = "https://listenbrainz.org/playlist/";

/// Сколько скробблов отправляется одним запросом submit-listens
/// (лимит LB — 1000, но мелкие батчи переживают сетевые сбои дешевле).
const IMPORT_BATCH: usize = 50;
/// Сколько треков виртуального плейлиста резолвим и храним.
const PLAYLIST_SIZE: usize = 50;

// ---------------------------------------------------------------------------
// Модель данных
// ---------------------------------------------------------------------------

/// Трек в терминах ListenBrainz: ровно то, что нужно и для скроббла, и для
/// резолва в локальную библиотеку / YouTube Music.
#[derive(Debug, Clone)]
pub struct LbTrack {
    pub artist: String,
    pub title: String,
    /// Название релиза из JSPF (для будущего улучшенного матчинга).
    #[allow(dead_code)]
    pub album: String,
    pub mbid: Option<String>,
    /// Длительность в мс (LB присылает её для большинства треков).
    #[allow(dead_code)]
    pub duration_ms: i64,
    /// Отдельные артист-кредиты из JSPF-расширения («French 79 feat. Sarah
    /// Rebecca» → ["French 79", "Sarah Rebecca"]): точнее для матчинга.
    pub artists: Vec<String>,
}

impl LbTrack {
    /// Первичный артист для промптов и матчинга.
    pub fn primary_artist(&self) -> &str {
        self.artists
            .first()
            .map(String::as_str)
            .filter(|name| !name.trim().is_empty())
            .unwrap_or(&self.artist)
    }
}

/// Ссылка на плейлист, созданный для пользователя (без треков).
#[derive(Debug, Clone)]
pub struct LbPlaylistRef {
    pub mbid: String,
    pub title: String,
    /// algorithm_metadata.source_patch: daily-jams / weekly-jams /
    /// weekly-exploration / …
    pub patch: String,
}

/// Один listen для submit-listens.
#[derive(Debug, Clone)]
pub struct LbListen {
    pub artist: String,
    pub title: String,
    pub album: String,
    pub mbid: Option<String>,
    pub duration_ms: i64,
    pub listened_at: i64,
}

/// Ошибки LB с разной стратегией ретрая.
#[derive(Debug)]
pub enum LbError {
    /// 429: ждём до X-RateLimit-Reset и повторяем.
    RateLimited { retry_after: Duration },
    /// 401/403: токен неверный — ретраить бессмысленно.
    Unauthorized(String),
    /// Другие 4xx: батч некорректен — отправляемый кусок надо выбросить.
    Rejected(String),
    /// Сеть/5xx: просто повторить позже.
    Transient(String),
}

impl std::fmt::Display for LbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LbError::RateLimited { retry_after } => {
                write!(f, "rate limited (retry in {}s)", retry_after.as_secs())
            }
            LbError::Unauthorized(message) => write!(f, "unauthorized: {message}"),
            LbError::Rejected(message) => write!(f, "rejected: {message}"),
            LbError::Transient(message) => write!(f, "transient: {message}"),
        }
    }
}

impl std::error::Error for LbError {}

// ---------------------------------------------------------------------------
// HTTP-клиент
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct LbClient {
    http: reqwest::Client,
    base: String,
}

impl LbClient {
    pub fn new(base: &str) -> Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .user_agent("rustream/0.1 (https://github.com/rustream)")
                .build()?,
            base: base.trim_end_matches('/').to_string(),
        })
    }

    async fn get(
        &self,
        path: &str,
        token: Option<&str>,
    ) -> Result<(Value, reqwest::StatusCode), LbError> {
        let mut request = self.http.get(format!("{}{}", self.base, path));
        if let Some(token) = token {
            request = request.header("Authorization", format!("Token {token}"));
        }
        let response = request
            .send()
            .await
            .map_err(|error| LbError::Transient(error.to_string()))?;
        let status = response.status();
        let body: Value = response
            .json()
            .await
            .map_err(|error| LbError::Transient(format!("bad JSON from {path}: {error}")))?;
        Ok((body, status))
    }

    async fn post_listens(&self, token: &str, body: Value) -> Result<(), LbError> {
        let response = self
            .http
            .post(format!("{}/1/submit-listens", self.base))
            .header("Authorization", format!("Token {token}"))
            .json(&body)
            .send()
            .await
            .map_err(|error| LbError::Transient(error.to_string()))?;

        let status = response.status();
        // X-RateLimit-Reset — unix-время окна; читаем ДО разбора тела, потому
        // что .json() забирает response себе.
        let reset = response
            .headers()
            .get("x-ratelimit-reset")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<i64>().ok());
        if status.is_success() {
            return Ok(());
        }
        let message = response
            .json::<Value>()
            .await
            .ok()
            .and_then(|value| value["error"].as_str().map(str::to_string))
            .unwrap_or_else(|| format!("HTTP {status}"));

        if status.as_u16() == 429 {
            let now = chrono::Utc::now().timestamp();
            let seconds = reset
                .map(|reset| (reset - now).max(1))
                .unwrap_or(30)
                .min(300);
            return Err(LbError::RateLimited {
                retry_after: Duration::from_secs(seconds as u64),
            });
        }
        match status.as_u16() {
            401 | 403 => Err(LbError::Unauthorized(message)),
            400 | 404 | 422 => Err(LbError::Rejected(message)),
            _ => Err(LbError::Transient(format!("HTTP {status}: {message}"))),
        }
    }

    /// Проверить пользовательский токен; `Ok(Some(username))` — токен живой,
    /// ник нужен для createdfor и lb-radio промптов.
    pub async fn validate_token(&self, token: &str) -> Result<Option<String>> {
        let (body, status) = self
            .get("/1/validate-token", Some(token))
            .await
            .map_err(|error| anyhow!("validate-token: {error}"))?;
        if status.as_u16() == 401 || body["valid"].as_bool() != Some(true) {
            return Ok(None);
        }
        let username = body["musicbrainz_id"]
            .as_str()
            .or_else(|| body["user_name"].as_str())
            .map(str::to_string);
        Ok(username)
    }

    /// playing_now: не пишется в историю, показывается «сейчас слушает».
    pub async fn playing_now(&self, token: &str, listen: &LbListen) -> Result<(), LbError> {
        let body = json!({
            "listen_type": "playing_now",
            "payload": [listen_metadata(listen, false)]
        });
        self.post_listens(token, body).await
    }

    /// Партия фактов прослушивания: один трек — single, несколько — import.
    pub async fn submit_listens(&self, token: &str, listens: &[LbListen]) -> Result<(), LbError> {
        if listens.is_empty() {
            return Ok(());
        }
        let payload: Vec<Value> = listens
            .iter()
            .map(|listen| listen_metadata(listen, true))
            .collect();
        let listen_type = if listens.len() == 1 {
            "single"
        } else {
            "import"
        };
        let body = json!({ "listen_type": listen_type, "payload": payload });
        self.post_listens(token, body).await
    }

    /// Плейлисты, созданные для пользователя ботами ListenBrainz
    /// (Daily Jams, Weekly Jams, Weekly Exploration). Публичный эндпоинт.
    pub async fn createdfor(&self, lb_username: &str) -> Result<Vec<LbPlaylistRef>> {
        let (body, status) = self
            .get(
                &format!(
                    "/1/user/{}/playlists/createdfor?count=25",
                    urlencode(lb_username)
                ),
                None,
            )
            .await
            .map_err(|error| anyhow!("createdfor: {error}"))?;
        if status.as_u16() == 404 {
            return Err(anyhow!("ListenBrainz user {} not found", lb_username));
        }
        Ok(parse_createdfor(&body))
    }

    /// Треки конкретного плейлиста (JSPF с расширением MusicBrainz).
    pub async fn playlist_tracks(&self, mbid: &str) -> Result<Vec<LbTrack>> {
        let (body, status) = self
            .get(&format!("/1/playlist/{}", urlencode(mbid)), None)
            .await
            .map_err(|error| anyhow!("playlist: {error}"))?;
        if status.as_u16() == 404 {
            return Err(anyhow!("Playlist {mbid} not found"));
        }
        Ok(parse_jspf_tracks(
            body.pointer("/playlist/track").unwrap_or(&Value::Null),
        ))
    }

    /// LB Radio: промпт `artist:(…)` / `recs:<user>::unlistened`, режим
    /// easy/medium/hard. Требует токен (любого пользователя LB).
    pub async fn radio(
        &self,
        token: &str,
        prompt: &str,
        mode: &str,
        count: usize,
    ) -> Result<Vec<LbTrack>, LbError> {
        let path = format!(
            "/1/explore/lb-radio?prompt={}&mode={}&count={}",
            urlencode(prompt),
            urlencode(mode),
            count
        );
        let (body, status) = self.get(&path, Some(token)).await?;
        if !status.is_success() {
            let message = body["error"].as_str().unwrap_or("unknown error");
            return Err(match status.as_u16() {
                401 | 403 => LbError::Unauthorized(message.to_string()),
                400 => LbError::Rejected(format!("{message} (prompt: {prompt})")),
                _ => LbError::Transient(format!("HTTP {status}: {message}")),
            });
        }
        Ok(parse_jspf_tracks(
            body.pointer("/payload/jspf/playlist/track")
                .unwrap_or(&Value::Null),
        ))
    }
}

fn listen_metadata(listen: &LbListen, with_time: bool) -> Value {
    let mut additional = json!({ "submission_client": "rustream" });
    if listen.duration_ms > 0 {
        additional["duration_ms"] = json!(listen.duration_ms);
    }
    if let Some(mbid) = listen.mbid.as_deref().filter(|mbid| !mbid.is_empty()) {
        additional["recording_mbid"] = json!(mbid);
    }
    let mut payload = json!({
        "track_metadata": {
            "artist_name": listen.artist,
            "track_name": listen.title,
            "release_name": if listen.album.is_empty() { Value::Null } else { json!(listen.album) },
            "additional_info": additional,
        }
    });
    if with_time {
        payload["listened_at"] = json!(listen.listened_at);
    }
    payload
}

// ---------------------------------------------------------------------------
// Разбор ответов (fixtures из реального API — см. тесты)
// ---------------------------------------------------------------------------

fn mbid_from_url(url: &str, prefix: &str) -> Option<String> {
    url.strip_prefix(prefix)
        .map(|rest| rest.trim_end_matches('/').to_string())
        .filter(|rest| !rest.is_empty())
}

/// `{"playlists": [{"playlist": {"identifier": "…/playlist/<mbid>", "title":
/// "Daily Jams for rob, …", "extension": {…source_patch: "daily-jams"}}}]}`
pub fn parse_createdfor(value: &Value) -> Vec<LbPlaylistRef> {
    value["playlists"]
        .as_array()
        .map(|playlists| {
            playlists
                .iter()
                .filter_map(|item| {
                    let playlist = &item["playlist"];
                    let identifier = playlist["identifier"].as_str()?;
                    let mbid = mbid_from_url(identifier, PLIST_URL_PREFIX)?;
                    let patch = playlist["extension"][JSPF_PLAYLIST_EXT]["additional_metadata"]
                        ["algorithm_metadata"]["source_patch"]
                        .as_str()
                        .unwrap_or("")
                        .to_string();
                    Some(LbPlaylistRef {
                        mbid,
                        title: playlist["title"]
                            .as_str()
                            .unwrap_or("ListenBrainz")
                            .to_string(),
                        patch,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// JSPF-треки: `{"title", "creator", "album", "duration", "identifier":
/// ["https://musicbrainz.org/recording/<mbid>"], "extension": {…artists…}}`.
pub fn parse_jspf_tracks(tracks: &Value) -> Vec<LbTrack> {
    tracks
        .as_array()
        .map(|items| items.iter().filter_map(parse_jspf_track).collect())
        .unwrap_or_default()
}

fn parse_jspf_track(item: &Value) -> Option<LbTrack> {
    let title = item["title"].as_str()?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let extension = &item["extension"][JSPF_TRACK_EXT];
    let credit_artists: Vec<String> = extension["additional_metadata"]["artists"]
        .as_array()
        .map(|artists| {
            artists
                .iter()
                .filter_map(|artist| {
                    artist["artist_credit_name"]
                        .as_str()
                        .map(|name| name.trim().to_string())
                        .filter(|name| !name.is_empty())
                })
                .collect()
        })
        .unwrap_or_default();
    let creator = item["creator"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| credit_artists.first().map(String::as_str).unwrap_or(""))
        .to_string();
    if creator.is_empty() {
        return None;
    }
    let mbid = item["identifier"]
        .as_array()
        .and_then(|ids| ids.first())
        .and_then(|id| id.as_str())
        .or_else(|| item["identifier"].as_str())
        .and_then(|url| mbid_from_url(url, RECORDING_URL_PREFIX));
    Some(LbTrack {
        title,
        artist: creator,
        album: item["album"].as_str().unwrap_or("").to_string(),
        mbid,
        duration_ms: item["duration"].as_i64().unwrap_or(0),
        artists: credit_artists,
    })
}

/// Промпт lb-radio для списка артистов: `artist:(A, B)`. Кавычки и скобки в
/// названиях вырезаем — синтаксис промпта их не экранирует.
pub fn artist_prompt(artists: &[&str]) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    for artist in artists {
        let name = artist
            .replace(['(', ')', '"', ','], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !name.is_empty() && !names.iter().any(|known| known.eq_ignore_ascii_case(&name)) {
            names.push(name);
        }
        if names.len() == 10 {
            break;
        }
    }
    if names.is_empty() {
        return None;
    }
    Some(format!("artist:({})", names.join(", ")))
}

fn urlencode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Очередь скробблов: воркер доставки
// ---------------------------------------------------------------------------

/// Фоновая выгрузка несинхронизированных скробблов. Запускается один раз из
/// main.rs; ошибки не прерывают цикл — очередь переживает лежащий LB.
pub async fn run_sync_worker(state: Arc<RwLock<AppState>>) {
    loop {
        let period = {
            let app = state.read().await;
            app.config.scrobble_sync_secs.clamp(10, 3600)
        };
        tokio::time::sleep(Duration::from_secs(period)).await;
        if let Err(error) = sync_pending(&state).await {
            tracing::warn!("ListenBrainz sync error: {error:#}");
        }
    }
}

async fn sync_pending(state: &Arc<RwLock<AppState>>) -> Result<()> {
    let (db, config) = {
        let app = state.read().await;
        (app.db.clone(), app.config.clone())
    };
    let client = LbClient::new(&config.listenbrainz_url)?;

    // Только пользователи с токеном и включённым скробблингом. Порядок по
    // played_at важен: LB ждёт монотонную историю внутри одного батча.
    let rows: Vec<(
        i64,
        String,
        String,
        String,
        String,
        String,
        Option<String>,
        i64,
        i64,
    )> = sqlx::query_as(
        "SELECT s.id, s.user_id, s.artist, s.title, s.album, s.track_id, s.mbid, s.played_at,
                s.duration_ms
             FROM scrobbles s
             JOIN users u ON u.user_id = s.user_id
             WHERE s.synced_to_lb = 0
               AND u.listenbrainz_token IS NOT NULL
               AND u.scrobble_enabled = 1
               AND (u.scrobble_ytm = 1 OR s.track_id NOT LIKE ?)
             ORDER BY s.user_id, s.played_at ASC
             LIMIT 2000",
    )
    .bind(format!("{}%", crate::ytm::ID_PREFIX))
    .fetch_all(&db)
    .await
    .unwrap_or_default();

    let mut by_user: BTreeMap<
        String,
        Vec<(
            i64,
            String,
            String,
            String,
            String,
            Option<String>,
            i64,
            i64,
        )>,
    > = BTreeMap::new();
    for (id, user_id, artist, title, album, track_id, mbid, played_at, duration_ms) in rows {
        by_user.entry(user_id).or_default().push((
            id,
            artist,
            title,
            album,
            track_id,
            mbid,
            played_at,
            duration_ms,
        ));
    }

    for (user_id, items) in by_user {
        let token: Option<String> = sqlx::query_scalar::<_, Option<String>>(
            "SELECT listenbrainz_token FROM users WHERE user_id = ? AND scrobble_enabled = 1",
        )
        .bind(&user_id)
        .fetch_optional(&db)
        .await
        .ok()
        .flatten()
        .flatten();
        let Some(token) = token else { continue };

        for chunk in items.chunks(IMPORT_BATCH) {
            let listens: Vec<LbListen> = chunk
                .iter()
                .map(
                    |(_, artist, title, album, _track_id, mbid, played_at, duration_ms)| LbListen {
                        artist: artist.clone(),
                        title: title.clone(),
                        album: album.clone(),
                        mbid: mbid.clone(),
                        duration_ms: *duration_ms,
                        listened_at: *played_at,
                    },
                )
                .collect();
            let ids: Vec<i64> = chunk.iter().map(|(id, ..)| *id).collect();

            match client.submit_listens(&token, &listens).await {
                Ok(()) => mark_synced(&db, &ids, 1).await,
                Err(LbError::RateLimited { retry_after }) => {
                    tracing::warn!(
                        "ListenBrainz 429 for {user_id}: {}s backoff",
                        retry_after.as_secs()
                    );
                    tokio::time::sleep(retry_after.min(Duration::from_secs(90))).await;
                    // Одна попытка после бэкоффа; если снова 429 — до следующего цикла.
                    if let Err(error) = client.submit_listens(&token, &listens).await {
                        tracing::warn!("ListenBrainz retry failed for {user_id}: {error}");
                        if matches!(error, LbError::Rejected(_)) {
                            mark_synced(&db, &ids, 1).await;
                        }
                        break;
                    }
                    mark_synced(&db, &ids, 1).await;
                }
                Err(LbError::Unauthorized(message)) => {
                    tracing::warn!(
                        "ListenBrainz token of {user_id} rejected ({message}); \
                         scrobbles stay queued until a fresh token is saved"
                    );
                    break;
                }
                Err(LbError::Rejected(message)) => {
                    // «Отравленный» батч (например, битый listened_at) не должен
                    // вечно блокировать очередь — фиксируем и идём дальше.
                    tracing::warn!("ListenBrainz rejected batch for {user_id}: {message}");
                    mark_synced(&db, &ids, 1).await;
                }
                Err(LbError::Transient(message)) => {
                    tracing::warn!("ListenBrainz unavailable, will retry: {message}");
                    break;
                }
            }
        }
    }
    Ok(())
}

async fn mark_synced(db: &SqlitePool, ids: &[i64], value: i64) {
    for id in ids {
        sqlx::query("UPDATE scrobbles SET synced_to_lb = ? WHERE id = ?")
            .bind(value)
            .bind(id)
            .execute(db)
            .await
            .ok();
    }
}

// ---------------------------------------------------------------------------
// Рекомендации: воркер и резолв треков
// ---------------------------------------------------------------------------

const SYNC_KINDS: [(&str, &str); 4] = [
    ("daily-jams", "LB: Daily Jams"),
    ("weekly-jams", "LB: Weekly Jams"),
    ("weekly-exploration", "LB: Weekly Exploration"),
    ("unlistened", "LB: Непрослушанный микс"),
];

/// Каждые 15 минут проверяем, чьи подборки устарели (recs_refresh_hours),
/// и обновляем их по одному пользователю без штурма ListenBrainz.
pub async fn run_recs_worker(state: Arc<RwLock<AppState>>) {
    tokio::time::sleep(Duration::from_secs(20)).await;
    loop {
        if let Err(error) = refresh_stale(&state).await {
            tracing::warn!("ListenBrainz recommendations error: {error:#}");
        }
        tokio::time::sleep(Duration::from_secs(15 * 60)).await;
    }
}

async fn refresh_stale(state: &Arc<RwLock<AppState>>) -> Result<()> {
    let (db, config) = {
        let app = state.read().await;
        (app.db.clone(), app.config.clone())
    };
    let horizon = chrono::Utc::now().timestamp() - (config.recs_refresh_hours.max(1) as i64) * 3600;

    // Пользователи, у кого плейлисты отсутствуют или старше горизонта.
    let users: Vec<(String, String)> = sqlx::query_as(
        "SELECT u.user_id, u.username FROM users u
         WHERE (u.listenbrainz_token IS NOT NULL OR ?1 IS NOT NULL)
           AND NOT EXISTS (
               SELECT 1 FROM lb_playlists p
               WHERE p.user_id = u.user_id AND p.updated_at > ?2
           )",
    )
    .bind(config.listenbrainz_service_token.as_deref())
    .bind(horizon)
    .fetch_all(&db)
    .await?;

    for (user_id, _username) in users {
        if !try_start_refresh(state, &user_id).await {
            continue;
        }
        spawn_refresh(state.clone(), user_id);
    }
    Ok(())
}

/// Фоновое обновление подборок одного пользователя по требованию (например,
/// из getPlaylists), если они старше horizon_secs. Никогда не блокирует
/// вызывающего и не запускает вторую задачу для того же пользователя.
pub async fn refresh_in_background(state: Arc<RwLock<AppState>>, user_id: &str, horizon_secs: i64) {
    let (db, config) = {
        let app = state.read().await;
        (app.db.clone(), app.config.clone())
    };
    // Без личного токена и без сервисного обновлять нечего.
    let own_token: Option<Option<String>> = sqlx::query_scalar::<_, Option<String>>(
        "SELECT listenbrainz_token FROM users WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .ok()
    .flatten();
    if own_token.flatten().is_none() && config.listenbrainz_service_token.is_none() {
        return;
    }
    let fresh: Option<i64> = sqlx::query_as::<_, (Option<i64>,)>(
        "SELECT MAX(updated_at) FROM lb_playlists WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_optional(&db)
    .await
    .unwrap_or(None)
    .and_then(|(updated,)| updated);
    let now = chrono::Utc::now().timestamp();
    let stale = fresh
        .map(|updated| updated < now - horizon_secs)
        .unwrap_or(true);
    if !stale {
        return;
    }
    if !try_start_refresh(&state, user_id).await {
        return;
    }
    spawn_refresh(state, user_id.to_string());
}

fn spawn_refresh(state: Arc<RwLock<AppState>>, user_id: String) {
    tokio::spawn(async move {
        if let Err(error) = refresh_user(&state, &user_id).await {
            tracing::warn!("ListenBrainz refresh for {user_id} failed: {error:#}");
        }
        let app = state.read().await;
        app.lb_refreshing.lock().await.remove(&user_id);
    });
}

/// Вызывается и по запросу из getPlaylists: обновить подборки, если они
/// протухли сильнее 30 минут. Возвращает true, если задачу взяли на себя.
pub async fn try_start_refresh(state: &Arc<RwLock<AppState>>, user_id: &str) -> bool {
    let app = state.read().await;
    let mut refreshing = app.lb_refreshing.lock().await;
    if refreshing.contains(user_id) {
        return false;
    }
    refreshing.insert(user_id.to_string());
    true
}

async fn refresh_user(state: &Arc<RwLock<AppState>>, user_id: &str) -> Result<()> {
    let (db, config, ytm) = {
        let app = state.read().await;
        (app.db.clone(), app.config.clone(), app.ytm.clone())
    };
    let client = LbClient::new(&config.listenbrainz_url)?;
    let row: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT lb_username, listenbrainz_token FROM users WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&db)
            .await?;
    let Some((lb_username, token)) = row else {
        return Ok(());
    };

    if let Some(token) = token.filter(|token| !token.is_empty()) {
        // Сценарий 1: у пользователя свой аккаунт ListenBrainz.
        let username = match lb_username.filter(|name| !name.is_empty()) {
            Some(username) => username,
            None => {
                // Ник потерялся — восстанавливаем через validate-token.
                match client.validate_token(&token).await {
                    Ok(Some(username)) => {
                        sqlx::query("UPDATE users SET lb_username = ? WHERE user_id = ?")
                            .bind(&username)
                            .bind(user_id)
                            .execute(&db)
                            .await
                            .ok();
                        username
                    }
                    _ => {
                        return Err(anyhow!("no lb_username and token check failed"));
                    }
                }
            }
        };

        for reference in client.createdfor(&username).await? {
            let Some((kind, name)) = SYNC_KINDS
                .iter()
                .find(|(patch, _)| *patch == reference.patch)
                .map(|(patch, name)| (*patch, *name))
            else {
                continue;
            };
            let tracks = client.playlist_tracks(&reference.mbid).await?;
            let resolved = resolve_tracks(&config, &ytm, &db, &tracks, None).await;
            save_playlist(
                &db,
                user_id,
                kind,
                name,
                &reference.title,
                &reference.mbid,
                resolved,
            )
            .await?;
        }

        let tracks = client
            .radio(
                &token,
                &format!("recs:{}::unlistened", username),
                "medium",
                PLAYLIST_SIZE,
            )
            .await
            .map_err(|error| anyhow!("unlistened radio: {error}"))?;
        let resolved = resolve_tracks(&config, &ytm, &db, &tracks, None).await;
        save_playlist(
            &db,
            user_id,
            "unlistened",
            "LB: Непрослушанный микс",
            "Персональные рекомендации ListenBrainz, которых нет в вашей истории",
            &format!("recs:{username}::unlistened"),
            resolved,
        )
        .await?;
    } else if let Some(service_token) = config.listenbrainz_service_token.as_deref() {
        // Сценарий 2: аккаунта LB нет — локальная история + сервисный токен.
        let artists = top_artists(&db, user_id, 10, 45).await;
        if artists.is_empty() {
            return Ok(());
        }
        let artist_refs: Vec<&str> = artists.iter().map(String::as_str).collect();
        let Some(prompt) = artist_prompt(&artist_refs) else {
            return Ok(());
        };
        let tracks = client
            .radio(service_token, &prompt, "hard", PLAYLIST_SIZE)
            .await
            .map_err(|error| anyhow!("local radio: {error}"))?;
        let heard = heard_track_ids(&db, user_id).await;
        let resolved = resolve_tracks(&config, &ytm, &db, &tracks, Some(&heard)).await;
        save_playlist(
            &db,
            user_id,
            "localmix",
            "Радио по вашему вкусу",
            "Новое в духе артистов, которых вы слушали в последние недели",
            &prompt,
            resolved,
        )
        .await?;
    }
    Ok(())
}

/// Топ артистов пользователя из локальной очереди скробблов за окно дней.
async fn top_artists(db: &SqlitePool, user_id: &str, limit: usize, days: i64) -> Vec<String> {
    let since = chrono::Utc::now().timestamp() - days * 24 * 3600;
    sqlx::query_scalar(
        "SELECT artist FROM scrobbles
         WHERE user_id = ? AND played_at > ?
         GROUP BY artist ORDER BY COUNT(*) DESC, MAX(played_at) DESC LIMIT ?",
    )
    .bind(user_id)
    .bind(since)
    .bind(limit as i64)
    .fetch_all(db)
    .await
    .unwrap_or_default()
}

/// Всё, что пользователь уже слушал: фильтр для подборок «нового».
async fn heard_track_ids(db: &SqlitePool, user_id: &str) -> HashSet<String> {
    sqlx::query_scalar("SELECT track_id FROM scrobbles WHERE user_id = ?")
        .bind(user_id)
        .fetch_all(db)
        .await
        .unwrap_or_default()
        .into_iter()
        .collect()
}

/// Резолв треков LB в локальные / YTM id. `skip` — id, которые выкидываем
/// (уже заскробблены или дизлайкнуты).
async fn resolve_tracks(
    config: &Config,
    ytm: &crate::ytm::YtmState,
    db: &SqlitePool,
    tracks: &[LbTrack],
    skip: Option<&HashSet<String>>,
) -> Vec<(String, Option<String>)> {
    let mut resolved: Vec<(String, Option<String>)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for track in tracks {
        if resolved.len() >= PLAYLIST_SIZE {
            break;
        }
        if let Some(skip) = skip {
            if let Some(id) = preview_known_id(db, track).await {
                if skip.contains(&id) {
                    continue;
                }
            }
        }
        let Some(id) = resolve_track(config, ytm, db, track).await else {
            continue;
        };
        if !seen.insert(id.clone()) {
            continue;
        }
        resolved.push((id, track.mbid.clone()));
    }
    resolved
}

/// Быстрый предпросмотр: лежит ли трек уже в библиотеке/теневой БД.
async fn preview_known_id(db: &SqlitePool, track: &LbTrack) -> Option<String> {
    if let Some(id) = match_local(db, track).await {
        return Some(id);
    }
    match_shadow(db, track)
        .await
        .map(|video_id| format!("{}{}", crate::ytm::ID_PREFIX, video_id))
}

/// Резолв одного трека: локальная фонотека → теневая БД YouTube → живой
/// поиск YouTube Music (анонимный). Возвращает Subsonic id или None.
pub async fn resolve_track(
    config: &Config,
    ytm: &crate::ytm::YtmState,
    db: &SqlitePool,
    track: &LbTrack,
) -> Option<String> {
    if let Some(id) = match_local(db, track).await {
        return Some(id);
    }
    if let Some(video_id) = match_shadow(db, track).await {
        return Some(format!("{}{}", crate::ytm::ID_PREFIX, video_id));
    }
    if !config.ytm_enabled {
        return None;
    }
    let query = format!("{} {}", track.artist, track.title);
    let songs = crate::ytm::search_global(ytm, db, &query, 5).await.ok()?;
    songs
        .first()
        .and_then(|song| song["id"].as_str())
        .map(str::to_string)
}

async fn match_local(db: &SqlitePool, track: &LbTrack) -> Option<String> {
    let mut candidates: Vec<String> = vec![track.artist.clone()];
    candidates.extend(track.artists.iter().cloned());
    candidates.dedup();
    for candidate in candidates.into_iter().take(3) {
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT t.track_id FROM tracks t JOIN artists ar ON ar.artist_id = t.artist_id
             WHERE lower(t.title) = lower(?1) AND lower(ar.name) = lower(?2)
             LIMIT 1",
        )
        .bind(&track.title)
        .bind(&candidate)
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
        if let Some((id,)) = row {
            return Some(id);
        }
    }
    None
}

async fn match_shadow(db: &SqlitePool, track: &LbTrack) -> Option<String> {
    let mut candidates: Vec<String> = vec![track.primary_artist().to_string()];
    candidates.extend(track.artists.iter().cloned());
    for candidate in candidates.into_iter().take(2) {
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT video_id FROM ytm_tracks
             WHERE lower(title) = lower(?1)
               AND (lower(artist) = lower(?2) OR lower(artist) LIKE ?3)
             LIMIT 1",
        )
        .bind(&track.title)
        .bind(&candidate)
        .bind(format!("%{}%", candidate.to_lowercase()))
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
        if let Some((video_id,)) = row {
            return Some(video_id);
        }
    }
    None
}

/// Сохранить подборку: старые строки заменяются целиком, чтобы клиенты
/// видели один и тот же id плейлиста с новым содержимым.
async fn save_playlist(
    db: &SqlitePool,
    user_id: &str,
    kind: &str,
    name: &str,
    comment: &str,
    source: &str,
    tracks: Vec<(String, Option<String>)>,
) -> Result<()> {
    if tracks.is_empty() {
        return Ok(());
    }
    let id = format!("lb-{user_id}-{kind}");
    let now = chrono::Utc::now().timestamp();
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM lb_playlist_tracks WHERE playlist_id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO lb_playlists (id, user_id, kind, name, comment, source, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (id) DO UPDATE SET
            name = excluded.name, comment = excluded.comment,
            source = excluded.source, updated_at = excluded.updated_at",
    )
    .bind(&id)
    .bind(user_id)
    .bind(kind)
    .bind(name)
    .bind(comment)
    .bind(source)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    for (position, (track_id, mbid)) in tracks.into_iter().enumerate() {
        sqlx::query(
            "INSERT INTO lb_playlist_tracks (playlist_id, position, track_id, mbid)
             VALUES (?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(position as i64)
        .bind(&track_id)
        .bind(mbid)
        .execute(&mut *tx)
        .await?;
    }
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM lb_playlist_tracks WHERE playlist_id = ?",
    )
    .bind(&id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    tracing::info!("LB playlist {} refreshed ({} tracks)", kind, count);
    Ok(())
}

// ---------------------------------------------------------------------------
// Похожие песни (getSimilarSongs2) через lb-radio
// ---------------------------------------------------------------------------

/// Похожие треки по сиду: промпт artist:(сид), фильтр уже заскроббленного и
/// дизлайков, резолв в локальные/YTM id. None — LB не дал результата
/// (нет токена/сети), вызывающий уходит в фолбэк InnerTube.
pub async fn similar_by_seed(
    state: &Arc<RwLock<AppState>>,
    db: &SqlitePool,
    user_id: &str,
    seed_artist: &str,
    count: usize,
) -> Option<Vec<String>> {
    let (config, ytm) = {
        let app = state.read().await;
        (app.config.clone(), app.ytm.clone())
    };
    let token = personal_token(db, user_id)
        .await
        .or(config.listenbrainz_service_token.clone())?;
    let prompt = artist_prompt(&[seed_artist])?;
    let client = LbClient::new(&config.listenbrainz_url).ok()?;

    let tracks = match client.radio(&token, &prompt, "easy", count * 2).await {
        Ok(tracks) if !tracks.is_empty() => tracks,
        Ok(_) => return None,
        Err(error) => {
            tracing::debug!("lb-radio for {seed_artist} unavailable: {error}");
            return None;
        }
    };

    let mut skip = heard_track_ids(db, user_id).await;
    let disliked: HashSet<String> = sqlx::query_scalar(
        "SELECT item_id FROM dislikes WHERE user_id = ? AND item_type = 'track'",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
    .unwrap_or_default()
    .into_iter()
    .collect();
    skip.extend(disliked);

    let mut ids: Vec<String> = Vec::new();
    for track in &tracks {
        if ids.len() >= count {
            break;
        }
        if let Some(id) = preview_known_id(db, track).await {
            if skip.contains(&id) {
                continue;
            }
        }
        let Some(id) = resolve_track(&config, &ytm, db, track).await else {
            continue;
        };
        if skip.contains(&id) {
            continue;
        }
        ids.push(id);
    }
    if ids.is_empty() {
        None
    } else {
        Some(ids)
    }
}

async fn personal_token(db: &SqlitePool, user_id: &str) -> Option<String> {
    sqlx::query_scalar(
        "SELECT listenbrainz_token FROM users WHERE user_id = ? AND scrobble_enabled = 1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .flatten()
}

// ---------------------------------------------------------------------------
// Тесты: парсеры сверены с живыми ответами api.listenbrainz.org
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn playlist_ref_fixture() -> Value {
        // Сокращённый ответ /1/user/<name>/playlists/createdfor.
        json!({
            "count": 2, "offset": 0, "playlist_count": 46,
            "playlists": [{
                "playlist": {
                    "annotation": "We made this Daily Jams playlist…",
                    "creator": "troi-bot",
                    "extension": { JSPF_PLAYLIST_EXT: {
                        "additional_metadata": { "algorithm_metadata": { "source_patch": "daily-jams" } },
                        "created_for": "rob", "public": true
                    }},
                    "identifier": "https://listenbrainz.org/playlist/943f7c1d-5878-4eae-aa80-16a4aaaa2c01",
                    "title": "Daily Jams for rob, 2026-12-03 Thu",
                    "track": []
                }
            }, {
                "playlist": {
                    "identifier": "https://listenbrainz.org/playlist/55f2a01f-3974-46ca-8461-a8a84886eba4",
                    "title": "Weekly Exploration for rob, week of 2026-08-24 Mon",
                    "extension": { JSPF_PLAYLIST_EXT: {
                        "additional_metadata": { "algorithm_metadata": { "source_patch": "weekly-exploration" } }
                    }},
                    "track": []
                }
            }]
        })
    }

    #[test]
    fn createdfor_playlist_refs_are_parsed() {
        let refs = parse_createdfor(&playlist_ref_fixture());
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].mbid, "943f7c1d-5878-4eae-aa80-16a4aaaa2c01");
        assert_eq!(refs[0].patch, "daily-jams");
        assert!(refs[0].title.starts_with("Daily Jams"));
        assert_eq!(refs[1].patch, "weekly-exploration");
    }

    fn jspf_track_fixture() -> Value {
        json!([{
            "album": "Olympic",
            "creator": "French 79 feat. Sarah Rebecca",
            "duration": 240000,
            "extension": { "https://musicbrainz.org/doc/jspf#track": {
                "additional_metadata": { "artists": [
                    { "artist_credit_name": "French 79", "join_phrase": " feat. " },
                    { "artist_credit_name": "Sarah Rebecca", "join_phrase": "" }
                ]}
            }},
            "identifier": ["https://musicbrainz.org/recording/0d0f442e-57fb-44b5-9d35-4a1317744ee7"],
            "title": "Diamond Veins"
        }, {
            // JSPF допускает identifier и строкой, без кредитов артистов.
            "album": "New Energy",
            "creator": "Four Tet",
            "duration": 252256,
            "extension": { "https://musicbrainz.org/doc/jspf#track": {} },
            "identifier": "https://musicbrainz.org/recording/59feedf2-8212-4352-80c9-820b00bd36ce",
            "title": "Two Thousand and Seventeen"
        }, {
            // Трек без артиста бесполезен для резолва и отбрасывается.
            "title": "Mystery Track"
        }])
    }

    #[test]
    fn jspf_tracks_keep_mbids_and_credits() {
        let tracks = parse_jspf_tracks(&jspf_track_fixture());
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].title, "Diamond Veins");
        assert_eq!(tracks[0].primary_artist(), "French 79");
        assert_eq!(
            tracks[0].mbid.as_deref(),
            Some("0d0f442e-57fb-44b5-9d35-4a1317744ee7")
        );
        assert_eq!(tracks[0].duration_ms, 240000);
        // Второй трек: identifier строкой, артист из creator.
        assert_eq!(tracks[1].title, "Two Thousand and Seventeen");
        assert_eq!(tracks[1].primary_artist(), "Four Tet");
        assert_eq!(
            tracks[1].mbid.as_deref(),
            Some("59feedf2-8212-4352-80c9-820b00bd36ce")
        );
        assert!(tracks[1].artists.is_empty());
    }

    #[test]
    fn listen_payloads_match_lb_schema() {
        let listen = LbListen {
            artist: "Four Tet".into(),
            title: "Two Thousand and Seventeen".into(),
            album: "New Energy".into(),
            mbid: Some("59feedf2-8212-4352-80c9-820b00bd36ce".into()),
            duration_ms: 252_256,
            listened_at: 1_764_800_000,
        };
        let with_time = listen_metadata(&listen, true);
        assert_eq!(with_time["listened_at"], 1_764_800_000);
        assert_eq!(with_time["track_metadata"]["artist_name"], "Four Tet");
        assert_eq!(
            with_time["track_metadata"]["additional_info"]["recording_mbid"],
            "59feedf2-8212-4352-80c9-820b00bd36ce"
        );

        let now_playing = listen_metadata(&listen, false);
        assert!(now_playing.get("listened_at").is_none());

        // Партия из трёх — listen_type import.
        let body = json!({
            "listen_type": "import",
            "payload": [
                listen_metadata(&listen, true),
                listen_metadata(&listen, true),
                listen_metadata(&listen, true)
            ]
        });
        assert_eq!(body["listen_type"], "import");
        assert_eq!(body["payload"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn artist_prompt_is_clean_and_unique() {
        let prompt = artist_prompt(&["French 79", "French 79", "AC/DC, right (live)"]).unwrap();
        assert_eq!(prompt, "artist:(French 79, AC/DC right live)");
        assert!(artist_prompt(&["  "]).is_none());
        assert!(artist_prompt(&[]).is_none());
        // Не более 10 артистов в промпте.
        let many: Vec<String> = (0..30).map(|i| format!("artist{i}")).collect();
        let refs: Vec<&str> = many.iter().map(String::as_str).collect();
        let prompt = artist_prompt(&refs).unwrap();
        assert_eq!(prompt.matches(',').count(), 9);
    }

    #[tokio::test]
    async fn resolve_prefers_local_library_then_shadow() {
        let pool = crate::db::test_pool().await;
        let now = 1i64;
        sqlx::query(
            "INSERT INTO artists (artist_id, name, created_at) VALUES ('a1', 'Four Tet', ?)",
        )
        .bind(now)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO albums (album_id, artist_id, title, created_at) VALUES ('al1', 'a1', 'New Energy', ?)",
        )
        .bind(now)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO tracks (track_id, album_id, artist_id, title, duration_ms, file_path, file_size, created_at)
             VALUES ('t1', 'al1', 'a1', 'Two Thousand and Seventeen', 252256, '/music/t.flac', 1, ?)",
        )
        .bind(now)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO ytm_tracks (video_id, title, artist, album, duration_ms, created_at, last_used_at)
             VALUES ('vdead', 'Diamond Veins', 'French 79', 'Olympic', 240000, ?, ?)",
        )
        .bind(now)
        .bind(now)
        .execute(&pool)
        .await
        .unwrap();

        let config = Config::default();
        let ytm = crate::ytm::YtmState::new(None, None).unwrap();
        let local = LbTrack {
            artist: "Four Tet".into(),
            title: "Two Thousand and Seventeen".into(),
            album: "New Energy".into(),
            mbid: None,
            duration_ms: 252_256,
            artists: vec!["Four Tet".into()],
        };
        let shadow = LbTrack {
            artist: "French 79 feat. Sarah Rebecca".into(),
            title: "Diamond Veins".into(),
            album: "Olympic".into(),
            mbid: None,
            duration_ms: 240_000,
            artists: vec!["French 79".into(), "Sarah Rebecca".into()],
        };

        assert_eq!(
            resolve_track(&config, &ytm, &pool, &local).await,
            Some("t1".to_string())
        );
        assert_eq!(
            resolve_track(&config, &ytm, &pool, &shadow).await,
            Some("ytm-vdead".to_string())
        );
    }
}
