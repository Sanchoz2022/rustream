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
use sha1::{Digest, Sha1};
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
/// Виртуальный артист «YouTube Music» в каталоге Subsonic: под ним лежат
/// альбомы, собранные из теневой БД метаданных.
pub const ARTIST_ID: &str = "ytm";
pub const ARTIST_NAME: &str = "YouTube Music";
pub const ALBUM_PREFIX: &str = "ytm-album-";
/// Виртуальный альбом жанра: `ytm-genre-<hash названия>`.
pub const GENRE_PREFIX: &str = "ytm-genre-";
/// googlevideo throttles long un-ranged downloads to real-time speed, but
/// serves small ranges at full speed, so everything is fetched in chunks.
/// 2 МиБ — крупный кусок, который CDN отдаёт на полной скорости, и при этом
/// достаточно мелкий, чтобы Range-запросы не душились.
const CHUNK: u64 = 2 * 1024 * 1024;
/// Сколько Range-запросов к CDN держать в полёте одновременно при проксировании
/// потока: пока плеер читает один кусок, два следующих уже качаются. Три
/// параллельных запроса по 2 МиБ — практический потолок без вреда для
/// перемотки: глубже грелось окно отдачи, не скорость подкачки.
const PIPELINE_DEPTH: usize = 3;
const RESOLVE_TTL: Duration = Duration::from_secs(4 * 3600);
const YTDLP_TIMEOUT: Duration = Duration::from_secs(60);
/// Кэш обложек в памяти: (video_id, размер) -> байты. Гриды OpenSubsonic
/// клиентов запрашивают десятки обложек за страницу — без кэша каждая
/// уходила свежим запросом к CDN Google.
const COVER_CACHE_LIMIT: usize = 512;
const COVER_TTL: Duration = Duration::from_secs(12 * 3600);

#[derive(Clone)]
struct Resolved {
    url: String,
    ext: String,
    size: u64,
    at: Instant,
}

#[derive(Clone)]
struct CachedCover {
    content_type: String,
    bytes: Bytes,
    etag: String,
    at: Instant,
}

pub struct YtmState {
    client: reqwest::Client,
    resolved: Mutex<HashMap<(String, String), Resolved>>,
    downloading: Arc<Mutex<HashSet<(String, String)>>>,
    covers: Mutex<HashMap<(String, u32), CachedCover>>,
}

impl YtmState {
    pub fn new(proxy: Option<&str>) -> Result<Self> {
        let mut builder = reqwest::Client::builder()
            .user_agent(innertube::USER_AGENT)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            // Быстрая отдача потока: Nagle на исходящих соединениях к CDN
            // добавляет задержку на каждый кусок конвейера, а долгий пул
            // соединений экономит рукопожатия TLS между диапазонами.
            .tcp_nodelay(true)
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(24);
        // YouTube is unreachable from some networks; a proxy fixes both the
        // API calls and the audio CDN.
        if let Some(proxy) = proxy.filter(|proxy| !proxy.trim().is_empty()) {
            builder = builder.proxy(reqwest::Proxy::all(proxy)?);
        }
        Ok(Self {
            client: builder.build()?,
            resolved: Mutex::new(HashMap::new()),
            downloading: Arc::new(Mutex::new(HashSet::new())),
            covers: Mutex::new(HashMap::new()),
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

/// Стабильный id виртуального альбома жанра: хэш названия жанра.
pub fn genre_album_id(genre: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(genre.to_lowercase());
    format!("{GENRE_PREFIX}{}", hex::encode(&hasher.finalize()[..5]))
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

/// Drop cached audio files of a user (also used when deleting a user).
/// Метаданные общие — при отвязке профиля их оставляем, удаляются только
/// личные файлы и следы в ytm_files.
pub async fn purge_user(db: &SqlitePool, config: &Config, user_id: &str) -> Result<()> {
    sqlx::query("DELETE FROM ytm_files WHERE user_id = ?")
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

/// Строка теневой БД: трек плюс поля, которые знает только полная карточка
/// (год и номер трека — со страницы альбома, жанр — из подборок).
#[derive(Debug, Clone)]
pub struct ShadowTrack {
    pub song: Song,
    pub year: Option<i64>,
    pub track_number: Option<i64>,
    pub genre: String,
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
        Listing::Search(query) => {
            // Теневая БД даёт мгновенный результат без сети: всё, что сервер
            // уже видел (поиски, лайки, радио, рекомендации), находится даже
            // когда YouTube отвечает медленно. Живой поиск добавляет свежее
            // поверх, без дублей.
            let mut shadow = shadow_songs(db, &query, limit).await?;
            let live = innertube::search(&state.client, &cookies, &query, limit).await?;
            for song in live {
                if !shadow
                    .iter()
                    .any(|existing| existing.song.video_id == song.video_id)
                {
                    shadow.push(ShadowTrack {
                        year: None,
                        track_number: None,
                        genre: String::new(),
                        song,
                    });
                }
            }
            shadow
        }
        Listing::Liked => innertube::liked(&state.client, &cookies, limit)
            .await?
            .into_iter()
            .map(|song| ShadowTrack {
                year: None,
                track_number: None,
                genre: String::new(),
                song,
            })
            .collect(),
    };
    remember(db, &songs.iter().map(|t| &t.song).collect::<Vec<_>>()).await?;
    Ok(Some(
        songs
            .iter()
            .map(|track| {
                track_json_rich(
                    &track.song.video_id,
                    &track.song.title,
                    &track.song.artist,
                    &track.song.album,
                    track.year,
                    track.track_number,
                    &track.genre,
                    track.song.duration_secs * 1000,
                    false,
                    0,
                )
            })
            .collect(),
    ))
}

/// `%запрос%` для LIKE с ESCAPE '\\': экранируем сам бэкслеш, затем % и _.
fn like_pattern(query: &str) -> String {
    let escaped = query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

/// Строки теневой БД. Сначала совпадения по префиксу названия,
/// дальше по алфавиту — порядок предсказуем и не зависит от времени запроса.
async fn shadow_songs(db: &SqlitePool, query: &str, limit: usize) -> Result<Vec<ShadowTrack>> {
    let pattern = like_pattern(query);
    let prefix = pattern.trim_start_matches('%').to_string();
    let rows: Vec<(String, String, String, String, i64, String, Option<i64>, Option<i64>, String)> =
        sqlx::query_as(
            "SELECT video_id, title, artist, album, duration_ms, thumbnail,
                    year, track_number, COALESCE(genre, '')
             FROM ytm_tracks
             WHERE title LIKE ? ESCAPE '\\'
                OR artist LIKE ? ESCAPE '\\'
                OR album LIKE ? ESCAPE '\\'
             ORDER BY CASE WHEN title LIKE ? ESCAPE '\\' THEN 0 ELSE 1 END,
                      title COLLATE NOCASE
             LIMIT ?",
        )
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(&prefix)
        .bind(limit as i64)
        .fetch_all(db)
        .await?;

    Ok(rows
        .into_iter()
        .map(
            |(video_id, title, artist, album, duration_ms, thumbnail, year, track_number, genre)| {
                ShadowTrack {
                    song: Song {
                        video_id,
                        title,
                        artist,
                        album,
                        album_id: None,
                        duration_secs: duration_ms / 1000,
                        thumbnail,
                    },
                    year,
                    track_number,
                    genre,
                }
            },
        )
        .collect())
}

/// Мгновенный поиск по теневой БД в форме Subsonic, без обращения к сети.
/// Метаданные общие, поэтому работает и для профилей без подключённых cookies;
/// `starred` подставляется, когда передан пользователь.
pub async fn search_shadow(
    db: &SqlitePool,
    user_id: Option<&str>,
    query: &str,
    limit: usize,
) -> Result<Vec<Value>> {
    let tracks = shadow_songs(db, query, limit).await?;
    let starred: HashSet<String> = match user_id {
        Some(user_id) => sqlx::query_scalar(
            "SELECT item_id FROM stars
             WHERE user_id = ? AND item_type = 'track' AND item_id LIKE 'ytm-%'",
        )
        .bind(user_id)
        .fetch_all(db)
        .await?
        .into_iter()
        .collect(),
        None => HashSet::new(),
    };
    Ok(tracks
        .iter()
        .map(|track| {
            let id = format!("{ID_PREFIX}{}", track.song.video_id);
            track_json_rich(
                &track.song.video_id,
                &track.song.title,
                &track.song.artist,
                &track.song.album,
                track.year,
                track.track_number,
                &track.genre,
                track.song.duration_secs * 1000,
                starred.contains(&id),
                0,
            )
        })
        .collect())
}

/// Анонимный поиск YouTube Music (без cookies профиля). Служит резолверу
/// рекомендаций ListenBrainz: трек из lb-radio/createdfor, которого нет в
/// локальной фонотеке, ищется по «артист название» и сразу попадает в общую
/// теневую БД — стрим и обложка потом работают без повторных запросов.
pub async fn search_global(
    state: &YtmState,
    db: &SqlitePool,
    query: &str,
    limit: usize,
) -> Result<Vec<Value>> {
    let songs = innertube::search(&state.client, &[], query, limit).await?;
    remember(db, &songs.iter().collect::<Vec<_>>()).await?;
    Ok(songs.iter().map(song_json).collect())
}

/// Store metadata in the shared shadow DB so stream, cover and scrobble
/// requests can find the song later without asking YouTube again.
/// Артист и альбом закрепляются при первом появлении трека: парсинг никогда
/// не перезаписывает их другими непустыми значениями. Скроббл уходит в
/// Last.fm/ListenBrainz ровно под теми artist/album, что лежат в теневой БД,
/// поэтому их изменение разрезало бы историю прослушиваний на несовпадающие
/// страницы. Парсинг лишь заполняет пустые значения и заменяет
/// плейсхолдер-артиста «YouTube Music» (радио и загруженные видео без
/// страницы артиста); название, длительность и обложка обновляются как раньше.
/// Знак `album_id` (browseId альбома) параллельно кладётся в `ytm_albums`:
/// с ним виртуальный альбом можно достроить до полной страницы
/// (год, номера треков) запросом `browse`.
async fn remember(db: &SqlitePool, songs: &[&Song]) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    let mut tx = db.begin().await?;
    for song in songs {
        if song.video_id.is_empty() {
            continue;
        }
        sqlx::query(
            "INSERT INTO ytm_tracks (video_id, title, artist, album, duration_ms, thumbnail, created_at, last_used_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (video_id) DO UPDATE SET
                title = CASE WHEN excluded.title != '' THEN excluded.title ELSE ytm_tracks.title END,
                artist = CASE
                    WHEN ytm_tracks.artist != '' AND ytm_tracks.artist != ? THEN ytm_tracks.artist
                    WHEN excluded.artist != '' AND excluded.artist != ? THEN excluded.artist
                    ELSE ytm_tracks.artist END,
                album = CASE WHEN ytm_tracks.album != '' THEN ytm_tracks.album
                             ELSE excluded.album END,
                duration_ms = CASE WHEN excluded.duration_ms > 0 THEN excluded.duration_ms
                                   ELSE ytm_tracks.duration_ms END,
                thumbnail = CASE WHEN excluded.thumbnail != '' THEN excluded.thumbnail
                                 ELSE ytm_tracks.thumbnail END",
        )
        .bind(&song.video_id)
        .bind(&song.title)
        .bind(&song.artist)
        .bind(&song.album)
        .bind(song.duration_secs * 1000)
        .bind(&song.thumbnail)
        .bind(now)
        .bind(now)
        .bind(ARTIST_NAME)
        .bind(ARTIST_NAME)
        .execute(&mut *tx)
        .await?;

        // Связь «пара артист • альбом» -> browseId страницы альбома. Приходит
        // только из поиска; до полной загрузки страницы альбома год и
        // номера треков неизвестны (fetched_at = 0).
        if let (Some(browse_id), false) = (song.album_id.as_deref(), song.album.is_empty()) {
            let album_hash = album_id_for(&song.artist, &song.album);
            sqlx::query(
                "INSERT INTO ytm_albums (album_hash, browse_id, title, artist, year, thumbnail, track_count, duration_ms, genre, fetched_at)
                 VALUES (?, ?, ?, ?, NULL, ?, 0, 0, '', 0)
                 ON CONFLICT (album_hash) DO UPDATE SET
                    browse_id = CASE WHEN ytm_albums.browse_id = '' THEN excluded.browse_id
                                     ELSE ytm_albums.browse_id END,
                    thumbnail = CASE WHEN ytm_albums.thumbnail = '' THEN excluded.thumbnail
                                     ELSE ytm_albums.thumbnail END",
            )
            .bind(&album_hash)
            .bind(browse_id)
            .bind(&song.album)
            .bind(&song.artist)
            .bind(&song.thumbnail)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Полная страница альбома: закреплённые правила помнят первый артист/альбом,
/// но год, номер трека и обложка альбома достраиваются к тем, что ещё пусты.
/// Жанр со страницы альбома не приходит — жанры заполняются подборками.
pub async fn remember_album(db: &SqlitePool, album: &innertube::Album) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    let album_hash = album_id_for(&album.artist, &album.title);
    let total_ms: i64 = album
        .tracks
        .iter()
        .map(|track| track.duration_secs * 1000)
        .sum();
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO ytm_albums (album_hash, browse_id, title, artist, year, thumbnail, track_count, duration_ms, genre, fetched_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, '', ?)
         ON CONFLICT (album_hash) DO UPDATE SET
            browse_id = excluded.browse_id,
            title = excluded.title,
            artist = excluded.artist,
            year = COALESCE(excluded.year, ytm_albums.year),
            thumbnail = CASE WHEN excluded.thumbnail != '' THEN excluded.thumbnail
                             ELSE ytm_albums.thumbnail END,
            track_count = excluded.track_count,
            duration_ms = excluded.duration_ms,
            fetched_at = excluded.fetched_at",
    )
    .bind(&album_hash)
    .bind(&album.browse_id)
    .bind(&album.title)
    .bind(&album.artist)
    .bind(album.year)
    .bind(&album.thumbnail)
    .bind(album.tracks.len() as i64)
    .bind(total_ms)
    .bind(now)
    .execute(&mut *tx)
    .await?;

    for track in &album.tracks {
        let artist = if track.artist.is_empty() {
            &album.artist
        } else {
            &track.artist
        };
        sqlx::query(
            "INSERT INTO ytm_tracks (video_id, title, artist, album, duration_ms, thumbnail, created_at, last_used_at, year, track_number)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (video_id) DO UPDATE SET
                title = CASE WHEN excluded.title != '' THEN excluded.title ELSE ytm_tracks.title END,
                artist = CASE
                    WHEN ytm_tracks.artist != '' AND ytm_tracks.artist != ? THEN ytm_tracks.artist
                    WHEN excluded.artist != '' AND excluded.artist != ? THEN excluded.artist
                    ELSE ytm_tracks.artist END,
                album = CASE WHEN ytm_tracks.album != '' THEN ytm_tracks.album
                             ELSE excluded.album END,
                duration_ms = CASE WHEN excluded.duration_ms > 0 THEN excluded.duration_ms
                                   ELSE ytm_tracks.duration_ms END,
                thumbnail = CASE WHEN excluded.thumbnail != '' THEN excluded.thumbnail
                                 ELSE ytm_tracks.thumbnail END,
                year = COALESCE(ytm_tracks.year, excluded.year),
                track_number = COALESCE(ytm_tracks.track_number, excluded.track_number)",
        )
        .bind(&track.video_id)
        .bind(&track.title)
        .bind(artist)
        .bind(&album.title)
        .bind(track.duration_secs * 1000)
        .bind(&album.thumbnail)
        .bind(now)
        .bind(now)
        .bind(album.year)
        .bind(track.track_number)
        .bind(ARTIST_NAME)
        .bind(ARTIST_NAME)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Обновить время последнего обращения (глобальная метка, влияет только на
/// порядок «недавних» и на вытеснение кэша).
async fn touch(db: &SqlitePool, video_id: &str) {
    sqlx::query("UPDATE ytm_tracks SET last_used_at = ? WHERE video_id = ?")
        .bind(chrono::Utc::now().timestamp())
        .bind(video_id)
        .execute(db)
        .await
        .ok();
}

/// Сколько треков понадобилось поменять, чтобы лайки совпали с аккаунтом.
pub async fn sync_likes(state: &YtmState, db: &SqlitePool, user_id: &str) -> Result<Option<Value>> {
    let Some(cookies) = load_cookies(db, user_id).await? else {
        return Ok(None);
    };
    let remote = innertube::liked(&state.client, &cookies, 500).await?;
    remember(db, &remote.iter().collect::<Vec<_>>()).await?;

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

/// Личная история YouTube-треков профиля: берём её из `plays` (пользователь
/// сам решает, что для него «история»), а метаданные подтягиваем из общей
/// теневой БД. Доступно без похода в YouTube — это «главная» вкладка до
/// первого поиска.
pub async fn history(db: &SqlitePool, user_id: &str, limit: usize) -> Result<Vec<Value>> {
    let rows: Vec<(String, String, String, String, i64)> = sqlx::query_as(
        "SELECT t.video_id, t.title, t.artist, t.album, t.duration_ms
         FROM (
             SELECT track_id, MAX(started_at) AS started_at
             FROM plays
             WHERE user_id = ? AND track_id LIKE 'ytm-%'
             GROUP BY track_id
         ) p
         JOIN ytm_tracks t ON 'ytm-' || t.video_id = p.track_id
         ORDER BY p.started_at DESC
         LIMIT ?",
    )
    .bind(user_id)
    .bind(limit as i64)
    .fetch_all(db)
    .await?;

    Ok(rows
        .into_iter()
        .map(|(video_id, title, artist, album, duration_ms)| {
            track_json(&video_id, &title, &artist, &album, duration_ms, false, 0)
        })
        .collect())
}

/// Subsonic-shaped track for a known YouTube video, shared by search, history
/// and the Live queue so every client sees the same fields. Альбом и артист
/// получают виртуальные id, чтобы мобильные клиенты могли открыть
/// «альбом»/«артиста» через getAlbum/getArtist.
pub fn track_json(
    video_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
    starred: bool,
    created: i64,
) -> Value {
    track_json_rich(
        video_id,
        title,
        artist,
        album,
        None,
        None,
        "",
        duration_ms,
        starred,
        created,
    )
}

/// Полная форма трека: с годом, номером и жанром, когда они известны
/// (страницы альбомов и жанровые подборки заполняют их в теневой БД).
#[allow(clippy::too_many_arguments)]
pub(crate) fn track_json_rich(
    video_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    year: Option<i64>,
    track_number: Option<i64>,
    genre: &str,
    duration_ms: i64,
    starred: bool,
    created: i64,
) -> Value {
    let id = format!("{ID_PREFIX}{video_id}");
    let album_id = album_id_for(artist, album);
    json!({
        "id": id,
        "parent": album_id,
        "isDir": false,
        "title": title,
        "album": album,
        "albumId": album_id,
        "artist": artist,
        "artistId": ARTIST_ID,
        "coverArt": id,
        "duration": duration_ms / 1000,
        "track": track_number,
        "year": year,
        "genre": if genre.is_empty() { Value::Null } else { json!(genre) },
        "suffix": "m4a",
        "contentType": "audio/mp4",
        "isVideo": false,
        "type": "music",
        "source": "ytm",
        "created": chrono::DateTime::from_timestamp(created, 0)
            .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        "starred": if starred { Some("") } else { None },
    })
}

/// Стабильный id виртуального альбома: одна и та же пара «артист • альбом»
/// всегда даёт один и тот же id.
pub fn album_id_for(artist: &str, album: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(artist.to_lowercase());
    hasher.update(b"\n");
    hasher.update(album.to_lowercase());
    format!("{ALBUM_PREFIX}{}", hex::encode(&hasher.finalize()[..5]))
}

/// Имя виртуального альбома для треков без альбома в метаданных.
const NO_ALBUM: &str = "Синглы и видео";

fn song_json(song: &Song) -> Value {
    track_json(
        &song.video_id,
        &song.title,
        &song.artist,
        &song.album,
        song.duration_secs * 1000,
        false,
        0,
    )
}

/// Трек из теневой БД в форме Subsonic; `starred` приходит из таблицы звёзд.
fn db_track_json(
    (video_id, title, artist, album, duration_ms, created, year, track_number, genre): &(
        String,
        String,
        String,
        String,
        i64,
        i64,
        Option<i64>,
        Option<i64>,
        String,
    ),
    starred: bool,
) -> Value {
    track_json_rich(
        video_id,
        title,
        artist,
        album,
        *year,
        *track_number,
        genre,
        *duration_ms,
        starred,
        *created,
    )
}

#[derive(Debug, Clone)]
pub struct TrackMeta {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: Option<i64>,
    pub track_number: Option<i64>,
    pub genre: String,
    pub duration_ms: i64,
    thumbnail: String,
    pub created_at: i64,
}

/// Метаданные из теневой БД (общие для всех профилей).
pub async fn track_meta(db: &SqlitePool, video_id: &str) -> Option<TrackMeta> {
    let row: Option<(
        String,
        String,
        String,
        Option<i64>,
        Option<i64>,
        String,
        i64,
        String,
        i64,
    )> = sqlx::query_as(
        "SELECT title, artist, album, year, track_number, COALESCE(genre, ''),
                duration_ms, thumbnail, created_at
         FROM ytm_tracks WHERE video_id = ?",
    )
    .bind(video_id)
    .fetch_optional(db)
    .await
    .ok()?;
    row.map(
        |(
            title,
            artist,
            album,
            year,
            track_number,
            genre,
            duration_ms,
            thumbnail,
            created_at,
        )| {
            TrackMeta {
                video_id: video_id.to_string(),
                title,
                artist,
                album,
                year,
                track_number,
                genre,
                duration_ms,
                thumbnail,
                created_at,
            }
        },
    )
}

/// Скачанный файл профиля, если он ещё жив в кэше.
async fn cached_file(db: &SqlitePool, user_id: &str, video_id: &str) -> Option<PathBuf> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT file_path FROM ytm_files WHERE user_id = ? AND video_id = ?")
            .bind(user_id)
            .bind(video_id)
            .fetch_optional(db)
            .await
            .ok()?;
    let path = PathBuf::from(row?.0);
    tokio::fs::try_exists(&path).await.ok()?.then_some(path)
}

/// Live-fallback: трека нет в теневой БД (клиент прислал старый id, кэш
/// другого профиля был до миграции и т.п.) — достаём метаданные вживую из
/// InnerTube и сохраняем. Ошибку не глотаем: вызывающий решает, что вернуть.
pub async fn ensure_meta(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
) -> Result<TrackMeta> {
    if let Some(meta) = track_meta(db, video_id).await {
        return Ok(meta);
    }
    // Cookies не обязательны: публичные треки резолвятся анонимно.
    let cookies = load_cookies(db, user_id).await?.unwrap_or_default();
    let song = innertube::song_meta(&state.client, &cookies, video_id).await?;
    remember(db, &[&song]).await?;
    track_meta(db, video_id)
        .await
        .ok_or_else(|| anyhow!("meta vanished"))
}

// ---------------------------------------------------------------------------
// Виртуальная библиотека (каталог Subsonic)
// ---------------------------------------------------------------------------

/// Одна строка виртуального альбома YouTube Music.
#[derive(Debug, Clone)]
pub struct YtmAlbum {
    pub id: String,
    pub album: String,
    pub artist: String,
    pub track_count: i64,
    pub duration_ms: i64,
    pub created_at: i64,
    pub year: Option<i64>,
    pub genre: String,
}

/// Альбомы, собранные из теневой БД: группировка по паре «артист • альбом».
/// Треки без альбома попадают в общий раздел «Синглы и видео».
pub async fn albums(db: &SqlitePool) -> Result<Vec<YtmAlbum>> {
    let rows: Vec<(String, String, i64, i64, i64, Option<i64>, String)> = sqlx::query_as(
        "SELECT artist,
                CASE WHEN album = '' THEN ? ELSE album END AS album_title,
                COUNT(*), SUM(duration_ms), MIN(created_at),
                MAX(year), MAX(COALESCE(genre, ''))
         FROM ytm_tracks GROUP BY artist, album_title",
    )
    .bind(NO_ALBUM)
    .fetch_all(db)
    .await?;

    let mut albums: Vec<YtmAlbum> = rows
        .into_iter()
        .map(
            |(artist, album, count, duration_ms, created, year, genre)| YtmAlbum {
                id: album_id_for(&artist, &album),
                album,
                artist,
                track_count: count,
                duration_ms,
                created_at: created,
                year,
                genre,
            },
        )
        .collect();
    // Без регистрозависимости «ok computer» и «OK Computer» разлетелись бы по
    // разным местам списка; внутри одного названия — по артисту.
    albums.sort_by(|a, b| {
        a.album
            .to_lowercase()
            .cmp(&b.album.to_lowercase())
            .then_with(|| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()))
    });
    Ok(albums)
}

/// Обложка виртуального альбома — обложка любого его трека.
async fn album_cover(db: &SqlitePool, artist: &str, album: &str) -> Option<String> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT video_id FROM ytm_tracks
         WHERE artist = ? AND (album = ? OR (album = '' AND ? = ?))
         ORDER BY last_used_at DESC LIMIT 1",
    )
    .bind(artist)
    .bind(album)
    .bind(album)
    .bind(NO_ALBUM)
    .fetch_optional(db)
    .await
    .ok()?;
    row.map(|(id,)| id)
}

/// Треки виртуального альбома (артист + название альбома) для конкретного
/// профиля — звёзды личные, метаданные общие. Порядок — по номеру трека,
/// когда он известен со страницы альбома, иначе по названию.
pub async fn album_tracks(
    db: &SqlitePool,
    user_id: &str,
    artist: &str,
    album: &str,
) -> Result<Vec<Value>> {
    let star_ids: HashSet<String> =
        sqlx::query_scalar("SELECT item_id FROM stars WHERE user_id = ? AND item_type = 'track'")
            .bind(user_id)
            .fetch_all(db)
            .await
            .unwrap_or_default()
            .into_iter()
            .collect();

    let rows: Vec<(String, String, String, String, i64, i64, Option<i64>, Option<i64>, String)> =
        sqlx::query_as(
            "SELECT video_id, title, artist,
                    CASE WHEN album = '' THEN ? ELSE album END AS album_title,
                    duration_ms, created_at, year, track_number, COALESCE(genre, '')
             FROM ytm_tracks
             WHERE artist = ? AND (album = ? OR (album = '' AND ? = ?))
             ORDER BY COALESCE(track_number, 9999), title COLLATE NOCASE",
        )
        .bind(NO_ALBUM)
        .bind(artist)
        .bind(album)
        .bind(album)
        .bind(NO_ALBUM)
        .fetch_all(db)
        .await?;

    Ok(rows
        .iter()
        .map(|row| {
            let id = format!("{ID_PREFIX}{}", row.0);
            db_track_json(row, star_ids.contains(&id))
        })
        .collect())
}

/// Найти виртуальный альбом по id.
pub async fn album_by_id(db: &SqlitePool, album_id: &str) -> Option<YtmAlbum> {
    albums(db)
        .await
        .ok()?
        .into_iter()
        .find(|album| album.id == album_id)
}

/// Полная карточка альбома для getAlbum: кэш теневой БД, при устаревании —
/// живой `browse` страницы альбома (год, номера треков, обложка альбома).
/// `None` — альбом не найден вовсе; при ошибке сети отдаём что есть в БД.
pub async fn album_details(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    album_hash: &str,
) -> Option<Value> {
    let Some((browse_id, title, artist, year, _thumbnail, track_count, duration_ms, fetched_at, genre)) =
        sqlx::query_as::<_, (String, String, String, Option<i64>, String, i64, i64, i64, String)>(
            "SELECT browse_id, title, artist, year, thumbnail,
                    track_count, duration_ms, fetched_at, COALESCE(genre, '')
             FROM ytm_albums WHERE album_hash = ?",
        )
        .bind(album_hash)
        .fetch_optional(db)
        .await
        .ok()?
    else {
        return None;
    };

    // Страница альбома берётся из сети не чаще раза в сутки; всё остальное
    // время — мгновенный ответ из теневой БД.
    let fresh = chrono::Utc::now().timestamp() - fetched_at < 86_400;
    let have = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM ytm_tracks WHERE artist = ? AND album = ?",
    )
    .bind(&artist)
    .bind(&title)
    .fetch_one(db)
    .await
    .unwrap_or(0);
    if !fresh && !browse_id.is_empty() {
        let cookies = load_cookies(db, user_id).await.ok().flatten().unwrap_or_default();
        match innertube::album(&state.client, &cookies, &browse_id).await {
            Ok(album) => {
                if let Err(error) = remember_album(db, &album).await {
                    tracing::debug!("YouTube Music album save failed for {browse_id}: {error:#}");
                }
            }
            Err(error) => {
                tracing::debug!("YouTube Music album fetch failed for {browse_id}: {error:#}")
            }
        }
    }

    let songs = album_tracks(db, user_id, &artist, &title)
        .await
        .unwrap_or_default();
    let (db_count, db_duration_ms): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), COALESCE(SUM(duration_ms), 0)
         FROM ytm_tracks WHERE artist = ? AND (album = ? OR (album = '' AND ? = ?))",
    )
    .bind(&artist)
    .bind(&title)
    .bind(&title)
    .bind(NO_ALBUM)
    .fetch_one(db)
    .await
    .unwrap_or((0, 0));
    let _ = have;

    Some(json!({
        "id": album_hash,
        "name": title,
        "artist": artist,
        "artistId": ARTIST_ID,
        "coverArt": album_hash,
        "songCount": db_count.max(track_count),
        "duration": db_duration_ms.max(duration_ms) / 1000,
        "year": year,
        "genre": if genre.is_empty() { Value::Null } else { json!(genre) },
        "created": chrono::DateTime::from_timestamp(fetched_at, 0)
            .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        "playCount": 0,
        "song": songs,
    }))
}

/// Виртуальный альбом жанра: все треки теневой БД с этим жанром. Пустой
/// жанр можно досыпать из YouTube: подборки категории запоминаются с жанром.
pub async fn genre_album(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    album_id: &str,
) -> Option<Value> {
    let genres: Vec<(String, String)> = sqlx::query_as(
        "SELECT mood_id, title FROM ytm_genres ORDER BY title COLLATE NOCASE",
    )
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let (mood_id, genre) = genres
        .into_iter()
        .find(|(_, title)| genre_album_id(title) == album_id)?;

    let (count, _duration_ms): (i64, i64) = sqlx::query_as::<_, (i64, i64)>(
        "SELECT COUNT(*), COALESCE(SUM(duration_ms), 0)
         FROM ytm_tracks WHERE genre = ?",
    )
    .bind(&genre)
    .fetch_one(db)
    .await
    .unwrap_or((0, 0));
    if count == 0 {
        // Жанр ещё не наполнялся — один живой проход по подборкам категории.
        let _ = fill_genre(state, db, user_id, &mood_id, &genre).await;
    }
    let songs = genre_tracks(db, user_id, &genre).await;
    let (count, duration_ms): (i64, i64) = sqlx::query_as::<_, (i64, i64)>(
        "SELECT COUNT(*), COALESCE(SUM(duration_ms), 0)
         FROM ytm_tracks WHERE genre = ?",
    )
    .bind(&genre)
    .fetch_one(db)
    .await
    .unwrap_or((0, 0));
    if count == 0 {
        return None;
    }
    let now = chrono::Utc::now().timestamp();
    Some(json!({
        "id": album_id,
        "name": genre,
        "artist": ARTIST_NAME,
        "artistId": ARTIST_ID,
        "coverArt": album_id,
        "songCount": count,
        "duration": duration_ms / 1000,
        "created": chrono::DateTime::from_timestamp(now, 0)
            .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        "playCount": 0,
        "song": songs,
    }))
}

/// Краткая запись альбома жанра для getAlbumList?type=byGenre.
pub async fn genre_album_entry(db: &SqlitePool, genre: &str) -> Option<Value> {
    let known: (String,) = sqlx::query_as::<_, (String,)>(
        "SELECT title FROM ytm_genres WHERE title = ? COLLATE NOCASE",
    )
    .bind(genre)
    .fetch_optional(db)
    .await
    .ok()??;
    let title = known.0;
    let (count, duration_ms): (i64, i64) = sqlx::query_as::<_, (i64, i64)>(
        "SELECT COUNT(*), COALESCE(SUM(duration_ms), 0)
         FROM ytm_tracks WHERE genre = ?",
    )
    .bind(&title)
    .fetch_one(db)
    .await
    .unwrap_or((0, 0));
    if count == 0 {
        return None;
    }
    Some(album_json_entry(
        &genre_album_id(&title),
        &title,
        count,
        duration_ms,
    ))
}

/// Треки жанра в форме Subsonic со звёздами профиля.
async fn genre_tracks(db: &SqlitePool, user_id: &str, genre: &str) -> Vec<Value> {
    let star_ids: HashSet<String> =
        sqlx::query_scalar("SELECT item_id FROM stars WHERE user_id = ? AND item_type = 'track'")
            .bind(user_id)
            .fetch_all(db)
            .await
            .unwrap_or_default()
            .into_iter()
            .collect();
    let rows: Vec<(String, String, String, String, i64, i64, Option<i64>, Option<i64>, String)> =
        sqlx::query_as(
            "SELECT video_id, title, artist,
                    CASE WHEN album = '' THEN ? ELSE album END AS album_title,
                    duration_ms, created_at, year, track_number, COALESCE(genre, '')
             FROM ytm_tracks
             WHERE genre = ?
             ORDER BY artist COLLATE NOCASE, COALESCE(year, 9999), title COLLATE NOCASE",
        )
        .bind(NO_ALBUM)
        .bind(genre)
        .fetch_all(db)
        .await
        .unwrap_or_default();
    rows.iter()
        .map(|row| {
            let id = format!("{ID_PREFIX}{}", row.0);
            db_track_json(row, star_ids.contains(&id))
        })
        .collect()
}

/// Кэш категорий жив дольше суток.
pub async fn moods_fresh(db: &SqlitePool) -> bool {
    let max: Option<i64> = sqlx::query_scalar("SELECT MAX(fetched_at) FROM ytm_genres")
        .fetch_one(db)
        .await
        .ok()
        .flatten();
    max.is_some_and(|at| chrono::Utc::now().timestamp() - at < 86_400)
}

/// Обновить каталог «Настроений и жанров» (анонимный browse — cookies не
/// нужны). Вызывается в фоне, когда кэш устарел.
pub async fn refresh_moods(state: &YtmState, db: &SqlitePool) -> Result<()> {
    let moods = innertube::moods(&state.client, &[]).await?;
    let now = chrono::Utc::now().timestamp();
    let mut tx = db.begin().await?;
    for mood in &moods {
        sqlx::query(
            "INSERT INTO ytm_genres (mood_id, title, fetched_at) VALUES (?, ?, ?)
             ON CONFLICT (mood_id) DO UPDATE SET
                title = excluded.title, fetched_at = excluded.fetched_at",
        )
        .bind(&mood.browse_id)
        .bind(&mood.title)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Наполнить жанр треками: пара подборок категории запоминается в теневую БД
/// с тегом жанра. После этого getGenres/byGenre показывают треки без сети.
pub async fn fill_genre(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    mood_browse_id: &str,
    genre: &str,
) -> Result<usize> {
    const PLAYLISTS: usize = 2;
    const TRACKS_PER_PLAYLIST: usize = 100;
    let cookies = load_cookies(db, user_id).await?.unwrap_or_default();
    let playlists = innertube::mood_playlists(&state.client, &cookies, mood_browse_id).await?;
    let mut total = 0;
    let mut seen = HashSet::new();
    for playlist in playlists.iter().take(PLAYLISTS) {
        let (_, songs) = match innertube::playlist(
            &state.client,
            &cookies,
            &playlist.playlist_id,
            TRACKS_PER_PLAYLIST,
        )
        .await
        {
            Ok(result) => result,
            Err(error) => {
                tracing::debug!("YouTube Music playlist {} failed: {error:#}", playlist.playlist_id);
                continue;
            }
        };
        remember(db, &songs.iter().collect::<Vec<_>>()).await?;
        for song in &songs {
            if seen.insert(song.video_id.clone()) {
                sqlx::query(
                    "UPDATE ytm_tracks SET genre = ?
                     WHERE video_id = ? AND (genre IS NULL OR genre = '')",
                )
                .bind(genre)
                .bind(&song.video_id)
                .execute(db)
                .await
                .ok();
                total += 1;
            }
        }
    }
    Ok(total)
}

/// Краткая форма альбома для списков (getAlbumList/search3).
pub(crate) fn album_json_entry(id: &str, name: &str, count: i64, duration_ms: i64) -> Value {
    json!({
        "id": id,
        "name": name,
        "artist": ARTIST_NAME,
        "artistId": ARTIST_ID,
        "coverArt": id,
        "songCount": count,
        "duration": duration_ms / 1000,
        "created": chrono::DateTime::from_timestamp(chrono::Utc::now().timestamp(), 0)
            .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        "playCount": 0,
        "album": name,
    })
}

/// Радио YouTube Music от трека: очередь похожих песен, метаданные сразу
/// пишутся в теневую БД, чтобы стрим работал без повторных запросов.
pub async fn radio(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
    limit: usize,
) -> Result<Vec<Value>> {
    let cookies = load_cookies(db, user_id).await?.unwrap_or_default();
    let songs = innertube::radio(&state.client, &cookies, video_id, limit).await?;
    remember(db, &songs.iter().collect::<Vec<_>>()).await?;
    Ok(songs.iter().map(song_json).collect())
}

// ---------------------------------------------------------------------------
// Covers
// ---------------------------------------------------------------------------

/// Обложка трека нужного размера. Google отдаёт квадрат любого размера по
/// scale-суффиксу URL — без пересжатия на сервере. Ответ кэшируется в памяти
/// (TTL 12 ч, не более COVER_CACHE_LIMIT записей), помечается ETag и
/// долгим Cache-Control: гриды OpenSubsonic клиентов перестают бить
/// по CDN на каждую отрисовку, а повторные запросы отдаются за микросекунды
/// или отбиваются 304 Not Modified.
pub async fn serve_cover(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
    size: Option<u32>,
    if_none_match: Option<&str>,
) -> Response {
    let Some(meta) = ensure_meta(state, db, user_id, video_id).await.ok() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let requested = size.unwrap_or(544).clamp(32, 544);
    let cache_key = (video_id.to_string(), requested);

    if let Some(cached) = state.covers.lock().await.get(&cache_key) {
        if cached.at.elapsed() < COVER_TTL {
            return cover_response(cached.clone(), if_none_match);
        }
    }

    let url_str = thumbnail_at_size(&meta.thumbnail, requested);
    let Ok(url) = reqwest::Url::parse(&url_str) else {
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
                Ok(bytes) => {
                    let mut hasher = Sha1::new();
                    hasher.update(&bytes);
                    let etag = format!("\"{}\"", hex::encode(hasher.finalize()));
                    let cached = CachedCover {
                        content_type,
                        bytes,
                        etag: etag.clone(),
                        at: Instant::now(),
                    };
                    let mut covers = state.covers.lock().await;
                    if covers.len() >= COVER_CACHE_LIMIT {
                        if let Some(oldest) = covers
                            .iter()
                            .min_by_key(|(_, entry)| entry.at)
                            .map(|(key, _)| key.clone())
                        {
                            covers.remove(&oldest);
                        }
                    }
                    covers.insert(cache_key, cached.clone());
                    drop(covers);
                    cover_response(cached, if_none_match)
                }
                Err(_) => StatusCode::BAD_GATEWAY.into_response(),
            }
        }
        _ => StatusCode::BAD_GATEWAY.into_response(),
    }
}

/// Ответ с обложкой: ETag/If-None-Match -> 304, иначе байты с долгим кэшем.
fn cover_response(cached: CachedCover, if_none_match: Option<&str>) -> Response {
    let not_modified = if_none_match
        .map(|incoming| normalize_etag(incoming) == normalize_etag(&cached.etag))
        .unwrap_or(false);
    let builder = Response::builder()
        .header(header::CONTENT_TYPE, cached.content_type)
        .header(header::CACHE_CONTROL, "public, max-age=1209600")
        .header(header::ETAG, cached.etag);
    if not_modified {
        builder
            .status(StatusCode::NOT_MODIFIED)
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
    } else {
        builder
            .status(StatusCode::OK)
            .body(Body::from(cached.bytes))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
    }
}

/// «W/\"abc\"» и «\"abc\"» — одно и то же: снимаем weak-префикс и кавычки.
pub(crate) fn normalize_etag(value: &str) -> String {
    value
        .trim()
        .trim_start_matches("W/")
        .trim_matches('"')
        .to_string()
}

/// Пересобрать scale-суффикс googleusercontent под запрошенный размер:
/// клиент просит миниатюры 64–300 px, а скачивать 544 px на каждую ячейку
/// сетки — лишние мегабайты и тормоза.
fn thumbnail_at_size(url: &str, size: u32) -> String {
    if url.contains("googleusercontent.com") {
        if let Some((base, tail)) = url.rsplit_once('=') {
            if tail.starts_with('w') || tail.starts_with('s') {
                return format!("{base}=w{size}-h{size}-l90-rj");
            }
        }
    }
    url.to_string()
}

/// Обложка виртуального альбома: id вида `ytm-album-…` — берём обложку
/// любого трека альбома.
pub async fn serve_album_cover(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    album_id: &str,
    size: Option<u32>,
    if_none_match: Option<&str>,
) -> Response {
    let Some(album) = album_by_id(db, album_id).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(video_id) = album_cover(db, &album.artist, &album.album).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    serve_cover(state, db, user_id, &video_id, size, if_none_match).await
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
    // Live-fallback: метаданных нет в теневой БД — достаём их вживую, но в
    // фоне. Звук не должен ждать сетевого обхода InnerTube: стрим разрешается
    // параллельно, а обложка/скробблинг/поиск доедут следом и лягут в общую
    // теневую БД. Это тот самый «поток, который вживую дёргает YouTube
    // Music». Но звук не зависит от метаданных: YouTube иногда отказывает в
    // player без логина (антибот), а yt-dlp тот же трек резолвит анонимно.
    if track_meta(db, video_id).await.is_none() {
        let client = state.client.clone();
        let db = db.clone();
        let user_id = user_id.to_string();
        let video_id = video_id.to_string();
        tokio::spawn(async move {
            let cookies = load_cookies(&db, &user_id)
                .await
                .ok()
                .flatten()
                .unwrap_or_default();
            match innertube::song_meta(&client, &cookies, &video_id).await {
                Ok(song) => {
                    if let Err(error) = remember(&db, &[&song]).await {
                        tracing::debug!("YouTube Music meta save failed for {video_id}: {error:#}");
                    }
                }
                Err(error) => {
                    tracing::debug!("YouTube Music meta unavailable for {video_id}: {error:#}")
                }
            }
        });
    }

    touch(db, video_id).await;
    sqlx::query("UPDATE ytm_files SET last_used_at = ? WHERE user_id = ? AND video_id = ?")
        .bind(chrono::Utc::now().timestamp())
        .bind(user_id)
        .bind(video_id)
        .execute(db)
        .await
        .ok();

    if let Some(path) = cached_file(db, user_id, video_id).await {
        let ext = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("m4a")
            .to_string();
        return crate::streaming::serve_file(&path, content_type(&ext), headers).await;
    }

    let cookies = load_cookies(db, user_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .unwrap_or_default();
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

    // Cookies из профиля могут протухнуть (SAPISID легко инвалидируется
    // сменой пароля или выходом из аккаунта). Тогда yt-dlp завершается с
    // ошибкой, хотя публичный трек прекрасно резолвится анонимно. Поэтому
    // вторая попытка — без cookies: пользователь получает звук, а не 502.
    // Анонимным профилем cookie-файл не пишем вовсе.
    let first = if cookies.is_empty() {
        run_ytdlp(config, video_id, None).await
    } else {
        let cookie_file = write_cookie_file(cookies).await?;
        let output = run_ytdlp(config, video_id, Some(&cookie_file)).await;
        tokio::fs::remove_file(&cookie_file).await.ok();
        output
    };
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
/// Chunk'и идут конвейером: пока плеер читает один кусок, следующие уже
/// качаются (`PIPELINE_DEPTH` запросов в полёте — HTTP/2 googlevideo
/// мультиплексирует их в одном соединении). Плеер больше не ждёт сетевой
/// обход между 1-МиБ кусками, поэтому буферизация и перемотка заметно живее.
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
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(PIPELINE_DEPTH);
    tokio::spawn(async move {
        // Окна по CHUNK бьём заранее; недочитанное окно (CDN отдал меньше)
        // возвращается в голову очереди и запрашивается с фактической позиции.
        let mut windows: std::collections::VecDeque<(u64, u64)> = Default::default();
        let mut window_start = start;
        while window_start <= end {
            let window_end = (window_start + CHUNK - 1).min(end);
            windows.push_back((window_start, window_end));
            window_start = window_end + 1;
        }

        type Fetch = tokio::task::JoinHandle<Result<Bytes, anyhow::Error>>;
        let mut inflight: std::collections::VecDeque<(u64, u64, Fetch)> = Default::default();
        // Результаты приходят в порядке завершения запросов, а отдавать
        // плееру нужно строго по позициям: корректирующее окно может
        // завершиться позже соседа справа. Готовые куски ждут своей очереди
        // в буфере, ключ — стартовая позиция.
        let mut ready: std::collections::BTreeMap<u64, Bytes> = Default::default();
        let mut next_send = start;

        'outer: loop {
            while inflight.len() < PIPELINE_DEPTH {
                let Some((window_start, window_end)) = windows.pop_front() else {
                    break;
                };
                let client = client.clone();
                let url = url.clone();
                inflight.push_back((
                    window_start,
                    window_end,
                    tokio::spawn(async move {
                        fetch_chunk(&client, &url, window_start, window_end).await
                    }),
                ));
            }

            let Some((window_start, window_end, handle)) = inflight.pop_front() else {
                break;
            };
            let result = handle
                .await
                .unwrap_or_else(|join_error| Err(anyhow!("chunk task failed: {join_error}")));
            match result {
                Ok(bytes) if !bytes.is_empty() => {
                    let expected = window_end - window_start + 1;
                    if (bytes.len() as u64) < expected {
                        // Недочитанное окно запрашиваем заново с фактической
                        // позиции — оно встанет в голову очереди.
                        windows.push_front((window_start + bytes.len() as u64, window_end));
                    }
                    ready.insert(window_start, bytes);
                    while let Some(chunk) = ready.remove(&next_send) {
                        next_send += chunk.len() as u64;
                        if tx.send(Ok(chunk)).await.is_err() {
                            break 'outer;
                        }
                    }
                }
                Ok(_) => break,
                Err(error) => {
                    let _ = tx.send(Err(std::io::Error::other(error.to_string()))).await;
                    break;
                }
            }
        }
        // Хвост: готовые куски, не дошедшие до своего хода (усечение потока
        // пустым ответом посреди окна и т.п.).
        while let Some(chunk) = ready.remove(&next_send) {
            if tx.send(Ok(chunk)).await.is_err() {
                break;
            }
        }
    });

    // Канал как поток: производитель качает наперёд, потребитель (axum)
    // просто вычитывает готовые куски.
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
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
                let now = chrono::Utc::now().timestamp();
                let saved = sqlx::query(
                    "INSERT INTO ytm_files (user_id, video_id, file_path, file_size, cached_at, last_used_at)
                     VALUES (?, ?, ?, ?, ?, ?)
                     ON CONFLICT (user_id, video_id) DO UPDATE SET
                        file_path = excluded.file_path, file_size = excluded.file_size,
                        cached_at = excluded.cached_at, last_used_at = excluded.last_used_at",
                )
                .bind(&key.0)
                .bind(&key.1)
                .bind(&path)
                .bind(written as i64)
                .bind(now)
                .bind(now)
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
        "SELECT user_id, video_id, file_path, file_size FROM ytm_files
         ORDER BY last_used_at DESC",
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
        sqlx::query("DELETE FROM ytm_files WHERE user_id = ? AND video_id = ?")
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

    /// Конвейер прокси против фейкового «CDN» на localhost: сервер режет
    /// любой Range-ответ до 1 МиБ (как googlevideo режет длинные окна),
    /// поэтому проверяются и сшивка нескольких окон по CHUNK, и коррекция
    /// коротких чтений, и побайтовая точность результата. Работает без сети.
    #[tokio::test]
    async fn proxy_pipelines_multi_window_and_corrects_short_reads() {
        // 5 МиБ детерминированных байт: три окна по CHUNK (2+2+1), каждое
        // сервер отдаёт не длиннее 1 МиБ за ответ.
        let data: Vec<u8> = (0..5 * 1024 * 1024u64).map(|i| (i % 251) as u8).collect();
        let data = std::sync::Arc::new(data);
        let size = data.len() as u64;

        async fn range_slice(
            data: std::sync::Arc<Vec<u8>>,
            headers: HeaderMap,
        ) -> axum::response::Response {
            let size = data.len() as u64;
            let (start, end) = headers
                .get(header::RANGE)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| crate::streaming::parse_range(value, size))
                .unwrap_or((0, size - 1));
            let cap_end = (start + 1024 * 1024 - 1).min(end);
            let slice = &data[start as usize..=(cap_end as usize)];
            (
                StatusCode::PARTIAL_CONTENT,
                [
                    (header::CONTENT_TYPE, "audio/mp4"),
                    (
                        header::CONTENT_RANGE,
                        format!("bytes {start}-{cap_end}/{size}").as_str(),
                    ),
                ],
                Bytes::copy_from_slice(slice),
            )
                .into_response()
        }

        let server_data = data.clone();
        let app = axum::Router::new().route(
            "/",
            axum::routing::get(move |headers: HeaderMap| {
                let data = server_data.clone();
                async move { range_slice(data, headers).await }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let state = YtmState::new(None).unwrap();
        let resolved = Resolved {
            url: format!("http://127.0.0.1:{port}/"),
            ext: "m4a".into(),
            size,
            at: Instant::now(),
        };

        // Весь «трек» разом: 3 окна, из них два сервер отдаёт с усечением.
        let mut headers = HeaderMap::new();
        headers.insert(header::RANGE, "bytes=0-5242879".parse().unwrap());
        let response = proxy(&state, &resolved, &headers);
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_RANGE)
                .and_then(|value| value.to_str().ok()),
            Some("bytes 0-5242879/5242880")
        );
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(body.len(), data.len(), "длина после сшивки окон");
        assert!(body.as_ref() == data.as_slice(), "байты совпадают");

        // Диапазон из середины — ровно те же байты, что у источника.
        headers.insert(header::RANGE, "bytes=3145728-4194303".parse().unwrap());
        let response = proxy(&state, &resolved, &headers);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(body.len(), 1024 * 1024);
        assert_eq!(body.as_ref(), &data[3145728..=4194303]);
    }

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
    fn album_ids_are_stable_and_do_not_collide_with_video_ids() {
        let id = album_id_for("Radiohead", "OK Computer");
        assert!(id.starts_with(ALBUM_PREFIX));
        assert_eq!(id, album_id_for("radiohead", "OK COMPUTER"));
        assert_ne!(id, album_id_for("Radiohead", "Pablo Honey"));
        // 16-символьный хвост не проходит валидацию video-id (11 символов).
        assert_eq!(video_id(&id), None);
    }

    /// Конструктор Song для тестов теневой БД.
    fn test_song(id: &str, title: &str, artist: &str, album: &str) -> Song {
        Song {
            video_id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            album_id: None,
            duration_secs: 200,
            thumbnail: String::new(),
        }
    }

    #[tokio::test]
    async fn shadow_db_remember_and_meta_roundtrip() {
        let db = crate::db::test_pool().await;
        let songs = vec![Song {
            video_id: "9bZkp7q19f0".into(),
            title: "Gangnam Style".into(),
            artist: "PSY".into(),
            album: "".into(),
            album_id: None,
            duration_secs: 253,
            thumbnail: "https://i.ytimg.com/vi/9bZkp7q19f0/maxres.jpg".into(),
        }];
        remember(&db, &songs.iter().collect::<Vec<_>>()).await.unwrap();
        // Повторный remember с альбомом не должен затирать пустой альбом… а
        // вот с непустым — должен дополнить метаданные.
        let songs_with_album = vec![Song {
            album: "Psy 6".into(),
            ..songs[0].clone()
        }];
        remember(&db, &songs_with_album.iter().collect::<Vec<_>>())
            .await
            .unwrap();

        let meta = track_meta(&db, "9bZkp7q19f0").await.unwrap();
        assert_eq!(meta.title, "Gangnam Style");
        assert_eq!(meta.artist, "PSY");
        assert_eq!(meta.album, "Psy 6");
        assert_eq!(meta.duration_ms, 253_000);

        let albums = albums(&db).await.unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].album, "Psy 6");
        assert_eq!(albums[0].track_count, 1);
        let tracks = album_tracks(&db, "u", "PSY", "Psy 6").await.unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0]["albumId"], albums[0].id);
        assert_eq!(tracks[0]["artistId"], ARTIST_ID);
    }

    #[tokio::test]
    async fn remember_does_not_downgrade_good_metadata() {
        let db = crate::db::test_pool().await;
        let good = Song {
            video_id: "9bZkp7q19f0".into(),
            title: "Karma Police".into(),
            artist: "Radiohead".into(),
            album: "OK Computer".into(),
            album_id: None,
            duration_secs: 261,
            thumbnail: "https://i.ytimg.com/vi/9bZkp7q19f0/maxres.jpg".into(),
        };
        remember(&db, &[&good]).await.unwrap();

        // Радио и загруженные видео приходят с плейсхолдер-артистом, пустым
        // альбомом, нулевой длительностью и без обложки — это не должно
        // портить запись, собранную из поиска.
        let noisy = Song {
            artist: ARTIST_NAME.into(),
            album: "".into(),
            duration_secs: 0,
            thumbnail: "".into(),
            ..good
        };
        remember(&db, &[&noisy]).await.unwrap();

        let meta = track_meta(&db, "9bZkp7q19f0").await.unwrap();
        assert_eq!(meta.artist, "Radiohead");
        assert_eq!(meta.album, "OK Computer");
        assert_eq!(meta.duration_ms, 261_000);
        assert_eq!(
            meta.thumbnail,
            "https://i.ytimg.com/vi/9bZkp7q19f0/maxres.jpg"
        );
    }

    #[tokio::test]
    async fn remember_never_changes_artist_or_album() {
        let db = crate::db::test_pool().await;
        let first = Song {
            video_id: "9bZkp7q19f0".into(),
            title: "Gangnam Style".into(),
            artist: "PSY".into(),
            album: "Psy 6".into(),
            album_id: None,
            duration_secs: 253,
            thumbnail: "https://i.ytimg.com/vi/9bZkp7q19f0/maxres.jpg".into(),
        };
        remember(&db, &[&first]).await.unwrap();

        // Повторный парсинг той же страницы (другой путь InnerTube) приносит
        // другие строки: артиста с фичей, другой альбом. Скробблы уходят в
        // Last.fm/ListenBrainz под artist/album из теневой БД, поэтому их
        // перезапись разрезала бы историю прослушиваний — закрепляем первое
        // значение.
        let reparsed = Song {
            title: "Gangnam Style (강남스타일) M/V".into(),
            artist: "PSY, Jung Hyo-geun".into(),
            album: "Psy 6th Album Part 1".into(),
            duration_secs: 254,
            ..first.clone()
        };
        remember(&db, &[&reparsed]).await.unwrap();

        let meta = track_meta(&db, "9bZkp7q19f0").await.unwrap();
        assert_eq!(meta.artist, "PSY");
        assert_eq!(meta.album, "Psy 6");
        // Название и длительность не закреплены — берём свежие значения.
        assert_eq!(meta.title, "Gangnam Style (강남스타일) M/V");
        assert_eq!(meta.duration_ms, 254_000);

        // Плейсхолдер «YouTube Music» и пустой альбом не «настоящие» значения:
        // парсинг заполняет их, но настоящее значение снова не меняет.
        let radio = Song {
            video_id: "aaaaaaaaaaa".into(),
            title: "Mixed Track".into(),
            artist: ARTIST_NAME.into(),
            album: String::new(),
            album_id: None,
            duration_secs: 200,
            thumbnail: String::new(),
        };
        remember(&db, &[&radio]).await.unwrap();
        remember(
            &db,
            &[&Song {
                artist: "French 79".into(),
                album: "Olympic".into(),
                ..radio.clone()
            }],
        )
        .await
        .unwrap();
        let meta = track_meta(&db, "aaaaaaaaaaa").await.unwrap();
        assert_eq!(meta.artist, "French 79");
        assert_eq!(meta.album, "Olympic");

        // Третий парсинг поверх заполненных значений уже ничего не меняет.
        remember(
            &db,
            &[&Song {
                artist: "French 79 feat. Sarah Rebecca".into(),
                album: "Olympic (Deluxe)".into(),
                ..radio
            }],
        )
        .await
        .unwrap();
        let meta = track_meta(&db, "aaaaaaaaaaa").await.unwrap();
        assert_eq!(meta.artist, "French 79");
        assert_eq!(meta.album, "Olympic");
    }

    #[tokio::test]
    async fn shadow_search_matches_and_sorts() {
        let db = crate::db::test_pool().await;
        let song = |id: &str, title: &str, artist: &str, album: &str| Song {
            video_id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            album_id: None,
            duration_secs: 200,
            thumbnail: String::new(),
        };
        let songs = [
            song("aaaaaaaaaaa", "Reckoner", "Radiohead", "In Rainbows"),
            song("bbbbbbbbbbb", "Radio Song", "R.E.M.", "Out of Time"),
            song("ccccccccccc", "Creep", "Radiohead", ""),
        ];
        remember(&db, &songs.iter().collect::<Vec<_>>())
            .await
            .unwrap();
        sqlx::query(
            "INSERT OR IGNORE INTO stars (user_id, item_id, item_type, created_at)
             VALUES ('u1', 'ytm-ccccccccccc', 'track', 1)",
        )
        .execute(&db)
        .await
        .unwrap();

        let tracks = search_shadow(&db, Some("u1"), "radio", 10).await.unwrap();
        // Совпадения: «Radio Song» (префикс названия), Creep и Reckoner
        // (артист Radiohead). Префикс поднимает «Radio Song», дальше по
        // алфавиту без регистра.
        let titles: Vec<&str> = tracks
            .iter()
            .filter_map(|track| track["title"].as_str())
            .collect();
        assert_eq!(titles, vec!["Radio Song", "Creep", "Reckoner"]);
        // Звезда подставляется из таблицы звёзд профиля (звёздили «Creep»).
        assert_eq!(tracks[1]["starred"], serde_json::json!(""));
        assert_eq!(tracks[0]["starred"], Value::Null);
        assert_eq!(tracks[2]["starred"], Value::Null);

        // Поиск по альбому тоже работает.
        let by_album = search_shadow(&db, None, "in rainbows", 10).await.unwrap();
        assert_eq!(by_album.len(), 1);
        assert_eq!(by_album[0]["title"], "Reckoner");
        // Без пользователя звезды не подставляются вовсе.
        assert_eq!(by_album[0]["starred"], Value::Null);
    }

    #[test]
    fn like_pattern_escapes_wildcards() {
        assert_eq!(like_pattern("creep"), "%creep%");
        assert_eq!(like_pattern("a_b%c"), "%a\\_b\\%c%");
        assert_eq!(like_pattern("back\\slash"), "%back\\\\slash%");
        // Запрос, начинающийся с %, не теряет экранирование в префиксном бусте.
        let pattern = like_pattern("%ok");
        assert_eq!(pattern, "%\\%ok%");
        assert_eq!(pattern.trim_start_matches('%'), "\\%ok%");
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

    #[tokio::test]
    async fn remember_album_fills_year_track_numbers_and_browse_link() {
        let db = crate::db::test_pool().await;
        // Сначала трек попал из радио: без альбома и артиста.
        let radio_track = test_song("aaaaaaaaaaa", "Airbag", ARTIST_NAME, "");
        remember(&db, &[&radio_track]).await.unwrap();

        let album = innertube::Album {
            browse_id: "MPREb_okcomputer".into(),
            title: "OK Computer".into(),
            artist: "Radiohead".into(),
            year: Some(1997),
            thumbnail: "https://lh3.googleusercontent.com/ok=w544-h544-l90-rj".into(),
            tracks: vec![
                innertube::AlbumTrack {
                    video_id: "aaaaaaaaaaa".into(),
                    title: "Airbag".into(),
                    track_number: Some(1),
                    artist: String::new(),
                    duration_secs: 284,
                },
                innertube::AlbumTrack {
                    video_id: "bbbbbbbbbbb".into(),
                    title: "Paranoid Android".into(),
                    track_number: Some(2),
                    artist: String::new(),
                    duration_secs: 383,
                },
            ],
        };
        remember_album(&db, &album).await.unwrap();

        // Плейсхолдер-артист заменён, год и номер трека заполнены.
        let meta = track_meta(&db, "aaaaaaaaaaa").await.unwrap();
        assert_eq!(meta.artist, "Radiohead");
        assert_eq!(meta.album, "OK Computer");
        assert_eq!(meta.year, Some(1997));
        assert_eq!(meta.track_number, Some(1));

        let hash = album_id_for("Radiohead", "OK Computer");
        let row: Option<(String, String, Option<i64>, i64)> = sqlx::query_as(
            "SELECT browse_id, title, year, track_count FROM ytm_albums WHERE album_hash = ?",
        )
        .bind(&hash)
        .fetch_optional(&db)
        .await
        .unwrap();
        let (browse_id, title, year, track_count) = row.unwrap();
        assert_eq!(browse_id, "MPREb_okcomputer");
        assert_eq!(title, "OK Computer");
        assert_eq!(year, Some(1997));
        assert_eq!(track_count, 2);

        // Треки виртуального альбома упорядочены по номеру трека.
        let tracks = album_tracks(&db, "u", "Radiohead", "OK Computer").await.unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0]["title"], "Airbag");
        assert_eq!(tracks[0]["track"], 1);
        assert_eq!(tracks[1]["year"], 1997);
    }

    #[tokio::test]
    async fn remember_binds_album_browse_id_from_search() {
        let db = crate::db::test_pool().await;
        let song = Song {
            album: "In Rainbows".into(),
            album_id: Some("MPREb_inrainbows".into()),
            ..test_song("ccccccccccc", "Reckoner", "Radiohead", "x")
        };
        remember(&db, &[&song]).await.unwrap();
        let hash = album_id_for("Radiohead", "In Rainbows");
        let row: Option<(String,)> =
            sqlx::query_as("SELECT browse_id FROM ytm_albums WHERE album_hash = ?")
                .bind(&hash)
                .fetch_optional(&db)
                .await
                .unwrap();
        assert_eq!(row.map(|r| r.0), Some("MPREb_inrainbows".to_string()));
    }

    #[test]
    fn genre_album_ids_are_stable() {
        assert_eq!(genre_album_id("Рок"), genre_album_id("рок"));
        assert!(genre_album_id("Джаз").starts_with(GENRE_PREFIX));
        assert_ne!(genre_album_id("Рок"), genre_album_id("Джаз"));
    }

    #[test]
    fn thumbnails_resize_by_url_suffix() {
        assert_eq!(
            thumbnail_at_size(
                "https://lh3.googleusercontent.com/abc=w544-h544-l90-rj",
                128
            ),
            "https://lh3.googleusercontent.com/abc=w128-h128-l90-rj"
        );
        assert_eq!(
            thumbnail_at_size("https://lh3.googleusercontent.com/abc=s544", 96),
            "https://lh3.googleusercontent.com/abc=w96-h96-l90-rj"
        );
        // ytimg-ссылки не трогаем: другой формат размеров.
        assert_eq!(
            thumbnail_at_size("https://i.ytimg.com/vi/xyz/maxres.jpg", 64),
            "https://i.ytimg.com/vi/xyz/maxres.jpg"
        );
    }

    #[test]
    fn etags_match_with_weak_and_quotes() {
        assert_eq!(normalize_etag("W/\"abc\""), "abc");
        assert_eq!(normalize_etag("\"abc\""), "abc");
        assert_eq!(normalize_etag("abc"), "abc");
        assert_ne!(normalize_etag("abc"), "abd");
    }
}
