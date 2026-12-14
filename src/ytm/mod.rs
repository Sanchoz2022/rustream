//! YouTube Music, bound to local profiles: each user connects their own
//! cookies, and every search, stream and cache entry is keyed by user id.
//! Nothing a user does with YouTube Music is visible to or reusable by others.

#![allow(clippy::type_complexity)]

pub mod catalog;
pub mod cookies;
pub mod innertube;
pub mod sidecar;

use anyhow::{anyhow, Result};
use axum::{
    body::Body,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use bytes::Bytes;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use sqlx::{QueryBuilder, SqlitePool};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;

use crate::config::Config;
use cookies::Cookie;
use innertube::{Account, Song};
use sidecar::Sidecar;

pub const ID_PREFIX: &str = "ytm-";
/// Виртуальный артист «YouTube Music» в каталоге Subsonic: под ним лежат
/// альбомы, собранные из теневой БД метаданных.
pub const ARTIST_ID: &str = "ytm";
pub const ARTIST_NAME: &str = "YouTube Music";
pub const ALBUM_PREFIX: &str = "ytm-album-";
pub const ARTIST_PREFIX: &str = "ytm-artist-";
/// Виртуальные артисты-группы каталога: «YouTube Music · A–E» и т.п.
/// Один корневой артист `ytm` со всем каталогом не помещается в ответ
/// мобильного клиента, поэтому каталог разложен по группам букв.
pub const GROUP_PREFIX: &str = "ytm-group-";

pub struct LetterGroup {
    pub id: &'static str,
    pub label: &'static str,
    from: char,
    to: char,
}

impl LetterGroup {
    pub fn name(&self) -> String {
        format!("{ARTIST_NAME} · {}", self.label)
    }

    pub fn contains(&self, ch: char) -> bool {
        match self.id {
            "ytm-group-hash" => !ch.is_alphanumeric(),
            "ytm-group-digits" => ch.is_ascii_digit(),
            _ => {
                let ch = ch.to_uppercase().next().unwrap_or(ch);
                ch >= self.from && ch <= self.to
            }
        }
    }
}

/// Не больше ~30 групп: латиница и кириллица нарезаны диапазонами.
pub const LETTER_GROUPS: &[LetterGroup] = &[
    LetterGroup {
        id: "ytm-group-hash",
        label: "#",
        from: '\0',
        to: '\0',
    },
    LetterGroup {
        id: "ytm-group-digits",
        label: "0–9",
        from: '\0',
        to: '\0',
    },
    LetterGroup {
        id: "ytm-group-a-e",
        label: "A–E",
        from: 'A',
        to: 'E',
    },
    LetterGroup {
        id: "ytm-group-f-j",
        label: "F–J",
        from: 'F',
        to: 'J',
    },
    LetterGroup {
        id: "ytm-group-k-o",
        label: "K–O",
        from: 'K',
        to: 'O',
    },
    LetterGroup {
        id: "ytm-group-p-t",
        label: "P–T",
        from: 'P',
        to: 'T',
    },
    LetterGroup {
        id: "ytm-group-u-z",
        label: "U–Z",
        from: 'U',
        to: 'Z',
    },
    LetterGroup {
        id: "ytm-group-cyr-a-e",
        label: "А–Е",
        from: 'А',
        to: 'Е',
    },
    LetterGroup {
        id: "ytm-group-cyr-zh-l",
        label: "Ж–Л",
        from: 'Ж',
        to: 'Л',
    },
    LetterGroup {
        id: "ytm-group-cyr-m-r",
        label: "М–Р",
        from: 'М',
        to: 'Р',
    },
    LetterGroup {
        id: "ytm-group-cyr-s-h",
        label: "С–Х",
        from: 'С',
        to: 'Х',
    },
    LetterGroup {
        id: "ytm-group-cyr-c-ya",
        label: "Ц–Я",
        from: 'Ц',
        to: 'Я',
    },
];

pub fn group_for(artist: &str) -> &'static LetterGroup {
    let first = artist.trim().chars().next().unwrap_or('#');
    LETTER_GROUPS
        .iter()
        .find(|group| group.contains(first))
        .unwrap_or(&LETTER_GROUPS[0])
}

pub fn group_by_id(id: &str) -> Option<&'static LetterGroup> {
    id.starts_with(GROUP_PREFIX)
        .then(|| LETTER_GROUPS.iter().find(|group| group.id == id))
        .flatten()
}
/// Префикс, которым промежуточная сборка помечала те же id (`yt:<rest>`).
/// Такой id принимается на входе и приводится к каноническому.
pub const LEGACY_PREFIX: &str = "yt:";
/// googlevideo throttles long un-ranged downloads to real-time speed, but
/// serves small ranges at full speed, so everything is fetched in chunks.
/// 1 МиБ — крупный кусок, который CDN отдаёт на полной скорости, и при этом
/// достаточно мелкий, чтобы Range-запросы не душились.
const CHUNK: u64 = 1024 * 1024;
/// Сколько Range-запросов к CDN держать в полёте одновременно при проксировании
/// потока: пока плеер читает один кусок, следующий уже качается.
const PIPELINE_DEPTH: usize = 4;
const RESOLVE_TTL: Duration = Duration::from_secs(4 * 3600);
const YTDLP_TIMEOUT: Duration = Duration::from_secs(60);
/// Сколько ждём sidecar, прежде чем отдать уже сохранённые метаданные.
/// Жанры из MusicBrainz иногда думают пару секунд, но страница не должна
/// зависать, если sidecar лёг.
const SIDECAR_TIMEOUT: Duration = Duration::from_secs(8);
/// Сколько живёт отметка о снятии лайка (`ytm_unlikes`), если YouTube так и
/// продолжает показывать трек в liked. Внутри этого срока сверка повторяет
/// снятие, чтобы устаревший список не вернул звезду в избранное; после — лайк
/// в аккаунте считается поставленным заново и побеждает.
const UNLIKE_GRACE: i64 = 2 * 3600;

#[derive(Clone)]
struct Resolved {
    url: String,
    ext: String,
    size: u64,
    at: Instant,
}

pub struct YtmState {
    pub client: reqwest::Client,
    resolved: Mutex<HashMap<(String, String), Resolved>>,
    downloading: Arc<Mutex<HashSet<(String, String)>>>,
    /// Optional `ytmusicapi` sidecar: richer album/artist metadata and genres.
    sidecar: Option<Sidecar>,
    /// Пока стоит эта метка, анонимный InnerTube `player` считается
    /// нерабочим: без JS-рантайма YouTube отвечает UNPLAYABLE, и каждый
    /// резолв тратил бы время на заведомо провальный запрос.
    anonymous_down: Mutex<Option<Instant>>,
}

impl YtmState {
    pub fn new(proxy: Option<&str>, sidecar_url: Option<&str>) -> Result<Self> {
        let mut builder = reqwest::Client::builder()
            .user_agent(innertube::USER_AGENT)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30));
        // YouTube is unreachable from some networks; a proxy fixes both the
        // API calls and the audio CDN.
        if let Some(proxy) = proxy.filter(|proxy| !proxy.trim().is_empty()) {
            builder = builder.proxy(reqwest::Proxy::all(proxy)?);
        }
        let sidecar = sidecar_url
            .filter(|url| !url.trim().is_empty())
            .map(|url| Sidecar::new(url, proxy))
            .transpose()?;
        Ok(Self {
            client: builder.build()?,
            resolved: Mutex::new(HashMap::new()),
            downloading: Arc::new(Mutex::new(HashSet::new())),
            sidecar,
            anonymous_down: Mutex::new(None),
        })
    }

    /// Sidecar client, if the server is configured with one.
    pub fn sidecar(&self) -> Option<&Sidecar> {
        self.sidecar.as_ref()
    }
}

/// Канонический id каталога YouTube Music: `ytm` (виртуальный артист),
/// `ytm-<videoId>`, `ytm-album-<hash>`, `ytm-artist-<hash>`. Id с префиксом
/// `yt:` возвращаются к нему, всё остальное — `None`.
pub fn canonical_id(id: &str) -> Option<String> {
    if id == ARTIST_ID || id.starts_with(ID_PREFIX) {
        return Some(id.to_string());
    }
    let rest = id.strip_prefix(LEGACY_PREFIX)?;
    Some(format!("{}{}", ID_PREFIX, rest))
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

/// Трек из ответа sidecar в общую форму `Song`.
fn song_from_sidecar(track: sidecar::Track) -> Song {
    Song {
        credits: track
            .artists
            .iter()
            .map(|a| (a.name.clone(), a.id.clone()))
            .collect(),
        video_id: track.video_id,
        title: track.title,
        artist: sidecar::join_artists(&track.artists),
        album: track.album,
        duration_secs: track.duration_seconds,
        thumbnail: track.thumbnail,
        artist_id: sidecar::first_artist_id(&track.artists),
        album_id: track.album_id,
        year: track.year,
        track: track.track_number,
        genre: None,
        created_at: chrono::Utc::now().timestamp(),
    }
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
    // Зеркало плейлистов библиотеки — личные данные профиля. Локальные
    // плейлисты пользователя не трогаем.
    sqlx::query(
        "DELETE FROM playlist_tracks WHERE playlist_id IN (
             SELECT playlist_id FROM playlists
             WHERE user_id = ? AND playlist_id LIKE 'ytm-pl-%'
         )",
    )
    .bind(user_id)
    .execute(db)
    .await?;
    sqlx::query("DELETE FROM playlists WHERE user_id = ? AND playlist_id LIKE 'ytm-pl-%'")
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
    let cookies = load_cookies(db, user_id).await?;
    let songs = match listing {
        Listing::Search(query) => {
            // Теневая БД даёт мгновенный результат без сети: всё, что сервер
            // уже видел (поиски, лайки, радио, рекомендации), находится даже
            // когда YouTube отвечает медленно. Живой поиск добавляет свежее
            // поверх, без дублей.
            let mut songs = shadow_songs(db, &query, limit).await?;
            // Sidecar работает без cookies: поиск доступен и анонимному
            // профилю. InnerTube по-прежнему требует cookies пользователя.
            let live = match state.sidecar() {
                Some(sidecar) => match sidecar.search_songs(&query, limit).await {
                    Ok(tracks) => tracks.into_iter().map(song_from_sidecar).collect(),
                    Err(error) => {
                        tracing::debug!("ytmusicapi search failed: {error}");
                        match &cookies {
                            Some(cookies) => {
                                innertube::search(&state.client, cookies, &query, limit).await?
                            }
                            None => Vec::new(),
                        }
                    }
                },
                None => match &cookies {
                    Some(cookies) => {
                        innertube::search(&state.client, cookies, &query, limit).await?
                    }
                    None => return Ok(None),
                },
            };
            for song in live {
                if !songs
                    .iter()
                    .any(|(existing, _)| existing.video_id == song.video_id)
                {
                    songs.push((song, 0));
                }
            }
            songs.into_iter().map(|(song, _)| song).collect()
        }
        Listing::Liked => {
            let Some(cookies) = cookies else {
                return Ok(None);
            };
            innertube::liked(&state.client, &cookies, limit).await?
        }
    };
    remember(db, &songs).await?;
    Ok(Some(songs.iter().map(song_json).collect()))
}

/// Короткий запрос (< 4 символов) ищет только начало слова: первое слово
/// строки или слово после пробела. Длинный — любую подстроку.
pub(crate) fn like_short(query: &str) -> bool {
    query.trim().chars().count() < 4
}

/// `%запрос%` для LIKE с ESCAPE '\': экранируем сам бэкслеш, затем % и _.
/// Для короткого запроса шаблон требует пробел перед словом.
pub(crate) fn like_pattern(query: &str, short: bool) -> String {
    let escaped = query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    if short {
        format!("% {escaped}%")
    } else {
        format!("%{escaped}%")
    }
}

/// Условие LIKE по колонке (параметр `?1`): для короткого запроса строка
/// получает пробел спереди, поэтому шаблон `% слово%` ловит первое слово и
/// слова после пробела, но не середину слова.
pub(crate) fn like_column(column: &str, short: bool) -> String {
    if short {
        format!("(' ' || {column}) LIKE ?1 ESCAPE '\\'")
    } else {
        format!("{column} LIKE ?1 ESCAPE '\\'")
    }
}

/// Строки теневой БД в форме `Song` вместе с числом прослушиваний: по нему
/// ранжируется выдача, без отдельного запроса к `plays`.
async fn shadow_songs(db: &SqlitePool, query: &str, limit: usize) -> Result<Vec<(Song, i64)>> {
    let query = query.trim();
    let short = like_short(query);
    let pattern = like_pattern(query, short);
    let prefix = pattern.trim_start_matches('%').to_string();
    let by_title = like_column("title", short);
    let by_artist = like_column("artist", short);
    let by_album = like_column("album", short);
    let sql = format!(
        "SELECT video_id, title, artist, album, duration_ms, thumbnail, year, track,
                (SELECT COUNT(*) FROM plays p
                 WHERE p.track_id = 'ytm-' || ytm_tracks.video_id) AS plays
         FROM ytm_tracks
         WHERE {by_title} OR {by_artist} OR {by_album}
         ORDER BY CASE WHEN title LIKE ?2 ESCAPE '\\' THEN 0 ELSE 1 END,
                  title COLLATE NOCASE
         LIMIT ?3",
    );
    let rows: Vec<(
        String,
        String,
        String,
        String,
        i64,
        String,
        Option<i64>,
        Option<i64>,
        i64,
    )> = sqlx::query_as(&sql)
        .bind(&pattern)
        .bind(&prefix)
        .bind(limit as i64)
        .fetch_all(db)
        .await?;

    Ok(rows
        .into_iter()
        .map(
            |(video_id, title, artist, album, duration_ms, thumbnail, year, track, plays)| {
                (
                    Song {
                        credits: vec![],
                        video_id,
                        title,
                        artist,
                        album,
                        duration_secs: duration_ms / 1000,
                        thumbnail,
                        artist_id: String::new(),
                        album_id: String::new(),
                        year,
                        track,
                        genre: None,
                        created_at: chrono::Utc::now().timestamp(),
                    },
                    plays,
                )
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
    let songs = search_shadow_songs(db, query, limit).await?;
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
    Ok(songs
        .iter()
        .map(|song| {
            let id = format!("{ID_PREFIX}{}", song.video_id);
            track_json(
                &song.video_id,
                &song.title,
                &song.artist,
                &song.album,
                song.duration_secs * 1000,
                starred.contains(&id),
                chrono::Utc::now().timestamp(),
                song.year,
                song.track,
                None,
            )
        })
        .collect())
}

/// Returns raw Song structs for internal use (providers, etc.).
pub async fn search_shadow_songs(db: &SqlitePool, query: &str, limit: usize) -> Result<Vec<Song>> {
    Ok(shadow_songs(db, query, limit)
        .await?
        .into_iter()
        .map(|(song, _)| song)
        .collect())
}

/// Мгновенная выдача теневой БД: треки, альбомы и артисты с числом
/// прослушиваний. Поиск отдаёт её, не дожидаясь живого InnerTube.
pub struct ShadowHits {
    pub tracks: Vec<(Song, i64)>,
    pub albums: Vec<(YtmAlbum, i64)>,
    pub artists: Vec<(YtmArtist, i64)>,
}

pub async fn search_shadow_hits(db: &SqlitePool, query: &str, limit: usize) -> Result<ShadowHits> {
    let (tracks, albums, artists) = tokio::join!(
        shadow_songs(db, query, limit),
        shadow_albums(db, query, limit),
        shadow_artists(db, query, limit),
    );
    Ok(ShadowHits {
        tracks: tracks?,
        albums: albums?,
        artists: artists?,
    })
}

/// Строка каталога из результата поиска InnerTube: отдаётся сразу, не
/// дожидаясь фоновой записи в БД.
pub fn search_album_row(album: &innertube::Album) -> YtmAlbum {
    YtmAlbum {
        id: album_id_for(&album.artist, &album.title),
        browse_id: album.browse_id.clone(),
        album: album.title.clone(),
        artist: album.artist.clone(),
        artist_id: artist_id_for(&album.artist),
        year: album.year,
        genre: None,
        track_count: album.track_count,
        duration_ms: 0,
        created_at: chrono::Utc::now().timestamp(),
    }
}

pub fn search_artist_row(artist: &innertube::Artist, album_count: i64) -> YtmArtist {
    YtmArtist {
        artist_id: artist_id_for(&artist.name),
        browse_id: artist.browse_id.clone(),
        name: artist.name.clone(),
        thumbnail: artist.thumbnail.clone(),
        description: artist.description.clone(),
        created_at: chrono::Utc::now().timestamp(),
        album_count,
    }
}

/// Альбомы каталога по запросу вместе с числом прослушиваний для
/// ранжирования. Прячутся только альбомы с подтверждённым нулём треков
/// (`track_count_confirmed`) и пустым названием: `track_count = 0` у
/// неоткрытого альбома — не повод выкидывать его из выдачи.
async fn shadow_albums(db: &SqlitePool, query: &str, limit: usize) -> Result<Vec<(YtmAlbum, i64)>> {
    let query = query.trim();
    let short = like_short(query);
    let pattern = like_pattern(query, short);
    let by_title = like_column("a.title", short);
    let by_artist = like_column("a.artist", short);
    type Row = (
        String,
        String,
        String,
        String,
        String,
        Option<i64>,
        Option<String>,
        i64,
        i64,
        i64,
        i64,
    );
    let sql = format!(
        "SELECT a.album_id, a.browse_id, a.title, a.artist, a.artist_id, a.year, a.genre,
                a.track_count, a.duration_ms, a.created_at,
                (SELECT COUNT(*) FROM plays p JOIN ytm_tracks t
                   ON p.track_id = 'ytm-' || t.video_id
                 WHERE t.album = a.title AND t.artist = a.artist) AS plays
         FROM ytm_albums a
         WHERE {VISIBLE_ALBUM} AND ({by_title} OR {by_artist})
         ORDER BY a.track_count DESC, a.title COLLATE NOCASE
         LIMIT ?2",
    );
    let rows: Vec<Row> = sqlx::query_as(&sql)
        .bind(&pattern)
        .bind(limit.clamp(1, 100) as i64)
        .fetch_all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(
            |(
                album_id,
                browse_id,
                title,
                artist,
                owner,
                year,
                genre,
                count,
                duration,
                created,
                plays,
            )| {
                (
                    YtmAlbum {
                        id: album_id,
                        browse_id,
                        album: title,
                        artist,
                        artist_id: owner,
                        year,
                        genre,
                        track_count: count,
                        duration_ms: duration,
                        created_at: created,
                    },
                    plays,
                )
            },
        )
        .collect())
}

/// Артисты каталога по запросу вместе с числом прослушиваний. `album_count`
/// считается подзапросом по `ytm_albums`: счётчик всегда соответствует
/// видимой выдаче, даже если альбомы ещё не открывались.
async fn shadow_artists(
    db: &SqlitePool,
    query: &str,
    limit: usize,
) -> Result<Vec<(YtmArtist, i64)>> {
    let query = query.trim();
    let short = like_short(query);
    let pattern = like_pattern(query, short);
    let by_name = like_column("ar.name", short);
    let rows: Vec<(String, String, String, String, String, i64, i64, i64)> =
        sqlx::query_as(&format!(
            "SELECT ar.artist_id, ar.browse_id, ar.name, ar.thumbnail, ar.description,
                ar.created_at,
                (SELECT COUNT(*) FROM plays p JOIN ytm_tracks t
                   ON p.track_id = 'ytm-' || t.video_id
                 WHERE t.artist = ar.name) AS plays,
                (SELECT COUNT(*) FROM ytm_tracks t WHERE t.artist = ar.name) AS tracks
         FROM ytm_artists ar
         WHERE trim(ar.name) != '' AND {by_name}
         ORDER BY ar.name COLLATE NOCASE
         LIMIT ?2",
        ))
        .bind(&pattern)
        .bind(limit.clamp(1, 100) as i64)
        .fetch_all(db)
        .await?;

    // Счётчик — тот же, что на странице артиста, одним запросом на всю выдачу.
    let ids: Vec<String> = rows.iter().map(|row| row.0.clone()).collect();
    let counts = artist_album_counts(db, &ids).await?;
    // Артист без альбомов, треков и прослушиваний — шум выдачи, кроме
    // точного совпадения имени с запросом.
    let key = query.to_lowercase();
    Ok(rows
        .into_iter()
        .filter(|row| {
            row.6 > 0
                || row.7 > 0
                || counts.get(&row.0).copied().unwrap_or(0) > 0
                || row.2.to_lowercase() == key
        })
        .map(
            |(artist_id, browse_id, name, thumbnail, description, created_at, plays, _tracks)| {
                let album_count = counts.get(&artist_id).copied().unwrap_or(0);
                (
                    YtmArtist {
                        artist_id,
                        browse_id,
                        name,
                        thumbnail,
                        description,
                        created_at,
                        album_count,
                    },
                    plays,
                )
            },
        )
        .collect())
}

/// Артисты каталога по запросу (id канонический, `ytm-artist-<hash>`).
/// Поиск-хаб берёт артистов вместе с прослушиваниями через
/// `search_shadow_hits`, но функция нужна тестам.
#[allow(dead_code)]
pub async fn search_shadow_artists(
    db: &SqlitePool,
    query: &str,
    limit: usize,
) -> Result<Vec<YtmArtist>> {
    Ok(shadow_artists(db, query, limit)
        .await?
        .into_iter()
        .map(|(artist, _)| artist)
        .collect())
}

/// Кладёт альбом из поиска InnerTube в каталог, чтобы getAlbum сразу
/// открывался по каноническому id, не дожидаясь импорта треков.
pub async fn remember_search_album(db: &SqlitePool, album: &innertube::Album) -> Result<YtmAlbum> {
    let now = chrono::Utc::now().timestamp();
    let mut tx = db.begin().await?;
    let name = if album.artist_id.is_empty() {
        catalog::split_names(&album.artist)
            .into_iter()
            .next()
            .unwrap_or_default()
    } else {
        album.artist.clone()
    };
    if name.is_empty() || name == ARTIST_NAME {
        return Err(anyhow!("missing artist"));
    }
    let artist_id = catalog::artist(&mut tx, &name, &album.artist_id, now).await?;
    if !album.release_type.is_empty() && !album.browse_id.is_empty() {
        sqlx::query("UPDATE ytm_albums SET release_type=? WHERE browse_id=?")
            .bind(&album.release_type)
            .bind(&album.browse_id)
            .execute(&mut *tx)
            .await?;
    }
    if album.track_count <= 0 {
        tx.commit().await?;
        return Err(anyhow!("unconfirmed search album"));
    }
    let id = catalog::identity(&mut tx, &name, &album.title, &album.browse_id, "").await?;
    sqlx::query(
        "INSERT INTO ytm_albums
             (album_id, browse_id, title, artist, artist_id, year, track_count,
              track_count_confirmed, thumbnail, created_at, synced_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (album_id) DO UPDATE SET
             browse_id = CASE WHEN excluded.browse_id != '' THEN excluded.browse_id ELSE ytm_albums.browse_id END,
             year = COALESCE(excluded.year, ytm_albums.year),
             track_count = CASE WHEN excluded.track_count > 0 THEN excluded.track_count ELSE ytm_albums.track_count END,
             track_count_confirmed = CASE
                 WHEN excluded.track_count > 0 THEN 1
                 ELSE ytm_albums.track_count_confirmed END,
             thumbnail = CASE WHEN excluded.thumbnail != '' THEN excluded.thumbnail ELSE ytm_albums.thumbnail END",
    )
    .bind(&id)
    .bind(&album.browse_id)
    .bind(&album.title)
    .bind(&name)
    .bind(&artist_id)
    .bind(album.year)
    .bind(album.track_count)
    .bind(i64::from(album.track_count > 0))
    .bind(&album.thumbnail)
    .bind(now)
    .bind(now)
    .execute(&mut *tx).await?;
    sqlx::query("UPDATE ytm_albums SET identity_key=?,release_type=coalesce(nullif(?,''),release_type) WHERE album_id=?")
    .bind(album_id_for(&normalize_key(&name),&normalize_key(&album.title))).bind(&album.release_type).bind(&id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(YtmAlbum {
        id,
        browse_id: album.browse_id.clone(),
        album: album.title.clone(),
        artist: name,
        artist_id,
        year: album.year,
        genre: None,
        track_count: album.track_count,
        duration_ms: 0,
        created_at: now,
    })
}

/// Кладёт артиста из поиска InnerTube в каталог: страница артиста тогда
/// открывается по id из выдачи, а не отвечает «Artist not found».
pub async fn remember_search_artist(
    db: &SqlitePool,
    artist: &innertube::Artist,
) -> Result<YtmArtist> {
    let now = chrono::Utc::now().timestamp();
    let mut tx = db.begin().await?;
    let artist_id = catalog::artist(&mut tx, &artist.name, &artist.browse_id, now).await?;
    sqlx::query(
        "INSERT INTO ytm_artists
             (artist_id, browse_id, name, thumbnail, description, created_at, synced_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (artist_id) DO UPDATE SET
             browse_id = CASE WHEN excluded.browse_id != '' THEN excluded.browse_id ELSE ytm_artists.browse_id END,
             name = excluded.name,
             thumbnail = CASE WHEN excluded.thumbnail != '' THEN excluded.thumbnail ELSE ytm_artists.thumbnail END",
    )
    .bind(&artist_id)
    .bind(&artist.browse_id)
    .bind(&artist.name)
    .bind(&artist.thumbnail)
    .bind(&artist.description)
    .bind(now)
    .bind(now)
    .execute(&mut *tx).await?;
    tx.commit().await?;
    let album_count = artist_album_count(db, &artist_id).await?;
    Ok(YtmArtist {
        artist_id,
        browse_id: artist.browse_id.clone(),
        name: artist.name.clone(),
        thumbnail: artist.thumbnail.clone(),
        description: artist.description.clone(),
        created_at: now,
        album_count,
    })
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
    let songs = match state.sidecar() {
        Some(sidecar) => match sidecar.search_songs(query, limit).await {
            Ok(tracks) => tracks.into_iter().map(song_from_sidecar).collect(),
            Err(error) => {
                tracing::debug!("ytmusicapi search failed: {error}");
                innertube::search(&state.client, &[], query, limit).await?
            }
        },
        None => innertube::search(&state.client, &[], query, limit).await?,
    };
    remember(db, &songs).await?;
    Ok(songs.iter().map(song_json).collect())
}

/// Store metadata in the shared shadow DB so stream, cover and scrobble
/// requests can find the song later without asking YouTube again.
/// Артист и альбом закрепляются при первом появлении трека: парсинг никогда
async fn remember(db: &SqlitePool, songs: &[Song]) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    let mut tx = db.begin().await?;
    for song in songs {
        if song.video_id.is_empty() {
            continue;
        }
        // Обновляем ytm_tracks с новыми полями year и track
        sqlx::query(
            "INSERT INTO ytm_tracks (video_id, title, artist, album, duration_ms, thumbnail, created_at, last_used_at, year, track)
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
                year = CASE WHEN ytm_tracks.year IS NOT NULL THEN ytm_tracks.year
                            ELSE excluded.year END,
                track = CASE WHEN ytm_tracks.track IS NOT NULL THEN ytm_tracks.track
                             ELSE excluded.track END",
        )
        .bind(&song.video_id)
        .bind(&song.title)
        .bind(&song.artist)
        .bind(&song.album)
        .bind(song.duration_secs * 1000)
        .bind(&song.thumbnail)
        .bind(now)
        .bind(now)
        .bind(song.year)
        .bind(song.track)
        .bind(ARTIST_NAME)
        .bind(ARTIST_NAME)
        .execute(&mut *tx)
        .await?;

        let credits = if song.credits.is_empty() && !song.artist_id.is_empty() {
            vec![(song.artist.clone(), song.artist_id.clone())]
        } else if song.credits.iter().any(|(_, uc)| !uc.is_empty()) {
            song.credits.clone()
        } else {
            vec![]
        };
        catalog::link(&mut tx, &song.video_id, &credits, &song.album_id, now).await?;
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
/// Сверка двусторонняя: лайки, снятые на YouTube, убираются из избранного,
/// а снятые в избранном — снимаются в аккаунте (см. `like_sync_plan`).
pub async fn sync_likes(state: &YtmState, db: &SqlitePool, user_id: &str) -> Result<Option<Value>> {
    let Some(cookies) = load_cookies(db, user_id).await? else {
        return Ok(None);
    };
    const LIKED_LIMIT: usize = 500;
    let remote = innertube::liked(&state.client, &cookies, LIKED_LIMIT).await?;
    // Обрезанный лимитом список — это не «столько лайков в аккаунте»: треки
    // за ним сверка просто не видит, поэтому снимать их из избранного нельзя.
    let truncated = remote.len() >= LIKED_LIMIT;
    remember(db, &remote).await?;

    let remote_ids: HashSet<String> = remote.iter().map(|song| song.video_id.clone()).collect();
    let starred: Vec<(String, i64)> = sqlx::query_as(
        "SELECT item_id, created_at FROM stars WHERE user_id = ? AND item_type = 'track' AND item_id LIKE 'ytm-%'",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let local: HashMap<String, i64> = starred
        .into_iter()
        .filter_map(|(item_id, created_at)| {
            Some((item_id.strip_prefix(ID_PREFIX)?.to_string(), created_at))
        })
        .collect();
    let seen: HashMap<String, i64> = sqlx::query_as::<_, (String, i64)>(
        "SELECT video_id, confirmed_at FROM ytm_liked WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let unlikes: HashMap<String, i64> = sqlx::query_as::<_, (String, i64)>(
        "SELECT video_id, created_at FROM ytm_unlikes WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();

    let now = chrono::Utc::now().timestamp();
    let mut plan = like_sync_plan(&remote_ids, &local, &seen, &unlikes, now);
    if truncated {
        // Трек «пропал» только из обрезанного ответа, а не из аккаунта.
        plan.remove_local.clear();
    }
    // Порядок liked-плейлиста: избранное показывает треки в том же порядке.
    let positions: HashMap<&str, i64> = remote
        .iter()
        .enumerate()
        .map(|(index, song)| (song.video_id.as_str(), index as i64))
        .collect();

    let mut added_local = 0;
    for video_id in &plan.add_local {
        let inserted = sqlx::query(
            "INSERT OR IGNORE INTO stars (user_id, item_id, item_type, created_at)
             VALUES (?, ?, 'track', ?)",
        )
        .bind(user_id)
        .bind(format!("{ID_PREFIX}{video_id}"))
        .bind(now)
        .execute(db)
        .await?;
        added_local += inserted.rows_affected();
        // Трек только что пришёл из YouTube — позиция известна сразу, иначе
        // до следующей сверки он оказался бы в конце избранного.
        sqlx::query(
            "INSERT INTO ytm_liked (user_id, video_id, confirmed_at, position) VALUES (?, ?, ?, ?)
             ON CONFLICT(user_id, video_id) DO UPDATE SET
                confirmed_at = excluded.confirmed_at, position = excluded.position",
        )
        .bind(user_id)
        .bind(video_id)
        .bind(now)
        .bind(positions.get(video_id.as_str()).copied())
        .execute(db)
        .await?;
    }

    let mut removed_local = 0;
    for video_id in &plan.remove_local {
        let deleted = sqlx::query(
            "DELETE FROM stars WHERE user_id = ? AND item_type = 'track' AND item_id = ?",
        )
        .bind(user_id)
        .bind(format!("{ID_PREFIX}{video_id}"))
        .execute(db)
        .await?;
        removed_local += deleted.rows_affected();
    }

    for video_id in &plan.confirm {
        sqlx::query(
            "INSERT INTO ytm_liked (user_id, video_id, confirmed_at, position) VALUES (?, ?, ?, ?)
             ON CONFLICT(user_id, video_id) DO UPDATE SET
                confirmed_at = excluded.confirmed_at, position = excluded.position",
        )
        .bind(user_id)
        .bind(video_id)
        .bind(now)
        .bind(positions.get(video_id.as_str()).copied())
        .execute(db)
        .await?;
    }

    for video_id in &plan.forget {
        sqlx::query("DELETE FROM ytm_liked WHERE user_id = ? AND video_id = ?")
            .bind(user_id)
            .bind(video_id)
            .execute(db)
            .await?;
        // Трека больше нет ни в избранном, ни на YouTube: отметка о снятии
        // больше ничего не значит.
        sqlx::query("DELETE FROM ytm_unlikes WHERE user_id = ? AND video_id = ?")
            .bind(user_id)
            .bind(video_id)
            .execute(db)
            .await?;
    }

    let mut added_youtube = 0;
    let mut removed_youtube = 0;
    let mut failed = 0;
    for (video_id, liked) in plan
        .push_like
        .iter()
        .map(|id| (id, true))
        .chain(plan.push_unlike.iter().map(|id| (id, false)))
    {
        match push_like_to_account(state, &cookies, video_id, liked).await {
            Ok(()) if liked => {
                added_youtube += 1;
                sqlx::query(
                    "INSERT INTO ytm_liked (user_id, video_id, confirmed_at) VALUES (?, ?, 0)
                     ON CONFLICT(user_id, video_id) DO NOTHING",
                )
                .bind(user_id)
                .bind(video_id)
                .execute(db)
                .await?;
            }
            Ok(()) => {
                removed_youtube += 1;
                // Отметку не снимаем: пока YouTube всё ещё показывает трек в
                // liked, сверка обязана повторить снятие, иначе устаревший
                // список вернёт звезду в избранное. Отметку уберёт сверка,
                // когда трек исчезнет из liked (или истечёт срок).
                sqlx::query(
                    "INSERT INTO ytm_liked (user_id, video_id, confirmed_at) VALUES (?, ?, 0)
                     ON CONFLICT (user_id, video_id) DO NOTHING",
                )
                .bind(user_id)
                .bind(video_id)
                .execute(db)
                .await?;
            }
            Err(error) => {
                tracing::warn!(
                    "YouTube Music: не удалось {} лайк {video_id}: {error:#}",
                    if liked {
                        "поставить"
                    } else {
                        "снять"
                    }
                );
                failed += 1;
            }
        }
    }

    Ok(Some(json!({
        "likedOnYouTube": remote_ids.len(),
        "addedLocal": added_local,
        "removedLocal": removed_local,
        "addedYouTube": added_youtube,
        "removedYouTube": removed_youtube,
        "failed": failed,
    })))
}

/// Периодическая сверка личных данных с аккаунтом YouTube Music: лайки и
/// плейлисты библиотеки. Лайки идут по diff (один запрос в обычный запуск),
/// плейлисты обновляются только при смене числа треков или раз в сутки, а
/// треки нового плейлиста запрашиваются один раз.
pub async fn run_personal_sync(db: SqlitePool, state: Arc<YtmState>, period: Duration) {
    loop {
        tokio::time::sleep(period).await;
        let users: Vec<(String,)> =
            match sqlx::query_as("SELECT user_id FROM users WHERE ytm_cookies_enc IS NOT NULL")
                .fetch_all(&db)
                .await
            {
                Ok(users) => users,
                Err(error) => {
                    tracing::warn!(
                        "YouTube Music: не удалось прочитать профили для сверки: {error}"
                    );
                    continue;
                }
            };
        for (user_id,) in users {
            match sync_likes(&state, &db, &user_id).await {
                Ok(Some(summary)) => {
                    tracing::debug!("YouTube Music: лайки {user_id} сверены: {summary}")
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!("YouTube Music: сверка лайков {user_id} не удалась: {error:#}")
                }
            }
            match sync_playlists(&state, &db, &user_id).await {
                Ok(Some(summary)) => {
                    let changed = ["created", "updated", "removed", "failed"]
                        .iter()
                        .filter_map(|key| summary.get(key).and_then(Value::as_u64))
                        .sum::<u64>();
                    if changed > 0 {
                        tracing::info!("YouTube Music: плейлисты {user_id} сверены: {summary}");
                    } else {
                        tracing::debug!("YouTube Music: плейлисты {user_id} сверены: {summary}");
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(
                        "YouTube Music: сверка плейлистов {user_id} не удалась: {error:#}"
                    )
                }
            }
        }
    }
}

/// Префикс зеркала плейлистов библиотеки YouTube Music. Локальные плейлисты
/// получают случайный hex-id, так что префикс не конфликтует с ними и служит
/// меткой «только для чтения».
pub const PLAYLIST_PREFIX: &str = "ytm-pl-";
/// Зеркало перезапрашивается не чаще раза в сутки, даже если число треков не
/// изменилось: так подхватывается перестановка треков без запроса на каждый
/// цикл.
const PLAYLIST_REFRESH: i64 = 24 * 3600;
/// Пауза между запросами полных плейлистов: первая сверка библиотеки не
/// должна выглядеть как пачка запросов к YouTube.
const PLAYLIST_PAUSE: Duration = Duration::from_millis(400);
/// Сколько полных плейлистов разрешено запросить за один цикл сверки. Первая
/// сверка большой библиотеки идёт порциями и не занимает sidecar на минуты.
const PLAYLIST_BATCH: usize = 8;

/// Нужно ли перезапрашивать треки зеркала: новый плейлист, изменилось число
/// треков или зеркало старше суток.
fn playlist_needs_refresh(existing: Option<(i64, i64)>, remote_count: i64, now: i64) -> bool {
    match existing {
        None => true,
        Some((count, synced)) => count != remote_count || now - synced > PLAYLIST_REFRESH,
    }
}

/// Синхронизировать плейлисты библиотеки аккаунта в локальный список.
/// Возвращает счётчики, чтобы вызывающий мог залогировать объём работы.
pub async fn sync_playlists(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
) -> Result<Option<Value>> {
    let Some(sidecar) = state.sidecar() else {
        return Ok(None);
    };
    let Some(cookies) = load_cookies(db, user_id).await? else {
        return Ok(None);
    };
    Ok(Some(
        sync_playlists_with(sidecar, db, user_id, &cookies).await?,
    ))
}

/// Ядро сверки без чтения cookies: так его можно проверить на фейковом
/// sidecar, не заводя зашифрованный профиль.
async fn sync_playlists_with(
    sidecar: &Sidecar,
    db: &SqlitePool,
    user_id: &str,
    cookies: &[Cookie],
) -> Result<Value> {
    let remote = sidecar.library_playlists(cookies, 500).await?;
    let now = chrono::Utc::now().timestamp();

    let existing: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT p.playlist_id,
                COALESCE(p.remote_count, 0),
                COALESCE(p.synced_at, 0)
         FROM playlists p
         WHERE p.user_id = ? AND p.playlist_id LIKE 'ytm-pl-%'",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let existing: HashMap<String, (i64, i64)> = existing
        .into_iter()
        .map(|(id, count, synced)| (id, (count, synced)))
        .collect();

    let remote_ids: HashSet<String> = remote
        .iter()
        .filter(|reference| !reference.playlist_id.is_empty())
        .map(|reference| format!("{PLAYLIST_PREFIX}{}", reference.playlist_id))
        .collect();

    // Плейлист удалён в YouTube — убираем и зеркало.
    let mut removed = 0;
    for id in existing.keys() {
        if remote_ids.contains(id) {
            continue;
        }
        sqlx::query("DELETE FROM playlist_tracks WHERE playlist_id = ?")
            .bind(id)
            .execute(db)
            .await?;
        sqlx::query("DELETE FROM playlists WHERE playlist_id = ?")
            .bind(id)
            .execute(db)
            .await?;
        removed += 1;
    }

    let mut created = 0;
    let mut updated = 0;
    let mut skipped = 0;
    let mut deferred = 0;
    let mut failed = 0;
    for reference in remote {
        if reference.playlist_id.is_empty() {
            continue;
        }
        let id = format!("{PLAYLIST_PREFIX}{}", reference.playlist_id);
        let needs_refresh =
            playlist_needs_refresh(existing.get(&id).copied(), reference.count, now);
        if !needs_refresh {
            skipped += 1;
            continue;
        }
        if created + updated + failed >= PLAYLIST_BATCH {
            // The remainder waits for the next cycle: the sidecar serves the
            // interactive requests too and must stay responsive.
            deferred += 1;
            continue;
        }
        let detail = match sidecar.playlist(cookies, &reference.playlist_id).await {
            Ok(detail) => detail,
            Err(error) => {
                // Один сломанный плейлист не должен отменять остальные.
                failed += 1;
                tracing::warn!(
                    "YouTube Music: плейлист {} не получен: {error:#}",
                    reference.playlist_id
                );
                continue;
            }
        };
        remember(
            db,
            &detail
                .tracks
                .iter()
                .cloned()
                .map(song_from_sidecar)
                .collect::<Vec<_>>(),
        )
        .await?;

        let mut tx = db.begin().await?;
        sqlx::query(
            "INSERT INTO playlists
                 (playlist_id, name, owner, user_id, comment, created_at, changed_at,
                  synced_at, remote_count)
             VALUES (?, ?, 'YouTube Music', ?, NULL, ?, ?, ?, ?)
             ON CONFLICT(playlist_id) DO UPDATE SET
                 name = excluded.name,
                 changed_at = excluded.changed_at,
                 synced_at = excluded.synced_at,
                 remote_count = excluded.remote_count",
        )
        .bind(&id)
        .bind(if reference.title.is_empty() {
            detail.title.as_str()
        } else {
            reference.title.as_str()
        })
        .bind(user_id)
        .bind(now)
        .bind(now)
        .bind(now)
        .bind(reference.count)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM playlist_tracks WHERE playlist_id = ?")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        for (position, track) in detail
            .tracks
            .iter()
            .filter(|track| !track.video_id.is_empty())
            .enumerate()
        {
            sqlx::query(
                "INSERT OR REPLACE INTO playlist_tracks (playlist_id, track_id, position)
                 VALUES (?, ?, ?)",
            )
            .bind(&id)
            .bind(format!("{ID_PREFIX}{}", track.video_id))
            .bind(position as i64)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;

        if existing.contains_key(&id) {
            updated += 1;
        } else {
            created += 1;
        }
        tokio::time::sleep(PLAYLIST_PAUSE).await;
    }

    Ok(json!({
        "remote": remote_ids.len(),
        "created": created,
        "updated": updated,
        "skipped": skipped,
        "deferred": deferred,
        "removed": removed,
        "failed": failed,
    }))
}

/// Что именно должен поменять обмен лайками.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct LikeSyncPlan {
    /// YouTube лайкнул трек, которого нет в избранном профиля.
    pub add_local: Vec<String>,
    /// На YouTube лайк снят, а в избранном профиля он ещё есть.
    pub remove_local: Vec<String>,
    /// Локальный лайк, которого YouTube ещё не видел.
    pub push_like: Vec<String>,
    /// Явно снятый в профиле лайк, который YouTube всё ещё показывает в liked.
    pub push_unlike: Vec<String>,
    /// YouTube подтвердил лайк в этом проходе.
    pub confirm: Vec<String>,
    /// Трека больше нет ни локально, ни на YouTube — запись о нём не нужна.
    pub forget: Vec<String>,
}

/// Трёхсторонняя сверка: текущие лайки YouTube, избранное профиля и то, что
/// YouTube показывал в прошлый раз (`seen`, `confirmed_at` из `ytm_liked`).
///
/// Прошлое состояние обязательно: без него снятый на YouTube лайк выглядит
/// как «локальный лайк, которого нет в аккаунте», и сверка возвращала его
/// обратно — и в избранное, и в аккаунт. Обратный случай (снятие в профиле)
/// так же не должен возвращаться из `liked`. `confirmed_at == 0` — лайк уже
/// отправлен, но YouTube ещё не подтвердил его; такой трек не пересылаем и не
/// трогаем, пока он не появится в списке или не пропадёт.
///
/// `local` — id -> `stars.created_at`, `seen` — id -> `confirmed_at`,
/// `unlikes` — id -> `created_at` из `ytm_unlikes`. Снятие уходит в аккаунт
/// только по ней: отсутствие звезды само по себе ничего не значит — звезда
/// пропадает и без желания пользователя, и тогда снятие уезжало в аккаунт
/// YouTube вместе со всем избранным.
pub(crate) fn like_sync_plan(
    remote: &HashSet<String>,
    local: &HashMap<String, i64>,
    seen: &HashMap<String, i64>,
    unlikes: &HashMap<String, i64>,
    now: i64,
) -> LikeSyncPlan {
    let mut plan = LikeSyncPlan::default();

    for (video_id, created_at) in local {
        if remote.contains(video_id) {
            plan.confirm.push(video_id.clone());
            continue;
        }
        match seen.get(video_id) {
            // YouTube подтверждал этот лайк раньше, а сейчас его нет: лайк
            // сняли в аккаунте. Своё «перелайкал после снятия» видно по
            // времени звезды — такой лайк просто доотправляем.
            Some(&confirmed_at) if confirmed_at > 0 => {
                if *created_at <= confirmed_at {
                    plan.remove_local.push(video_id.clone());
                    plan.forget.push(video_id.clone());
                } else {
                    plan.push_like.push(video_id.clone());
                }
            }
            // Уже отправлен, ждём, пока YouTube его покажет.
            Some(_) => {}
            None => plan.push_like.push(video_id.clone()),
        }
    }

    for video_id in seen.keys() {
        if !remote.contains(video_id) && !local.contains_key(video_id) {
            plan.forget.push(video_id.clone());
        }
    }

    for (video_id, created_at) in unlikes {
        if !remote.contains(video_id) {
            // YouTube больше не держит трек в liked: снятие доехало, отметка
            // больше не нужна.
            plan.forget.push(video_id.clone());
        } else if local.contains_key(video_id) {
            // Трек снова в избранном — отметка устарела.
            plan.forget.push(video_id.clone());
        } else if now - created_at > UNLIKE_GRACE {
            // Снятие отправлено давно, а YouTube всё ещё показывает лайк:
            // значит в аккаунте его поставили заново. Действие в аккаунте
            // главнее — отметку убираем и возвращаем звезду.
            plan.forget.push(video_id.clone());
        } else {
            // Снятие доотправляем, пока YouTube держит трек в liked.
            plan.push_unlike.push(video_id.clone());
        }
    }

    for video_id in remote {
        // Избранное — зеркало liked-плейлиста: если звезды нет, а трек в
        // аккаунте лайкнут (и пользователь не снимал его сам), звезду ставим.
        // Раньше здесь стояло «уже подтверждён — не трогать», и пропавшая
        // звезда не возвращалась: профиль показывал 0 из 199.
        if !local.contains_key(video_id) && !plan.push_unlike.contains(video_id) {
            plan.add_local.push(video_id.clone());
        }
    }

    plan.add_local.sort_unstable();
    plan.remove_local.sort_unstable();
    plan.push_like.sort_unstable();
    plan.push_unlike.sort_unstable();
    plan.confirm.sort_unstable();
    plan.forget.sort_unstable();
    // Один и тот же трек может попасть в forget из `seen` и из `ytm_unlikes`.
    plan.forget.dedup();
    plan
}

/// Отправить лайк/снятие лайка в аккаунт: сначала sidecar (эталонная
/// реализация ytmusicapi), затем встроенный InnerTube как запасной путь.
pub async fn push_like_to_account(
    state: &YtmState,
    cookies: &[Cookie],
    video_id: &str,
    liked: bool,
) -> Result<()> {
    if let Some(sidecar) = state.sidecar() {
        let rating = if liked { "LIKE" } else { "INDIFFERENT" };
        match sidecar.rate_song(cookies, video_id, rating).await {
            Ok(()) => return Ok(()),
            Err(error) => tracing::warn!(
                "YouTube Music: sidecar не смог оценить {video_id}: {error:#}; пробуем InnerTube"
            ),
        }
    }
    innertube::set_like(&state.client, cookies, video_id, liked).await
}

/// One rating from the panel, forwarded to the connected account.
/// Отметить явное действие пользователя со звездой YouTube-трека: сверка
/// лайков отправляет в аккаунт только такие снятия (`ytm_unlikes`).
/// Для локальных треков и не-трековых id — no-op.
pub async fn note_star_change(
    db: &SqlitePool,
    user_id: &str,
    track_id: &str,
    liked: bool,
) -> Result<()> {
    let Some(canonical) = canonical_id(track_id) else {
        return Ok(());
    };
    let Some(video_id) = video_id(&canonical) else {
        return Ok(());
    };
    if liked {
        sqlx::query("DELETE FROM ytm_unlikes WHERE user_id = ? AND video_id = ?")
            .bind(user_id)
            .bind(video_id)
            .execute(db)
            .await?;
    } else {
        sqlx::query(
            "INSERT OR IGNORE INTO ytm_unlikes (user_id, video_id, created_at) VALUES (?, ?, ?)",
        )
        .bind(user_id)
        .bind(video_id)
        .bind(chrono::Utc::now().timestamp())
        .execute(db)
        .await?;
    }
    Ok(())
}

pub async fn push_like(
    state: &YtmState,
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
    liked: bool,
) -> Result<()> {
    note_star_change(db, user_id, &format!("{ID_PREFIX}{video_id}"), liked).await?;
    if let Some(cookies) = load_cookies(db, user_id).await? {
        push_like_to_account(state, &cookies, video_id, liked).await?;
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
            track_json(
                &video_id,
                &title,
                &artist,
                &album,
                duration_ms,
                false,
                chrono::Utc::now().timestamp(),
                None,
                None,
                None,
            )
        })
        .collect())
}

/// Subsonic-shaped track for a known YouTube video, shared by search, history
/// and the Live queue so every client sees the same fields. Альбом и артист
/// получают виртуальные id, чтобы мобильные клиенты могли открыть
/// «альбом»/«артиста» через getAlbum/getArtist.
#[allow(clippy::too_many_arguments)]
pub fn track_json(
    video_id: &str,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: i64,
    starred: bool,
    created: i64,
    year: Option<i64>,
    track: Option<i64>,
    genre: Option<&str>,
) -> Value {
    let id = format!("{ID_PREFIX}{video_id}");
    let album_id = album_id_for(artist, album);
    let artist_id = artist_id_for(artist);
    json!({
        "id": id,
        "parent": album_id,
        "isDir": false,
        "title": title,
        "album": album,
        "albumId": album_id,
        "artist": artist,
        "artistId": artist_id,
        "coverArt": id,
        "duration": duration_ms / 1000,
        "year": year,
        "track": track,
        "genre": genre,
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
    hasher.update(artist.trim().to_lowercase());
    hasher.update(b"\n");
    hasher.update(album.trim().to_lowercase());
    format!("{ALBUM_PREFIX}{}", hex::encode(&hasher.finalize()[..5]))
}

/// Стабильный id виртуального артиста: одно и то же имя всегда даёт один id.
pub fn artist_id_for(name: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(name.to_lowercase());
    format!("{ARTIST_PREFIX}{}", hex::encode(&hasher.finalize()[..5]))
}

/// Имя виртуального альбома для треков без альбома в метаданных.
pub const NO_ALBUM: &str = "Синглы и видео";

fn song_json(song: &Song) -> Value {
    track_json(
        &song.video_id,
        &song.title,
        &song.artist,
        &song.album,
        song.duration_secs * 1000,
        false,
        chrono::Utc::now().timestamp(),
        song.year,
        song.track,
        None,
    )
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct TrackMeta {
    pub album_id: String,
    pub artist_id: String,
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub thumbnail: String,
    pub created_at: i64,
    pub year: Option<i64>,
    pub genre: Option<String>,
    pub track: Option<i64>,
}

/// Заглушка метаданных для трека, которого ещё (или уже) нет в теневой БД:
/// избранное должно показывать его хотя бы видео-id, а не терять целиком.
pub fn placeholder_meta(video_id: &str) -> TrackMeta {
    TrackMeta {
        album_id: String::new(),
        artist_id: String::new(),
        video_id: video_id.to_string(),
        title: video_id.to_string(),
        artist: String::new(),
        album: String::new(),
        duration_ms: 0,
        thumbnail: String::new(),
        created_at: 0,
        year: None,
        genre: None,
        track: None,
    }
}

/// Метаданные из теневой БД (общие для всех профилей).
pub async fn track_meta(db: &SqlitePool, video_id: &str) -> Option<TrackMeta> {
    let row: Option<(
        String,
        String,
        String,
        i64,
        String,
        i64,
        Option<i64>,
        Option<String>,
        Option<i64>,String,String,
    )> = sqlx::query_as(
        "SELECT title, artist, album, duration_ms, thumbnail, created_at, year, genre, track,catalog_id,
         coalesce((SELECT artist_id FROM ytm_albums WHERE album_id=catalog_id),'')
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
            duration_ms,
            thumbnail,
            created_at,
            year,
            genre,
            track,
            album_id,
            artist_id,
        )| {
            TrackMeta {
                album_id: if album_id.is_empty() {
                    album_id_for(&artist, &album)
                } else {
                    album_id
                },
                artist_id: if artist_id.is_empty() {
                    artist_id_for(&artist)
                } else {
                    artist_id
                },
                video_id: video_id.to_string(),
                title,
                artist,
                album,
                duration_ms,
                thumbnail,
                created_at,
                year,
                genre,
                track,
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
    // Сначала sidecar: ytmusicapi отдаёт настоящий альбом и всех артистов.
    // Если он не настроен или не ответил — InnerTube, как раньше.
    if let Some(sidecar) = state.sidecar() {
        let track = match tokio::time::timeout(SIDECAR_TIMEOUT, sidecar.song(video_id)).await {
            Ok(Ok(track)) => Some(track),
            Ok(Err(error)) => {
                tracing::debug!("ytmusicapi: нет метаданных для {video_id}: {error}");
                None
            }
            Err(_) => {
                tracing::debug!("ytmusicapi: таймаут метаданных для {video_id}");
                None
            }
        };
        if let Some(track) = track {
            let song = song_from_sidecar(track);
            if !song.video_id.is_empty() && !song.title.is_empty() && !song.artist.is_empty() {
                remember(db, &[song]).await?;
                if let Some(meta) = track_meta(db, video_id).await {
                    return Ok(meta);
                }
            }
        }
    }
    // Cookies не обязательны: публичные треки резолвятся анонимно.
    let cookies = load_cookies(db, user_id).await?.unwrap_or_default();
    let song = innertube::song_meta(&state.client, &cookies, video_id).await?;
    remember(db, &[song]).await?;
    track_meta(db, video_id)
        .await
        .ok_or_else(|| anyhow!("meta vanished"))
}

// ---------------------------------------------------------------------------
// Виртуальная библиотека (каталог Subsonic)
// ---------------------------------------------------------------------------

/// Одна строка виртуального альбома YouTube Music.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct YtmAlbum {
    pub id: String,
    pub browse_id: String,
    pub album: String,
    pub artist: String,
    pub artist_id: String,
    pub year: Option<i64>,
    pub genre: Option<String>,
    pub track_count: i64,
    pub duration_ms: i64,
    pub created_at: i64,
}

/// Альбомы из каталога ytm_albums (с browse_id InnerTube, годом, обложкой).
/// Треки без альбома попадают в общий раздел «Синглы и видео».
pub async fn albums(db: &SqlitePool) -> Result<Vec<YtmAlbum>> {
    let rows: Vec<(
        String,
        String,
        String,
        String,
        String,
        Option<i64>,
        Option<String>,
        i64,
        i64,
        i64,
    )> = sqlx::query_as(
        "SELECT album_id, browse_id, title, artist, artist_id, year, genre, track_count, duration_ms, created_at
         FROM ytm_albums
         WHERE trim(title) != ''
           AND NOT (track_count_confirmed = 1 AND track_count = 0)",
    )
    .fetch_all(db)
    .await?;

    let mut albums: Vec<YtmAlbum> = rows
        .into_iter()
        .map(
            |(
                album_id,
                browse_id,
                title,
                artist,
                artist_id,
                year,
                genre,
                track_count,
                duration_ms,
                created,
            )| YtmAlbum {
                id: album_id,
                browse_id,
                album: title,
                artist,
                artist_id,
                year,
                genre,
                track_count,
                duration_ms,
                created_at: created,
            },
        )
        .collect();

    // Альбомы, известные только по трекам (поиск/радио без browse-id),
    // дополняют каталог: иначе они пропали бы из списка после перехода на
    // таблицу ytm_albums. Счётчики из треков также заполняют пустые
    // track_count/duration_ms у ещё не обогащённых строк каталога.
    // Группировка по lower(trim(…)): регистр и хвостовые пробелы в метаданных
    // YT Music не должны давать два альбома с одним и тем же id.
    let groups: Vec<(String, String, i64, i64, i64, Option<i64>, Option<String>)> = sqlx::query_as(
        "SELECT MIN(trim(artist)) AS artist,
                CASE WHEN trim(album) = '' THEN ?1 ELSE MAX(trim(album)) END AS album_title,
                COUNT(*), SUM(duration_ms), MIN(created_at), MAX(year), MAX(genre)
         FROM ytm_tracks WHERE catalog_id=''
         GROUP BY lower(trim(artist)), lower(trim(album))",
    )
    .bind(NO_ALBUM)
    .fetch_all(db)
    .await?;

    // Индекс вместо линейного поиска: каталог — тысячи альбомов, и
    // `iter().find()` на каждую группу треков давал сотни миллисекунд на
    // каждый вызов albums() (обложка артиста, корень YTM, страница артиста).
    let mut index: HashMap<String, usize> = albums
        .iter()
        .enumerate()
        .map(|(position, album)| (album.id.clone(), position))
        .collect();
    for (artist, album, count, duration_ms, created, year, genre) in groups {
        let id = album_id_for(&artist, &album);
        if let Some(&position) = index.get(&id) {
            let existing = &mut albums[position];
            if existing.track_count == 0 {
                existing.track_count = count;
            }
            if existing.duration_ms == 0 {
                existing.duration_ms = duration_ms;
            }
            if existing.year.is_none() {
                existing.year = year;
            }
            if existing.genre.is_none() {
                existing.genre = genre;
            }
            continue;
        }
        index.insert(id.clone(), albums.len());
        albums.push(YtmAlbum {
            id,
            browse_id: String::new(),
            album,
            artist_id: artist_id_for(&artist),
            artist,
            year,
            genre,
            track_count: count,
            duration_ms,
            created_at: created,
        });
    }

    // Один и тот же альбом из YT Music приходит с разным регистром и лишними
    // пробелами: в каталоге это выглядело как дубли.
    let mut unique: HashMap<(String, String), usize> = HashMap::with_capacity(albums.len());
    let mut deduped: Vec<YtmAlbum> = Vec::with_capacity(albums.len());
    for album in albums {
        let key = if album.browse_id.is_empty() {
            (normalize_key(&album.artist), normalize_key(&album.album))
        } else {
            (String::new(), album.browse_id.clone())
        };
        match unique.get(&key) {
            Some(&position) => {
                let existing = &mut deduped[position];
                if album.track_count > existing.track_count {
                    existing.id = album.id;
                    existing.browse_id = album.browse_id;
                    existing.track_count = album.track_count;
                    existing.duration_ms = album.duration_ms;
                }
                if existing.year.is_none() {
                    existing.year = album.year;
                }
                if existing.genre.is_none() {
                    existing.genre = album.genre;
                }
                existing.created_at = existing.created_at.min(album.created_at);
            }
            None => {
                unique.insert(key, deduped.len());
                deduped.push(album);
            }
        }
    }
    // Второй проход — по id: даже если сравнение ключей что-то пропустило,
    // два альбома с одним id в одном списке недопустимы. Заодно убираем
    // пустые и ещё не обогащённые строки (songCount = 0).
    let mut by_id: HashMap<String, usize> = HashMap::with_capacity(deduped.len());
    let mut unique_by_id: Vec<YtmAlbum> = Vec::with_capacity(deduped.len());
    for album in deduped {
        if album.album.trim().is_empty() || album.track_count <= 0 {
            continue;
        }
        match by_id.get(&album.id) {
            Some(&position) => {
                let existing = &mut unique_by_id[position];
                if album.track_count > existing.track_count {
                    *existing = album;
                }
            }
            None => {
                by_id.insert(album.id.clone(), unique_by_id.len());
                unique_by_id.push(album);
            }
        }
    }
    let mut albums = unique_by_id;

    albums.sort_by(|a, b| {
        a.album
            .to_lowercase()
            .cmp(&b.album.to_lowercase())
            .then_with(|| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()))
    });
    Ok(albums)
}

/// Ключ сравнения альбомов: без регистра и повторных пробелов.
pub(crate) fn normalize_key(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Артисты каталога YouTube Music.
#[allow(dead_code)]
pub async fn artists(db: &SqlitePool) -> Result<Vec<YtmArtist>> {
    let rows: Vec<(String, String, String, String, String, i64)> = sqlx::query_as(
        "SELECT ar.artist_id, ar.browse_id, ar.name, ar.thumbnail, ar.description,
                ar.created_at
         FROM ytm_artists ar
         ORDER BY ar.name COLLATE NOCASE",
    )
    .fetch_all(db)
    .await?;

    let ids: Vec<String> = rows.iter().map(|row| row.0.clone()).collect();
    let counts = artist_album_counts(db, &ids).await?;
    let artists: Vec<YtmArtist> = rows
        .into_iter()
        .map(
            |(artist_id, browse_id, name, thumbnail, description, created)| {
                let album_count = counts.get(&artist_id).copied().unwrap_or(0);
                YtmArtist {
                    artist_id,
                    browse_id,
                    name,
                    thumbnail,
                    description,
                    created_at: created,
                    album_count,
                }
            },
        )
        .collect();

    Ok(artists)
}

/// Виртуальный артист YouTube Music.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct YtmArtist {
    pub artist_id: String,
    pub browse_id: String,
    pub name: String,
    pub thumbnail: String,
    pub description: String,
    pub created_at: i64,
    /// Число альбомов артиста в каталоге: подзапрос по `ytm_albums`.
    pub album_count: i64,
}

/// Обложка виртуального альбома — обложка любого его трека.
async fn album_cover(db: &SqlitePool, id: &str, artist: &str, album: &str) -> Option<String> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT video_id FROM ytm_tracks
         WHERE catalog_id=? OR (catalog_id='' AND artist = ? AND (album = ? OR (album = '' AND ? = ?)))
         ORDER BY coalesce(track,999999),video_id LIMIT 1",
    )
    .bind(id).bind(artist)
    .bind(album)
    .bind(album)
    .bind(NO_ALBUM)
    .fetch_optional(db)
    .await
    .ok()?;
    row.map(|(id,)| id)
}

/// Треки виртуального альбома (артист + название альбома) для конкретного
/// профиля — звёзды личные, метаданные общие.
pub async fn album_tracks(db: &SqlitePool, user_id: &str, album: &YtmAlbum) -> Result<Vec<Value>> {
    let star_ids: HashSet<String> =
        sqlx::query_scalar("SELECT item_id FROM stars WHERE user_id = ? AND item_type = 'track'")
            .bind(user_id)
            .fetch_all(db)
            .await
            .unwrap_or_default()
            .into_iter()
            .collect();

    let tracks = album_tracks_struct(db, &album.id, &album.artist, &album.album).await?;
    Ok(tracks
        .into_iter()
        .map(|t| {
            let starred = star_ids.contains(&format!("{ID_PREFIX}{}", t.video_id));
            let mut row = track_json(
                &t.video_id,
                &t.title,
                &t.artist,
                &album.album,
                t.duration_secs * 1000,
                starred,
                t.created_at,
                t.year,
                t.track,
                t.genre.as_deref(),
            );
            row["parent"] = json!(album.id);
            row["albumId"] = json!(album.id);
            row["artistId"] = json!(album.artist_id);
            row
        })
        .collect())
}

/// Returns album tracks as proper structs for internal use (providers, etc.).
pub async fn album_tracks_struct(
    db: &SqlitePool,
    catalog_id: &str,
    artist: &str,
    album: &str,
) -> Result<Vec<Song>> {
    let rows: Vec<(
        String,
        String,
        String,
        String,
        i64,
        Option<i64>,
        Option<i64>,
        i64,
        Option<String>,
    )> = sqlx::query_as(
        "SELECT video_id, title, artist,
                CASE WHEN album = '' THEN ? ELSE album END AS album_title,
                duration_ms, year, track, created_at, genre
         FROM ytm_tracks
         WHERE catalog_id=? OR (catalog_id='' AND artist = ? AND (album = ? OR (album = '' AND ? = ?)))
         ORDER BY COALESCE(track, 999999), title COLLATE NOCASE",
    )
    .bind(NO_ALBUM).bind(catalog_id)
    .bind(artist)
    .bind(album)
    .bind(album)
    .bind(NO_ALBUM)
    .fetch_all(db)
    .await?;

    // Поиск и радио приносят альтернативные загрузки — на странице альбома
    // оставляем каноническую запись. Нумерованные треки треклиста важнее
    // ненумерованных находок и не схлопываются между собой.
    let mut seen_titles: HashSet<String> = HashSet::new();
    Ok(rows
        .into_iter()
        .filter(|row| {
            let key = canonical_title(&row.1);
            if row.6.is_some() {
                seen_titles.insert(key);
                true
            } else {
                seen_titles.insert(key)
            }
        })
        .map(|row| Song {
            credits: vec![],
            video_id: row.0,
            title: row.1,
            artist: row.2,
            album: row.3,
            duration_secs: row.4 / 1000,
            thumbnail: String::new(),
            artist_id: String::new(),
            album_id: String::new(),
            year: row.5,
            track: row.6,
            genre: row.8,
            created_at: row.7,
        })
        .collect())
}

/// Найти виртуальный альбом по id из таблицы ytm_albums.
pub async fn album_by_id(db: &SqlitePool, album_id: &str) -> Option<YtmAlbum> {
    let row = sqlx::query_as::<_, (String, String, String, String, String, Option<i64>, Option<String>, i64, i64, i64)>(
        "SELECT album_id, browse_id, title, artist, artist_id, year, genre, track_count, duration_ms, created_at
         FROM ytm_albums WHERE album_id = coalesce((SELECT album_id FROM ytm_album_aliases WHERE old_id=?1),?1)",
    )
    .bind(album_id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();

    if let Some(row) = row {
        let mut album = YtmAlbum {
            id: row.0,
            browse_id: row.1,
            album: row.2,
            artist: row.3,
            artist_id: row.4,
            year: row.5,
            genre: row.6,
            track_count: row.7,
            duration_ms: row.8,
            created_at: row.9,
        };
        // Строка каталога могла остаться без счётчиков и года: добираем их из
        // треков, иначе клиент видит `songCount: 0` и `year: null`.
        if album.track_count == 0 || album.duration_ms == 0 || album.year.is_none() {
            if let Some((count, duration_ms, year, genre)) =
                track_stats(db, &album.artist, &album.album).await
            {
                if album.track_count == 0 {
                    album.track_count = count;
                }
                if album.duration_ms == 0 {
                    album.duration_ms = duration_ms;
                }
                if album.year.is_none() {
                    album.year = year;
                }
                if album.genre.is_none() {
                    album.genre = genre;
                }
            }
        }
        return Some(album);
    }
    // Альбом мог быть собран только из треков (без строки каталога).
    albums(db)
        .await
        .ok()?
        .into_iter()
        .find(|album| album.id == album_id)
}

/// Счётчики и год альбома по его трекам в теневой БД.
async fn track_stats(
    db: &SqlitePool,
    artist: &str,
    album: &str,
) -> Option<(i64, i64, Option<i64>, Option<String>)> {
    type Stats = (i64, i64, Option<i64>, Option<String>);
    sqlx::query_as::<_, Stats>(
        "SELECT COUNT(*), COALESCE(SUM(duration_ms), 0), MAX(year), MAX(genre)
         FROM ytm_tracks
         WHERE artist = ? AND (album = ? OR (album = '' AND ? = ?))",
    )
    .bind(artist)
    .bind(album)
    .bind(album)
    .bind(NO_ALBUM)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .filter(|(count, ..)| *count > 0)
}

/// Условие видимости альбома в каталоге: скрыт только подтверждённо пустой
/// альбом (`track_count_confirmed`) и альбом с пустым названием.
/// Неподтверждённый `track_count = 0` — «ещё не открывали», такой альбом
/// виден и в списке, и в счётчике.
pub const VISIBLE_ALBUM: &str =
    "trim(a.title) != '' AND NOT (a.track_count_confirmed = 1 AND a.track_count = 0)";

/// Число альбомов артиста — ровно столько, сколько отдаёт `albums_by_artist`
/// (страница артиста). Единственное место, где считается `album_count`:
/// поиск, списки и страница артиста зовут его, поэтому число не расходится
/// между теневой БД, живым поиском и страницей.
pub async fn artist_album_count(db: &SqlitePool, artist_id: &str) -> Result<i64> {
    Ok(albums_by_artist(db, artist_id).await?.len() as i64)
}

/// Виден ли артист в выдаче поиска: есть альбомы, треки или взаимодействия,
/// либо имя точно совпало с запросом. Иначе это шум — имя из подсказок
/// InnerTube, за которым в каталоге ничего нет.
pub async fn artist_is_visible(
    db: &SqlitePool,
    artist_id: &str,
    name: &str,
    query: &str,
) -> Result<bool> {
    if name.trim().to_lowercase() == query.trim().to_lowercase() {
        return Ok(true);
    }
    if artist_album_count(db, artist_id).await? > 0 {
        return Ok(true);
    }
    let tracks: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ytm_tracks WHERE artist = ?1")
        .bind(name)
        .fetch_one(db)
        .await?;
    Ok(tracks > 0)
}

/// Пакетный `artist_album_count` для списков артистов: тот же набор альбомов
/// (свои, старые без владельца и известные только по трекам), но одним
/// проходом по БД — списку из тысяч артистов не нужен запрос на каждого.
pub async fn artist_album_counts(
    db: &SqlitePool,
    artist_ids: &[String],
) -> Result<HashMap<String, i64>> {
    let mut counts: HashMap<String, i64> = artist_ids.iter().map(|id| (id.clone(), 0)).collect();
    if counts.is_empty() {
        return Ok(counts);
    }
    let ids: Vec<String> = counts.keys().cloned().collect();

    let mut query =
        QueryBuilder::new("SELECT artist_id, name FROM ytm_artists WHERE artist_id IN (");
    let mut separated = query.separated(", ");
    for id in &ids {
        separated.push_bind(id);
    }
    separated.push_unseparated(")");
    let names: Vec<(String, String)> = query.build_query_as().fetch_all(db).await?;

    let mut by_name: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (id, name) in &names {
        by_name
            .entry(name.to_ascii_lowercase())
            .or_default()
            .push((id.clone(), name.clone()));
    }

    // Видимые альбомы каталога этого артиста и старые без владельца.
    let mut query = QueryBuilder::new(
        "SELECT a.album_id, a.artist_id, a.artist FROM ytm_albums a
         WHERE (a.artist_id IN (",
    );
    let mut separated = query.separated(", ");
    for id in &ids {
        separated.push_bind(id);
    }
    separated.push_unseparated(") OR (a.artist != '' AND a.artist COLLATE NOCASE IN (");
    let mut separated = query.separated(", ");
    for (_, name) in &names {
        separated.push_bind(name);
    }
    separated.push_unseparated("))) AND ");
    query.push(VISIBLE_ALBUM);
    let rows: Vec<(String, String, String)> = query.build_query_as().fetch_all(db).await?;

    let mut visible: HashMap<String, HashSet<String>> =
        ids.iter().map(|id| (id.clone(), HashSet::new())).collect();
    for (album_id, owner, artist) in rows {
        if let Some(set) = visible.get_mut(&owner) {
            set.insert(album_id.clone());
        }
        if !artist.is_empty() {
            if let Some(artists) = by_name.get(&artist.to_ascii_lowercase()) {
                for (id, _) in artists {
                    if let Some(set) = visible.get_mut(id) {
                        set.insert(album_id.clone());
                    }
                }
            }
        }
    }

    // Альбомы, известные только по трекам: `albums_by_artist` группирует их
    // по названию для каждого артиста, здесь — так же, по названию.
    if !names.is_empty() {
        let mut query = QueryBuilder::new("SELECT artist, CASE WHEN album = '' THEN ");
        query.push_bind(NO_ALBUM);
        query.push(
            " ELSE album END
             FROM ytm_tracks
             WHERE catalog_id = '' AND artist COLLATE NOCASE IN (",
        );
        let mut separated = query.separated(", ");
        for (_, name) in &names {
            separated.push_bind(name);
        }
        separated.push_unseparated(") GROUP BY artist, album");
        let groups: Vec<(String, String)> = query.build_query_as().fetch_all(db).await?;

        let mut track_albums: HashMap<String, HashSet<String>> = HashMap::new();
        for (artist, album) in groups {
            track_albums
                .entry(artist.to_ascii_lowercase())
                .or_default()
                .insert(album);
        }
        for (id, name) in &names {
            let Some(titles) = track_albums.get(&name.to_ascii_lowercase()) else {
                continue;
            };
            let known = &visible[id];
            let extra = titles
                .iter()
                .filter(|title| !known.contains(&album_id_for(name, title)))
                .count() as i64;
            *counts.get_mut(id).unwrap() += extra;
        }
    }

    for (id, set) in visible {
        *counts.get_mut(&id).unwrap() += set.len() as i64;
    }
    Ok(counts)
}

/// Альбомы одного артиста каталога (для страницы артиста).
pub async fn albums_by_artist(db: &SqlitePool, artist_id: &str) -> Result<Vec<YtmAlbum>> {
    // Старые альбомы могли попасть в каталог до появления artist_id и лежат
    // с пустым/корневым владельцем — их догоняем по имени артиста.
    let name: String = sqlx::query_scalar("SELECT name FROM ytm_artists WHERE artist_id = ?")
        .bind(artist_id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();

    type Row = (
        String,
        String,
        String,
        String,
        String,
        Option<i64>,
        Option<String>,
        i64,
        i64,
        i64,
    );
    // Только альбомы этого артиста: страница артиста и его обложка не должны
    // перечитывать весь каталог на каждый запрос.
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT a.album_id, a.browse_id, a.title, a.artist, a.artist_id, a.year, a.genre,
                a.track_count, a.duration_ms, a.created_at
         FROM ytm_albums a
         WHERE (a.artist_id = ? OR (a.artist != '' AND a.artist COLLATE NOCASE = ?)) AND {VISIBLE_ALBUM}",
    ))
    .bind(artist_id)
    .bind(&name)
    .fetch_all(db)
    .await?;

    let mut albums: Vec<YtmAlbum> = rows
        .into_iter()
        .map(
            |(album_id, browse_id, title, artist, owner, year, genre, count, duration, created)| {
                YtmAlbum {
                    id: album_id,
                    browse_id,
                    album: title,
                    artist,
                    artist_id: owner,
                    year,
                    genre,
                    track_count: count,
                    duration_ms: duration,
                    created_at: created,
                }
            },
        )
        .collect();

    if !name.is_empty() {
        // Альбомы, известные только по трекам (поиск/радио без browse-id).
        let groups: Vec<(String, i64, i64, i64, Option<i64>, Option<String>)> = sqlx::query_as(
            "SELECT CASE WHEN album = '' THEN ? ELSE album END AS album_title,
                    COUNT(*), SUM(duration_ms), MIN(created_at), MAX(year), MAX(genre)
             FROM ytm_tracks
             WHERE catalog_id='' AND artist COLLATE NOCASE = ?
             GROUP BY album_title",
        )
        .bind(NO_ALBUM)
        .bind(&name)
        .fetch_all(db)
        .await?;

        let mut index: HashMap<String, usize> = albums
            .iter()
            .enumerate()
            .map(|(position, album)| (album.id.clone(), position))
            .collect();
        for (album, count, duration_ms, created, year, genre) in groups {
            let id = album_id_for(&name, &album);
            if let Some(&position) = index.get(&id) {
                let existing = &mut albums[position];
                if existing.track_count == 0 {
                    existing.track_count = count;
                }
                if existing.duration_ms == 0 {
                    existing.duration_ms = duration_ms;
                }
                if existing.year.is_none() {
                    existing.year = year;
                }
                if existing.genre.is_none() {
                    existing.genre = genre;
                }
                continue;
            }
            index.insert(id.clone(), albums.len());
            albums.push(YtmAlbum {
                id,
                browse_id: String::new(),
                album,
                artist_id: artist_id.to_string(),
                artist: name.clone(),
                year,
                genre,
                track_count: count,
                duration_ms,
                created_at: created,
            });
        }
    }

    albums.sort_by(|a, b| {
        b.year
            .unwrap_or(0)
            .cmp(&a.year.unwrap_or(0))
            .then_with(|| a.album.to_lowercase().cmp(&b.album.to_lowercase()))
    });
    Ok(albums)
}

/// Сколько живёт обогащение из sidecar, прежде чем страницу запросят снова.
const ENRICH_TTL: i64 = 7 * 24 * 3600;

/// Bump whenever album/artist parsing or metadata fields change in a way that
/// old rows cannot be fixed lazily. The background reindexer refreshes every
/// row whose `meta_version` is lower than this constant once; `sync_album` and
/// `sync_artist` also bypass their TTL for those rows.
pub const META_VERSION: i64 = 2;

/// How many albums the one-shot metadata backfill may handle per batch.
/// Kept small to avoid rate limits; lazy sync on access handles the rest.
const REINDEX_BATCH: i64 = 4;
/// Pause between sidecar calls to respect YouTube Music rate limits.
const REINDEX_PAUSE: Duration = Duration::from_millis(800);
/// Failed albums are retried after this delay instead of spinning on them.
const REINDEX_RETRY_AFTER: i64 = 6 * 3600;
/// Let the server start and answer requests before the backfill begins.
const REINDEX_START_DELAY: Duration = Duration::from_secs(45);

fn normalize_name(text: &str) -> String {
    text.trim().to_lowercase()
}

/// Заголовок без уточнений в скобках: «Till I Collapse» и «Till I Collapse
/// (feat. Nate Dogg)» — один и тот же трек альбома, просто найденный дважды.
fn canonical_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut depth = 0usize;
    for ch in title.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Найти browseId альбома через поиск sidecar. Нужен старым записям теневой
/// БД: они появились из истории прослушиваний, когда каталог ещё не хранил
/// настоящие id, и без этого шага их страницы навсегда остались бы пустыми.
async fn find_album_browse_id(
    sidecar: &sidecar::Sidecar,
    artist: &str,
    album: &str,
) -> Option<String> {
    let hits = sidecar
        .search_albums(&format!("{artist} {album}"), 10)
        .await
        .ok()?;
    let album_key = normalize_name(album);
    let artist_key = normalize_name(artist.split(',').next().unwrap_or(artist));
    hits.into_iter()
        .find(|hit| {
            !hit.browse_id.is_empty()
                && normalize_name(&hit.title) == album_key
                // ytmusicapi иногда отдаёт альбом без поля artist (например,
                // для малоизвестных релизов) — тогда достаточно точного
                // названия, запрос уже содержал имя исполнителя.
                && (artist_key.is_empty()
                    || hit.artist.trim().is_empty()
                    || normalize_name(&hit.artist).contains(&artist_key))
        })
        .map(|hit| hit.browse_id)
}

/// То же для исполнителя: поиск по имени, точное совпадение.
async fn find_artist_browse_id(sidecar: &sidecar::Sidecar, name: &str) -> Option<String> {
    let hits = sidecar.search_artists(name, 5).await.ok()?;
    let key = normalize_name(name);
    hits.into_iter()
        .find(|hit| {
            !hit.browse_id.is_empty()
                && (normalize_name(&hit.name) == key || normalize_name(&hit.title) == key)
        })
        .map(|hit| hit.browse_id)
}

/// Обновить альбом из sidecar: год, жанр, номера треков и полный треклист.
/// Строки `artist`/`album` у существующих треков не меняются — от них
/// зависят стабильные Subsonic-id виртуальных альбомов и артистов.
pub async fn sync_album(state: &YtmState, db: &SqlitePool, album_id: &str) -> Option<YtmAlbum> {
    let mut album = album_by_id(db, album_id).await?;
    let album_id = album.id.as_str();
    let Some(sidecar) = state.sidecar() else {
        return Some(album);
    };
    let (enriched_at, meta_version): (i64, i64) =
        sqlx::query_as("SELECT enriched_at, meta_version FROM ytm_albums WHERE album_id = ?")
            .bind(album_id)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
            .unwrap_or((0, 0));
    // A row written before the current parser version is always refreshed:
    // the 7-day TTL only guards rows that were already parsed by this code.
    if meta_version >= META_VERSION && chrono::Utc::now().timestamp() - enriched_at < ENRICH_TTL {
        return Some(album);
    }
    if album.browse_id.is_empty() {
        album.browse_id = match tokio::time::timeout(
            SIDECAR_TIMEOUT,
            find_album_browse_id(sidecar, &album.artist, &album.album),
        )
        .await
        {
            Ok(Some(browse_id)) => browse_id,
            _ => return Some(album),
        };
    }
    let remote = match tokio::time::timeout(SIDECAR_TIMEOUT, sidecar.album(&album.browse_id)).await
    {
        Ok(Ok(remote)) => remote,
        Ok(Err(error)) => {
            tracing::debug!("ytmusicapi: не удалось обновить альбом {album_id}: {error}");
            return Some(album);
        }
        Err(_) => {
            tracing::debug!("ytmusicapi: таймаут обновления альбома {album_id}");
            return Some(album);
        }
    };
    if let Err(error) = store_album(db, &album, &remote).await {
        tracing::warn!("Не удалось сохранить альбом YouTube Music {album_id}: {error}");
    }
    album_by_id(db, album_id).await
}

async fn store_album(db: &SqlitePool, album: &YtmAlbum, remote: &sidecar::Album) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    let genre = remote
        .genre
        .as_deref()
        .map(str::trim)
        .filter(|genre| !genre.is_empty());
    // Заголовок альбома у YouTube Music считает и недоступные треки, а в
    // `tracks` их нет. Клиенту нужен счётчик того, что реально откроется,
    // поэтому треклист важнее поля trackCount.
    let track_count = if remote.tracks.is_empty() {
        remote.track_count
    } else {
        remote.tracks.len() as i64
    };
    // MusicBrainz is flaky: an empty genre caused by a 503 must not pin the
    // album for the whole TTL. Retry on the next visit, but keep the TTL when
    // a genre is already stored.
    let enrich_now = if remote.genre_unavailable { 0 } else { now };
    let mut tx = db.begin().await?;
    let (name, uc) = remote
        .artists
        .first()
        .map(|a| (a.name.as_str(), a.id.as_str()))
        .unwrap_or((&album.artist, ""));
    let artist_id = catalog::artist(&mut tx, name, uc, now).await?;
    let id = catalog::identity(&mut tx, name, &album.album, &album.browse_id, &album.id).await?;
    sqlx::query(
        "INSERT INTO ytm_albums
             (album_id, browse_id, title, artist, artist_id, year, genre, track_count,
              track_count_confirmed, duration_ms, thumbnail, created_at, synced_at,
              enriched_at, meta_version)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (album_id) DO UPDATE SET
             browse_id = CASE WHEN excluded.browse_id != '' THEN excluded.browse_id ELSE ytm_albums.browse_id END,
             year = COALESCE(excluded.year, ytm_albums.year),
             genre = COALESCE(excluded.genre, ytm_albums.genre),
             track_count = CASE WHEN excluded.track_count > 0 THEN excluded.track_count ELSE ytm_albums.track_count END,
             track_count_confirmed = 1,
             duration_ms = CASE WHEN excluded.duration_ms > 0 THEN excluded.duration_ms ELSE ytm_albums.duration_ms END,
             thumbnail = CASE WHEN excluded.thumbnail != '' THEN excluded.thumbnail ELSE ytm_albums.thumbnail END,
             enriched_at = CASE
                 WHEN excluded.enriched_at > 0 THEN excluded.enriched_at
                 WHEN ytm_albums.genre IS NOT NULL AND ytm_albums.genre != '' THEN ytm_albums.enriched_at
                 ELSE 0 END,
             meta_version = excluded.meta_version",
    )
    .bind(&id)
    .bind(&album.browse_id)
    .bind(&album.album)
    .bind(name)
    .bind(&artist_id)
    .bind(remote.year)
    .bind(genre)
    .bind(track_count)
    .bind(remote.duration_seconds * 1000)
    .bind(&remote.thumbnail)
    .bind(album.created_at)
    .bind(now)
    .bind(enrich_now)
    .bind(META_VERSION)
    .execute(&mut *tx)
    .await?;

    sqlx::query("UPDATE ytm_albums SET artist=?,artist_id=?,identity_key=?,release_type=coalesce(nullif(?,''),release_type) WHERE album_id=?")
    .bind(name).bind(&artist_id).bind(album_id_for(&normalize_key(name),&normalize_key(&album.album))).bind(&remote.album_type).bind(&id).execute(&mut *tx).await?;
    for track in &remote.tracks {
        let title = track.title.trim();
        if track.video_id.is_empty() || title.is_empty() {
            continue;
        }
        sqlx::query(
            "INSERT INTO ytm_tracks
                 (video_id, title, artist, album, duration_ms, thumbnail, created_at,
                  last_used_at, year, track, genre)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (video_id) DO UPDATE SET
                 title = CASE WHEN excluded.title != '' THEN excluded.title ELSE ytm_tracks.title END,
                 duration_ms = CASE WHEN excluded.duration_ms > 0 THEN excluded.duration_ms ELSE ytm_tracks.duration_ms END,
                 thumbnail = CASE WHEN excluded.thumbnail != '' THEN excluded.thumbnail ELSE ytm_tracks.thumbnail END,
                 year = COALESCE(excluded.year, ytm_tracks.year),
                 track = COALESCE(excluded.track, ytm_tracks.track),
                 genre = COALESCE(excluded.genre, ytm_tracks.genre)",
        )
        .bind(&track.video_id)
        .bind(title)
        .bind(if track.artists.is_empty(){name.to_owned()}else{sidecar::join_artists(&track.artists)})
        .bind(&album.album)
        .bind(track.duration_seconds * 1000)
        .bind(&track.thumbnail)
        .bind(now)
        .bind(now)
        .bind(track.year.or(remote.year))
        .bind(track.track_number)
        .bind(genre)
        .execute(&mut *tx)
        .await?;
        for a in &track.artists {
            if !a.name.is_empty() {
                catalog::artist(&mut tx, &a.name, &a.id, now).await?;
            }
        }
        sqlx::query("UPDATE ytm_tracks SET catalog_id=? WHERE video_id=?")
            .bind(&id)
            .bind(&track.video_id)
            .execute(&mut *tx)
            .await?;
    }

    // Год и жанр — на все уже известные треки этого альбома. Новые значения
    // перекрывают старые: при повторной индексации это чинит метаданные,
    // записанные прежним парсером.
    sqlx::query(
        "UPDATE ytm_tracks SET year = COALESCE(?, year), genre = COALESCE(NULLIF(?, ''), genre)
         WHERE catalog_id=?",
    )
    .bind(remote.year)
    .bind(genre)
    .bind(&id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Albums that still carry metadata from an older parser.
async fn pending_reindex(db: &SqlitePool, limit: i64) -> Result<Vec<String>> {
    let now = chrono::Utc::now().timestamp();
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT a.album_id
         FROM ytm_albums a
         LEFT JOIN (
             SELECT artist, album, MAX(last_used_at) AS used
             FROM ytm_tracks GROUP BY artist, album
         ) t ON t.artist = a.artist AND t.album = a.title
         WHERE a.meta_version < ? AND a.enrich_retry_at <= ? AND a.title != ?
         ORDER BY COALESCE(t.used, a.synced_at) DESC
         LIMIT ?",
    )
    .bind(META_VERSION)
    .bind(now)
    .bind(NO_ALBUM)
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|row| row.0).collect())
}

/// One-shot backfill: after `META_VERSION` changes, refresh the rows parsed by
/// the old code once, then stop. Everything else is enriched lazily when a
/// client opens the album/artist page (`sync_album`/`sync_artist`), so there is
/// no permanent background reindexer burning YouTube Music quota.
pub async fn run_meta_reindex(db: SqlitePool, state: Arc<YtmState>) {
    tokio::time::sleep(REINDEX_START_DELAY).await;
    if state.sidecar().is_none() {
        return;
    }
    let mut refreshed_total: u64 = 0;
    let mut logged_at: u64 = 0;
    loop {
        let pending = match pending_reindex(&db, REINDEX_BATCH).await {
            Ok(pending) => pending,
            Err(error) => {
                tracing::warn!("YouTube Music: очередь переиндексации недоступна: {error}");
                return;
            }
        };
        if pending.is_empty() {
            if refreshed_total > 0 {
                tracing::info!(
                    "YouTube Music: бэкфилл метаданных завершён, обновлено {refreshed_total} альбомов"
                );
            }
            return;
        }

        for album_id in &pending {
            let before: i64 =
                sqlx::query_scalar("SELECT meta_version FROM ytm_albums WHERE album_id = ?")
                    .bind(album_id)
                    .fetch_optional(&db)
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or(0);
            sync_album(&state, &db, album_id).await;
            let after: i64 =
                sqlx::query_scalar("SELECT meta_version FROM ytm_albums WHERE album_id = ?")
                    .bind(album_id)
                    .fetch_optional(&db)
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or(before);
            if after >= META_VERSION {
                refreshed_total += 1;
            } else {
                // No browse id / sidecar error: park the row for a while so a
                // single broken album cannot block the queue.
                let retry_at = chrono::Utc::now().timestamp() + REINDEX_RETRY_AFTER;
                if let Err(error) =
                    sqlx::query("UPDATE ytm_albums SET enrich_retry_at = ? WHERE album_id = ?")
                        .bind(retry_at)
                        .bind(album_id)
                        .execute(&db)
                        .await
                {
                    tracing::debug!("YouTube Music: не удалось отложить {album_id}: {error}");
                }
            }
            tokio::time::sleep(REINDEX_PAUSE).await;
        }

        if refreshed_total >= logged_at + 100 {
            logged_at = refreshed_total;
            let remaining: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM ytm_albums WHERE meta_version < ? AND title != ?",
            )
            .bind(META_VERSION)
            .bind(NO_ALBUM)
            .fetch_one(&db)
            .await
            .unwrap_or(0);
            tracing::info!(
                "YouTube Music: переиндексировано {refreshed_total} альбомов, осталось {remaining}"
            );
        }
    }
}

/// Артист каталога по Subsonic-id (`ytm-artist-…`).
pub async fn artist_by_id(db: &SqlitePool, artist_id: &str) -> Option<YtmArtist> {
    let row = sqlx::query_as::<_, (String, String, String, String, String, i64)>(
        "SELECT ar.artist_id, ar.browse_id, ar.name, ar.thumbnail, ar.description,
                ar.created_at
         FROM ytm_artists ar WHERE ar.artist_id = ?",
    )
    .bind(artist_id)
    .fetch_optional(db)
    .await
    .ok()??;
    Some(YtmArtist {
        artist_id: row.0,
        browse_id: row.1,
        name: row.2,
        thumbnail: row.3,
        description: row.4,
        created_at: row.5,
        album_count: artist_album_count(db, artist_id).await.ok()?,
    })
}

/// Обновить артиста из sidecar: описание, аватар и список альбомов.
pub async fn sync_artist(state: &YtmState, db: &SqlitePool, artist_id: &str) -> Option<YtmArtist> {
    let mut artist = artist_by_id(db, artist_id).await?;
    let Some(sidecar) = state.sidecar() else {
        return Some(artist);
    };
    let (enriched_at, meta_version): (i64, i64) =
        sqlx::query_as("SELECT enriched_at, meta_version FROM ytm_artists WHERE artist_id = ?")
            .bind(artist_id)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
            .unwrap_or((0, 0));
    if meta_version >= META_VERSION && chrono::Utc::now().timestamp() - enriched_at < ENRICH_TTL {
        return Some(artist);
    }
    if artist.browse_id.is_empty() {
        artist.browse_id = match tokio::time::timeout(
            SIDECAR_TIMEOUT,
            find_artist_browse_id(sidecar, &artist.name),
        )
        .await
        {
            Ok(Some(browse_id)) => browse_id,
            _ => return Some(artist),
        };
    }
    let remote =
        match tokio::time::timeout(SIDECAR_TIMEOUT, sidecar.artist(&artist.browse_id)).await {
            Ok(Ok(remote)) => remote,
            Ok(Err(error)) => {
                tracing::debug!("ytmusicapi: не удалось обновить артиста {artist_id}: {error}");
                return Some(artist);
            }
            Err(_) => {
                tracing::debug!("ytmusicapi: таймаут обновления артиста {artist_id}");
                return Some(artist);
            }
        };
    if let Err(error) = store_artist(db, &artist, &remote).await {
        tracing::warn!("Не удалось сохранить артиста YouTube Music {artist_id}: {error}");
    }
    artist_by_id(db, artist_id).await
}

async fn store_artist(db: &SqlitePool, artist: &YtmArtist, remote: &sidecar::Artist) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    let name = if remote.name.trim().is_empty() {
        artist.name.clone()
    } else {
        remote.name.trim().to_string()
    };
    let mut tx = db.begin().await?;
    sqlx::query(
        "UPDATE ytm_artists SET
             name = ?, name_key=?,
             browse_id = CASE WHEN ? != '' THEN ? ELSE browse_id END,
             description = CASE WHEN ? != '' THEN ? ELSE description END,
             thumbnail = CASE WHEN ? != '' THEN ? ELSE thumbnail END,
             enriched_at = ?,
             meta_version = ?
         WHERE artist_id = ?",
    )
    .bind(&name)
    .bind(normalize_key(&name))
    .bind(&artist.browse_id)
    .bind(&artist.browse_id)
    .bind(&remote.description)
    .bind(&remote.description)
    .bind(&remote.thumbnail)
    .bind(&remote.thumbnail)
    .bind(now)
    .bind(META_VERSION)
    .bind(&artist.artist_id)
    .execute(&mut *tx)
    .await?;

    for album in remote.albums.iter().chain(remote.singles.iter()) {
        let title = album.title.trim();
        if album.browse_id.is_empty() || title.is_empty() {
            continue;
        }
        let kind = if album.album_type.is_empty()
            && remote
                .singles
                .iter()
                .any(|a| a.browse_id == album.browse_id)
        {
            "single"
        } else {
            &album.album_type
        };
        sqlx::query("UPDATE ytm_albums SET release_type=coalesce(nullif(?,''),release_type),year=coalesce(year,?) WHERE browse_id=?").bind(kind).bind(album.year).bind(&album.browse_id).execute(&mut *tx).await?;
    }

    tx.commit().await?;
    Ok(())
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
    remember(db, &songs).await?;
    Ok(songs.iter().map(song_json).collect())
}

// ---------------------------------------------------------------------------
// Covers
// ---------------------------------------------------------------------------

pub async fn serve_cover(
    state: &YtmState,
    config: &Config,
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
    size: u32,
) -> Response {
    // Live-fallback: трека нет в теневой БД — достаём метаданные вживую.
    let Some(meta) = ensure_meta(state, db, user_id, video_id).await.ok() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    serve_cover_url(state, config, &meta.thumbnail, size).await
}

/// Обложки YouTube лежат на googleusercontent/ytimg. Каждый запрос туда —
/// лишние сотни миллисекунд на каждую картинку в списке, поэтому готовый
/// (и уже уменьшенный) файл кладётся в `ytm_cache_dir/covers`.
fn cover_cache_path(config: &Config, url: &str, size: u32) -> PathBuf {
    let mut hasher = Sha1::new();
    hasher.update(url.as_bytes());
    Path::new(&config.ytm_cache_dir)
        .join("covers")
        .join(format!(
            "{}-{size}.img",
            hex::encode(&hasher.finalize()[..10])
        ))
}

fn image_mime(data: &[u8]) -> &'static str {
    match image::guess_format(data) {
        Ok(image::ImageFormat::Png) => "image/png",
        Ok(image::ImageFormat::WebP) => "image/webp",
        Ok(image::ImageFormat::Gif) => "image/gif",
        _ => "image/jpeg",
    }
}

fn cover_response(data: Vec<u8>, mime: &str) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "public, max-age=604800")
        .body(Body::from(data))
        .unwrap()
}

pub(crate) async fn serve_cover_url(
    state: &YtmState,
    config: &Config,
    thumbnail: &str,
    size: u32,
) -> Response {
    let Ok(url) = reqwest::Url::parse(thumbnail) else {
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

    let cache_path = cover_cache_path(config, thumbnail, size);
    if let Ok(data) = tokio::fs::read(&cache_path).await {
        let mime = image_mime(&data);
        return cover_response(data, mime);
    }

    match state.client.get(url).send().await {
        Ok(response) if response.status().is_success() => {
            let content_type = response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or("image/jpeg")
                .to_string();
            let bytes = match response.bytes().await {
                Ok(bytes) => bytes,
                Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
            };
            let (data, mime) = match crate::subsonic::resize_cover(
                bytes.to_vec(),
                &content_type,
                size.clamp(64, 1600),
            ) {
                Some(resized) => resized,
                None => (bytes.to_vec(), content_type),
            };
            if let Some(dir) = cache_path.parent() {
                if tokio::fs::create_dir_all(dir).await.is_ok() {
                    tokio::fs::write(&cache_path, &data).await.ok();
                }
            }
            cover_response(data, &mime)
        }
        _ => StatusCode::BAD_GATEWAY.into_response(),
    }
}

/// Обложка виртуального альбома: id вида `ytm-album-…` — берём обложку
/// любого трека альбома.
pub async fn serve_album_cover(
    state: &YtmState,
    config: &Config,
    db: &SqlitePool,
    user_id: &str,
    album_id: &str,
    size: u32,
) -> Response {
    let Some(album) = album_by_id(db, album_id).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let thumbnail: Option<String> =
        sqlx::query_scalar("SELECT thumbnail FROM ytm_albums WHERE album_id=? AND thumbnail!=''")
            .bind(&album.id)
            .fetch_optional(db)
            .await
            .unwrap_or_default();
    if let Some(url) = thumbnail {
        let response = serve_cover_url(state, config, &url, size).await;
        if response.status().is_success() {
            return response;
        }
    }
    let Some(video_id) = album_cover(db, &album.id, &album.artist, &album.album).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    serve_cover(state, config, db, user_id, &video_id, size).await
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
                    if let Err(error) = remember(&db, &[song]).await {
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

    // Fast path: InnerTube player endpoint with range probe.
    // Try WEB_REMIX (anonymous) first, then ANDROID client.
    // If both fail, fall back to yt-dlp.
    let anonymous = cookies.is_empty();
    let skip_innertube = if anonymous {
        let down = state.anonymous_down.lock().await;
        down.is_some_and(|until| until > Instant::now())
    } else {
        false
    };
    let attempt = if skip_innertube {
        Err(anyhow!(
            "anonymous InnerTube disabled after a recent failure"
        ))
    } else {
        innertube::stream_url(&state.client, cookies, video_id).await
    };
    let resolved = match attempt {
        Ok((url, mime, _)) => {
            *state.anonymous_down.lock().await = None;
            // Range probe: request first 256 KiB to verify the URL works.
            // This also ensures the CDN gives us a proper Content-Range response.
            let probe_size = 256 * 1024; // 256 KiB
            match probe_range(&state.client, &url, probe_size).await {
                Ok(probed_size) => Resolved {
                    url,
                    ext: ext_from_mime(&mime),
                    size: probed_size,
                    at: Instant::now(),
                },
                Err(_) => {
                    // Probe failed, fall back to yt-dlp
                    tracing::warn!(
                        "InnerTube stream probe failed for {video_id}, falling back to yt-dlp"
                    );
                    resolve_ytdlp(state, config, cookies, video_id).await?
                }
            }
        }
        Err(e) => {
            if anonymous {
                *state.anonymous_down.lock().await =
                    Some(Instant::now() + Duration::from_secs(1800));
            }
            tracing::warn!(
                "InnerTube stream_url failed for {video_id}: {e}, falling back to yt-dlp"
            );
            resolve_ytdlp(state, config, cookies, video_id).await?
        }
    };

    // Кэшируем и результат yt-dlp: иначе каждый play заново платит 4 секунды
    // резолва, хотя URL живёт несколько часов.
    state.resolved.lock().await.insert(key, resolved.clone());
    Ok(resolved)
}

/// Fallback resolver using yt-dlp. Анонимный запуск идёт первым: публичные
/// треки YouTube отдаёт без логина, а cookies-сессия без JS-рантайма часто
/// отвечает «Requested format is not available» и стоила второго запуска.
async fn resolve_ytdlp(
    state: &YtmState,
    config: &Config,
    cookies: &[Cookie],
    video_id: &str,
) -> Result<Resolved> {
    let first = run_ytdlp(config, video_id, None).await;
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
                "YouTube Music: анонимный yt-dlp не сработал ({reason}); пробую cookies профиля"
            );
            ytdlp_with_cookies(config, cookies, video_id).await?
        }
        Err(error) => {
            if cookies.is_empty() {
                return Err(error);
            }
            tracing::warn!(
                "YouTube Music: анонимный yt-dlp не сработал ({error}); пробую cookies профиля"
            );
            ytdlp_with_cookies(config, cookies, video_id).await?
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
    Ok(resolved)
}

async fn ytdlp_with_cookies(
    config: &Config,
    cookies: &[Cookie],
    video_id: &str,
) -> Result<std::process::Output> {
    let cookie_file = write_cookie_file(cookies).await?;
    let output = run_ytdlp(config, video_id, Some(&cookie_file)).await;
    tokio::fs::remove_file(&cookie_file).await.ok();
    let output = output?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("yt-dlp failed с cookies: {}", stderr.trim()));
    }
    Ok(output)
}

/// Range probe: request first `bytes` of the stream to verify CDN responds
/// with proper Content-Range. Returns actual content length from CDN.
async fn probe_range(client: &reqwest::Client, url: &str, bytes: u64) -> Result<u64> {
    let end = bytes - 1;
    let response = client
        .get(url)
        .header(header::RANGE, format!("bytes=0-{end}"))
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(anyhow!("Range probe failed: {status}"));
    }
    let range = response
        .headers()
        .get(header::CONTENT_RANGE)
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| anyhow!("No Content-Range header"))?;
    // Content-Range: bytes 0-262143/12345678
    let total = range
        .rsplit_once('/')
        .and_then(|(_, total)| total.parse().ok())
        .ok_or_else(|| anyhow!("Invalid Content-Range: {range}"))?;
    Ok(total)
}

fn ext_from_mime(mime: &str) -> String {
    if mime.contains("mp4") || mime.contains("m4a") {
        "m4a"
    } else if mime.contains("webm") || mime.contains("opus") {
        "webm"
    } else if mime.contains("mp3") {
        "mp3"
    } else {
        "m4a"
    }
    .to_string()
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

    #[test]
    fn mirrored_playlist_refresh_is_incremental() {
        let now = 1_000_000;
        // New playlist: always fetch.
        assert!(playlist_needs_refresh(None, 10, now));
        // Same track count and fresh mirror: no request.
        assert!(!playlist_needs_refresh(Some((10, now - 60)), 10, now));
        // Track count changed: fetch even if the mirror is fresh.
        assert!(playlist_needs_refresh(Some((10, now - 60)), 11, now));
        // Daily safety refresh catches reorders with an unchanged count.
        assert!(!playlist_needs_refresh(
            Some((10, now - PLAYLIST_REFRESH + 1)),
            10,
            now
        ));
        assert!(playlist_needs_refresh(
            Some((10, now - PLAYLIST_REFRESH - 1)),
            10,
            now
        ));
    }

    #[test]
    fn sidecar_playlist_payload_deserializes() {
        let detail: sidecar::Playlist = serde_json::from_value(json!({
            "playlistId": "PL123",
            "title": "Road trip",
            "owner": "Sanchoz",
            "trackCount": 2,
            "tracks": [
                {
                    "videoId": "abcdefghijk",
                    "title": "One",
                    "artists": [{ "name": "A", "id": "UCa" }],
                    "album": "Album",
                    "albumId": "MPREb_x",
                    "durationSeconds": 200,
                    "thumbnail": ""
                },
                { "videoId": "lmnopqrstuv", "title": "Two", "durationSeconds": 180 }
            ]
        }))
        .unwrap();
        assert_eq!(detail.playlist_id, "PL123");
        assert_eq!(detail.tracks.len(), 2);
        assert_eq!(detail.tracks[0].album, "Album");
        assert_eq!(detail.tracks[0].artists[0].name, "A");
        assert_eq!(detail.tracks[1].duration_seconds, 180);
    }

    /// Полный цикл зеркала плейлистов против фейкового sidecar: первый запуск
    /// копирует треки, второй не делает запросов, смена числа треков
    /// перезапрашивает, удалённый плейлист исчезает. Cookies уходят в
    /// `X-YTM-Cookies`.
    #[tokio::test]
    async fn sync_playlists_mirrors_incrementally() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let library = Arc::new(std::sync::Mutex::new(vec![json!({
            "playlistId": "PL1",
            "title": "Road trip",
            "count": 2,
            "thumbnail": ""
        })]));
        let playlist_requests = Arc::new(AtomicUsize::new(0));
        let seen_cookies = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));

        let app = axum::Router::new()
            .route(
                "/library/playlists",
                axum::routing::get({
                    let library = library.clone();
                    move || {
                        let library = library.clone();
                        async move {
                            let items = library.lock().unwrap().clone();
                            axum::Json(json!({ "playlists": items }))
                        }
                    }
                }),
            )
            .route(
                "/playlist/:id",
                axum::routing::get({
                    let playlist_requests = playlist_requests.clone();
                    let seen_cookies = seen_cookies.clone();
                    move |headers: HeaderMap, axum::extract::Path(id): axum::extract::Path<String>| {
                        let playlist_requests = playlist_requests.clone();
                        let seen_cookies = seen_cookies.clone();
                        async move {
                            seen_cookies.lock().unwrap().push(
                                headers
                                    .get("X-YTM-Cookies")
                                    .and_then(|value| value.to_str().ok())
                                    .unwrap_or_default()
                                    .to_string(),
                            );
                            playlist_requests.fetch_add(1, Ordering::SeqCst);
                            axum::Json(json!({
                                "playlistId": id,
                                "title": "Road trip",
                                "tracks": [
                                    { "videoId": "abcdefghijk", "title": "One", "durationSeconds": 100 },
                                    { "videoId": "lmnopqrstuv", "title": "Two", "durationSeconds": 200 }
                                ]
                            }))
                        }
                    }
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let db = crate::db::test_pool().await;
        let sidecar = Sidecar::new(&format!("http://127.0.0.1:{port}"), None).unwrap();
        let cookies = vec![Cookie {
            name: "SID".into(),
            value: "secret".into(),
        }];

        // First run: one playlist is copied with both tracks.
        let summary = sync_playlists_with(&sidecar, &db, "u1", &cookies)
            .await
            .unwrap();
        assert_eq!(summary["created"], 1);
        assert_eq!(summary["remote"], 1);
        assert_eq!(playlist_requests.load(Ordering::SeqCst), 1);
        assert_eq!(seen_cookies.lock().unwrap()[0], "SID=secret");

        let row: (String, String, i64, i64) = sqlx::query_as(
            "SELECT name, owner, remote_count, synced_at FROM playlists WHERE playlist_id = ?",
        )
        .bind("ytm-pl-PL1")
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(row.0, "Road trip");
        assert_eq!(row.1, "YouTube Music");
        assert_eq!(row.2, 2);
        assert!(row.3 > 0);
        let tracks: Vec<(String, i64)> = sqlx::query_as(
            "SELECT track_id, position FROM playlist_tracks
             WHERE playlist_id = ? ORDER BY position",
        )
        .bind("ytm-pl-PL1")
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(
            tracks,
            vec![
                ("ytm-abcdefghijk".to_string(), 0),
                ("ytm-lmnopqrstuv".to_string(), 1)
            ]
        );

        // Second run: nothing changed, no request to the sidecar.
        let summary = sync_playlists_with(&sidecar, &db, "u1", &cookies)
            .await
            .unwrap();
        assert_eq!(summary["skipped"], 1);
        assert_eq!(playlist_requests.load(Ordering::SeqCst), 1);

        // Track count changed: the playlist is refetched.
        library.lock().unwrap()[0]["count"] = json!(3);
        let summary = sync_playlists_with(&sidecar, &db, "u1", &cookies)
            .await
            .unwrap();
        assert_eq!(summary["updated"], 1);
        assert_eq!(playlist_requests.load(Ordering::SeqCst), 2);

        // Removed in YouTube: the mirror and its tracks disappear.
        library.lock().unwrap().clear();
        let summary = sync_playlists_with(&sidecar, &db, "u1", &cookies)
            .await
            .unwrap();
        assert_eq!(summary["removed"], 1);
        let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM playlists")
            .fetch_one(&db)
            .await
            .unwrap();
        let tracks_left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM playlist_tracks")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!((left, tracks_left), (0, 0));
    }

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

        let state = YtmState::new(None, None).unwrap();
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
        let state = YtmState::new(None, None).unwrap();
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

    #[tokio::test]
    async fn shadow_db_remember_and_meta_roundtrip() {
        let db = crate::db::test_pool().await;
        let songs = vec![Song {
            credits: vec![],
            video_id: "9bZkp7q19f0".into(),
            title: "Gangnam Style".into(),
            artist: "PSY".into(),
            album: "".into(),
            duration_secs: 253,
            thumbnail: "https://i.ytimg.com/vi/9bZkp7q19f0/maxres.jpg".into(),
            artist_id: String::new(),
            album_id: String::new(),
            year: None,
            track: None,
            genre: None,
            created_at: 0,
        }];
        remember(&db, &songs).await.unwrap();
        // Повторный remember с альбомом не должен затирать пустой альбом… а
        // вот с непустым — должен дополнить метаданные.
        let songs_with_album = vec![Song {
            album: "Psy 6".into(),
            ..songs[0].clone()
        }];
        remember(&db, &songs_with_album).await.unwrap();

        let meta = track_meta(&db, "9bZkp7q19f0").await.unwrap();
        assert_eq!(meta.title, "Gangnam Style");
        assert_eq!(meta.artist, "PSY");
        assert_eq!(meta.album, "Psy 6");
        assert_eq!(meta.duration_ms, 253_000);

        let albums = albums(&db).await.unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].album, "Psy 6");
        assert_eq!(albums[0].track_count, 1);
        let tracks = album_tracks(&db, "u", &albums[0]).await.unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0]["albumId"], albums[0].id);
        assert_eq!(tracks[0]["artistId"], artist_id_for("PSY"));
    }

    #[tokio::test]
    async fn remember_does_not_downgrade_good_metadata() {
        let db = crate::db::test_pool().await;
        let good = Song {
            credits: vec![],
            video_id: "9bZkp7q19f0".into(),
            title: "Karma Police".into(),
            artist: "Radiohead".into(),
            album: "OK Computer".into(),
            duration_secs: 261,
            thumbnail: "https://i.ytimg.com/vi/9bZkp7q19f0/maxres.jpg".into(),
            artist_id: String::new(),
            album_id: String::new(),
            year: None,
            track: None,
            genre: None,
            created_at: 0,
        };
        remember(&db, std::slice::from_ref(&good)).await.unwrap();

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
        remember(&db, &[noisy]).await.unwrap();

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
            credits: vec![],
            video_id: "9bZkp7q19f0".into(),
            title: "Gangnam Style".into(),
            artist: "PSY".into(),
            album: "Psy 6".into(),
            duration_secs: 253,
            thumbnail: "https://i.ytimg.com/vi/9bZkp7q19f0/maxres.jpg".into(),
            artist_id: String::new(),
            album_id: String::new(),
            year: None,
            track: None,
            genre: None,
            created_at: 0,
        };
        remember(&db, std::slice::from_ref(&first)).await.unwrap();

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
        remember(&db, &[reparsed]).await.unwrap();

        let meta = track_meta(&db, "9bZkp7q19f0").await.unwrap();
        assert_eq!(meta.artist, "PSY");
        assert_eq!(meta.album, "Psy 6");
        // Название и длительность не закреплены — берём свежие значения.
        assert_eq!(meta.title, "Gangnam Style (강남스타일) M/V");
        assert_eq!(meta.duration_ms, 254_000);

        // Плейсхолдер «YouTube Music» и пустой альбом не «настоящие» значения:
        // парсинг заполняет их, но настоящее значение снова не меняет.
        let radio = Song {
            credits: vec![],
            video_id: "aaaaaaaaaaa".into(),
            title: "Mixed Track".into(),
            artist: ARTIST_NAME.into(),
            album: String::new(),
            duration_secs: 200,
            thumbnail: String::new(),
            artist_id: String::new(),
            album_id: String::new(),
            year: None,
            track: None,
            genre: None,
            created_at: 0,
        };
        remember(&db, std::slice::from_ref(&radio)).await.unwrap();
        remember(
            &db,
            &[Song {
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
            &[Song {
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
            credits: vec![],
            video_id: id.into(),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            duration_secs: 200,
            thumbnail: String::new(),
            artist_id: String::new(),
            album_id: String::new(),
            year: None,
            track: None,
            genre: None,
            created_at: 0,
        };
        remember(
            &db,
            &[
                song("aaaaaaaaaaa", "Reckoner", "Radiohead", "In Rainbows"),
                song("bbbbbbbbbbb", "Radio Song", "R.E.M.", "Out of Time"),
                song("ccccccccccc", "Creep", "Radiohead", ""),
            ],
        )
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
        assert_eq!(like_pattern("creep", false), "%creep%");
        assert_eq!(like_pattern("a_b%c", false), "%a\\_b\\%c%");
        assert_eq!(like_pattern("back\\slash", false), "%back\\\\slash%");
        // Запрос, начинающийся с %, не теряет экранирование в префиксном бусте.
        let pattern = like_pattern("%ok", false);
        assert_eq!(pattern, "%\\%ok%");
        assert_eq!(pattern.trim_start_matches('%'), "\\%ok%");

        // Короткий запрос (< 4 символов) — только начало слова.
        assert!(like_short("ok"));
        assert!(!like_short("creep"));
        assert_eq!(like_pattern("ok", true), "% ok%");
        assert_eq!(
            like_column("title", true),
            "(' ' || title) LIKE ?1 ESCAPE '\\'"
        );
        assert_eq!(like_column("title", false), "title LIKE ?1 ESCAPE '\\'");
    }

    fn set(v: &[&str]) -> HashSet<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn map(v: &[(&str, i64)]) -> HashMap<String, i64> {
        v.iter().map(|(k, t)| (k.to_string(), *t)).collect()
    }

    const NOW: i64 = 10_000;

    #[test]
    fn like_sync_adds_both_directions() {
        let remote = set(&["aaa", "bbb", "ccc"]);
        let local = map(&[("bbb", 5), ("ccc", 5), ("ddd", 5)]);
        let plan = like_sync_plan(&remote, &local, &HashMap::new(), &HashMap::new(), NOW);
        assert_eq!(plan.add_local, vec!["aaa"]);
        assert_eq!(plan.push_like, vec!["ddd"]);
        assert!(plan.remove_local.is_empty());
        assert!(plan.push_unlike.is_empty());
    }

    #[test]
    fn like_sync_is_empty_when_likes_match() {
        let both = set(&["aaa", "bbb"]);
        let local = map(&[("aaa", 5), ("bbb", 5)]);
        let seen = map(&[("aaa", 5), ("bbb", 5)]);
        let plan = like_sync_plan(&both, &local, &seen, &HashMap::new(), NOW);
        assert!(plan.add_local.is_empty());
        assert!(plan.remove_local.is_empty());
        assert!(plan.push_like.is_empty());
        assert!(plan.push_unlike.is_empty());
    }

    #[test]
    fn wiped_stars_are_restored_from_youtube() {
        // Скриншот: «на YouTube: 199 · в избранное: 0». Все лайки подтверждены
        // в прошлых проходах, звёзды вычищены сканером — сверка должна
        // вернуть все 199 в избранное и ничего не снять в аккаунте.
        let ids: Vec<String> = (0..199).map(|n| format!("vid{n:08}")).collect();
        let remote: HashSet<String> = ids.iter().cloned().collect();
        let seen: HashMap<String, i64> = ids.iter().map(|id| (id.clone(), 5)).collect();
        let plan = like_sync_plan(&remote, &HashMap::new(), &seen, &HashMap::new(), NOW);
        assert_eq!(plan.add_local.len(), 199);
        assert!(plan.push_unlike.is_empty());
        assert!(plan.remove_local.is_empty());
    }

    #[test]
    fn unlike_on_youtube_removes_local_star() {
        // Раньше такой лайк возвращался и в избранное, и в аккаунт.
        let local = map(&[("aaa", 5)]);
        let seen = map(&[("aaa", 10)]);
        let plan = like_sync_plan(&HashSet::new(), &local, &seen, &HashMap::new(), NOW);
        assert_eq!(plan.remove_local, vec!["aaa"]);
        assert_eq!(plan.forget, vec!["aaa"]);
        assert!(plan.push_like.is_empty());
    }

    #[test]
    fn unliked_locally_is_unliked_on_youtube() {
        // Явное снятие в профиле: отметка в `ytm_unlikes` + трек ещё висит
        // в liked-плейлисте YouTube.
        let remote = set(&["aaa"]);
        let seen = map(&[("aaa", 5)]);
        let unlikes = map(&[("aaa", NOW - 60)]);
        let plan = like_sync_plan(&remote, &HashMap::new(), &seen, &unlikes, NOW);
        assert_eq!(plan.push_unlike, vec!["aaa"]);
        assert!(plan.add_local.is_empty());
    }

    #[test]
    fn missing_star_without_explicit_unlike_is_restored_not_pushed() {
        // Звезда пропала без действия пользователя (чистка сканера, сбой
        // записи): лайк в аккаунте не снимаем, а звезду возвращаем — ровно
        // случай со скриншота «на YouTube: 199 · в избранное: 0».
        let remote = set(&["aaa"]);
        let seen = map(&[("aaa", 5)]);
        let plan = like_sync_plan(&remote, &HashMap::new(), &seen, &HashMap::new(), NOW);
        assert!(plan.push_unlike.is_empty());
        assert_eq!(plan.add_local, vec!["aaa"]);
    }

    #[test]
    fn explicit_unlike_is_not_readded_locally() {
        // Снятие ещё не доехало до YouTube, но возвращать трек в избранное
        // сверка не должна.
        let remote = set(&["aaa"]);
        let unlikes = map(&[("aaa", NOW - 60)]);
        let plan = like_sync_plan(&remote, &HashMap::new(), &HashMap::new(), &unlikes, NOW);
        assert!(plan.add_local.is_empty());
        assert_eq!(plan.push_unlike, vec!["aaa"]);
    }

    #[test]
    fn stale_liked_list_does_not_resurrect_unlike() {
        // Снятие уже ушло в аккаунт, но YouTube отдаёт устаревший liked-список
        // с этим треком: сверка повторяет снятие, а не возвращает звезду.
        let remote = set(&["aaa"]);
        let unlikes = map(&[("aaa", NOW - 600)]);
        let plan = like_sync_plan(&remote, &HashMap::new(), &HashMap::new(), &unlikes, NOW);
        assert_eq!(plan.push_unlike, vec!["aaa"]);
        assert!(plan.add_local.is_empty());
        assert!(plan.forget.is_empty());
    }

    #[test]
    fn unlike_marker_is_dropped_once_youtube_loses_the_track() {
        let unlikes = map(&[("aaa", NOW - 600)]);
        let plan = like_sync_plan(
            &HashSet::new(),
            &HashMap::new(),
            &HashMap::new(),
            &unlikes,
            NOW,
        );
        assert!(plan.push_unlike.is_empty());
        assert_eq!(plan.forget, vec!["aaa"]);
    }

    #[test]
    fn relike_on_youtube_wins_after_the_marker_expires() {
        // В аккаунте трек снова лайкнули — отметка о снятии устарела, звезда
        // возвращается в избранное.
        let remote = set(&["aaa"]);
        let unlikes = map(&[("aaa", NOW - UNLIKE_GRACE - 1)]);
        let plan = like_sync_plan(&remote, &HashMap::new(), &HashMap::new(), &unlikes, NOW);
        assert!(plan.push_unlike.is_empty());
        assert_eq!(plan.add_local, vec!["aaa"]);
        assert_eq!(plan.forget, vec!["aaa"]);
    }

    #[test]
    fn unliked_on_both_sides_is_forgotten() {
        let seen = map(&[("aaa", 5)]);
        let plan = like_sync_plan(
            &HashSet::new(),
            &HashMap::new(),
            &seen,
            &HashMap::new(),
            NOW,
        );
        assert_eq!(plan.forget, vec!["aaa"]);
    }

    #[test]
    fn reliked_locally_after_sync_is_pushed_not_removed() {
        // Лайк сняли на YouTube, но профиль успел лайкнуть трек снова позже:
        // свежая звезда не должна быть затёрта сверкой.
        let local = map(&[("aaa", 20)]);
        let seen = map(&[("aaa", 5)]);
        let plan = like_sync_plan(&HashSet::new(), &local, &seen, &HashMap::new(), NOW);
        assert_eq!(plan.push_like, vec!["aaa"]);
        assert!(plan.remove_local.is_empty());
    }

    #[test]
    fn pushed_but_unconfirmed_like_waits_for_youtube() {
        let local = map(&[("aaa", 5)]);
        let seen = map(&[("aaa", 0)]);
        let plan = like_sync_plan(&HashSet::new(), &local, &seen, &HashMap::new(), NOW);
        assert_eq!(plan, LikeSyncPlan::default());
    }

    #[tokio::test]
    async fn star_change_marks_only_youtube_tracks() {
        let db = crate::db::test_pool().await;
        let id = "ytm-dQw4w9WgXcQ";
        note_star_change(&db, "u1", id, false).await.unwrap();
        let marked: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM ytm_unlikes WHERE user_id = 'u1'")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(marked, 1);

        // Повторное снятие не плодит строк, возврат лайка снимает отметку.
        note_star_change(&db, "u1", id, false).await.unwrap();
        note_star_change(&db, "u1", id, true).await.unwrap();
        let marked: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ytm_unlikes")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(marked, 0);

        // Локальный трек к лайкам YouTube отношения не имеет.
        note_star_change(&db, "u1", "local-1", false).await.unwrap();
        let marked: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ytm_unlikes")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(marked, 0);
    }

    #[tokio::test]
    async fn store_album_overwrites_old_metadata_and_bumps_version() {
        let db = crate::db::test_pool().await;
        let album = YtmAlbum {
            id: "ytm-album-test".into(),
            browse_id: "MPREb_test".into(),
            album: "Test Album".into(),
            artist: "Test Artist".into(),
            artist_id: "ytm-artist-test".into(),
            year: Some(1999),
            genre: Some("Old Genre".into()),
            track_count: 1,
            duration_ms: 1000,
            created_at: 1,
        };
        let remote = |genre: &str, year: i64, number: i64| sidecar::Album {
            album_type: String::new(),
            title: album.album.clone(),
            year: Some(year),
            genre: Some(genre.into()),
            genre_unavailable: false,
            artists: Vec::new(),
            track_count: 1,
            duration_seconds: 100,
            thumbnail: String::new(),
            description: String::new(),
            tracks: vec![sidecar::Track {
                video_id: "aaaaaaaaaaa".into(),
                title: "Track One".into(),
                artists: Vec::new(),
                album: album.album.clone(),
                album_id: album.browse_id.clone(),
                year: Some(year),
                duration_seconds: 100,
                thumbnail: String::new(),
                track_number: Some(number),
                is_available: true,
            }],
        };
        store_album(&db, &album, &remote("Old Genre", 1999, 1))
            .await
            .unwrap();
        // Второй проход имитирует переиндексацию: новые значения парсера
        // должны перекрыть старые, а не остаться за COALESCE.
        store_album(&db, &album, &remote("Hip-Hop/Rap", 2002, 7))
            .await
            .unwrap();

        let (genre, year, version): (Option<String>, Option<i64>, i64) =
            sqlx::query_as("SELECT genre, year, meta_version FROM ytm_albums WHERE album_id = ?")
                .bind(&album.id)
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(genre.as_deref(), Some("Hip-Hop/Rap"));
        assert_eq!(year, Some(2002));
        assert_eq!(version, META_VERSION);

        let (track_genre, track_year, track_number): (Option<String>, Option<i64>, Option<i64>) =
            sqlx::query_as("SELECT genre, year, track FROM ytm_tracks WHERE video_id = ?")
                .bind("aaaaaaaaaaa")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(track_genre.as_deref(), Some("Hip-Hop/Rap"));
        assert_eq!(track_year, Some(2002));
        assert_eq!(track_number, Some(7));
    }

    #[tokio::test]
    async fn pending_reindex_selects_only_outdated_albums() {
        let db = crate::db::test_pool().await;
        for (id, title, version) in [
            ("ytm-album-old", "Old", 0),
            ("ytm-album-new", "New", META_VERSION),
            ("ytm-album-singles", NO_ALBUM, 0),
        ] {
            sqlx::query(
                "INSERT INTO ytm_albums
                     (album_id, title, artist, created_at, synced_at, meta_version)
                 VALUES (?, ?, 'Artist', 1, 1, ?)",
            )
            .bind(id)
            .bind(title)
            .bind(version)
            .execute(&db)
            .await
            .unwrap();
        }
        let pending = pending_reindex(&db, 10).await.unwrap();
        assert_eq!(pending, vec!["ytm-album-old"]);
    }

    #[test]
    fn canonical_ids_accept_legacy_prefix() {
        assert_eq!(canonical_id("ytm").as_deref(), Some("ytm"));
        assert_eq!(
            canonical_id("ytm-9bZkp7q19f0").as_deref(),
            Some("ytm-9bZkp7q19f0")
        );
        assert_eq!(
            canonical_id("ytm-album-abc").as_deref(),
            Some("ytm-album-abc")
        );
        assert_eq!(
            canonical_id("yt:9bZkp7q19f0").as_deref(),
            Some("ytm-9bZkp7q19f0")
        );
        assert_eq!(
            canonical_id("yt:album-abc").as_deref(),
            Some("ytm-album-abc")
        );
        assert_eq!(canonical_id("local-key"), None);
    }

    #[tokio::test]
    async fn album_by_id_fills_counts_and_year_from_tracks() {
        let db = crate::db::test_pool().await;
        remember(
            &db,
            &[Song {
                credits: vec![],
                video_id: "9bZkp7q19f0".into(),
                title: "Gangnam Style".into(),
                artist: "PSY".into(),
                album: "Psy 6".into(),
                duration_secs: 253,
                thumbnail: String::new(),
                artist_id: String::new(),
                album_id: String::new(),
                year: Some(2012),
                track: None,
                genre: None,
                created_at: 0,
            }],
        )
        .await
        .unwrap();

        let id = album_id_for("PSY", "Psy 6");
        // Так выглядела строка каталога после старого синка: без счётчиков.
        sqlx::query(
            "UPDATE ytm_albums SET track_count = 0, duration_ms = 0, year = NULL WHERE album_id = ?",
        )
        .bind(&id)
        .execute(&db)
        .await
        .unwrap();

        let album = album_by_id(&db, &id).await.unwrap();
        assert_eq!(album.track_count, 1);
        assert_eq!(album.duration_ms, 253_000);
        assert_eq!(album.year, Some(2012));
    }

    #[tokio::test]
    async fn albums_are_deduplicated_by_normalized_title() {
        let db = crate::db::test_pool().await;
        for (id, title, artist, tracks) in [
            ("ytm-album-a", "Psy 6", "PSY", 1),
            ("ytm-album-b", "psy  6 ", "psy", 9),
        ] {
            sqlx::query(
                "INSERT INTO ytm_albums (album_id, title, artist, track_count, created_at, synced_at)
                 VALUES (?, ?, ?, ?, 1, 1)",
            )
            .bind(id)
            .bind(title)
            .bind(artist)
            .bind(tracks)
            .execute(&db)
            .await
            .unwrap();
        }

        let albums = albums(&db).await.unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].track_count, 9);
    }

    #[tokio::test]
    async fn search_shadow_artists_finds_rows_by_name() {
        let db = crate::db::test_pool().await;
        sqlx::query(
            "INSERT INTO ytm_artists (artist_id, name, created_at, synced_at)
             VALUES ('ytm-artist-psy', 'PSY', 1, 1)",
        )
        .execute(&db)
        .await
        .unwrap();
        let found = search_shadow_artists(&db, "psy", 5).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].artist_id, "ytm-artist-psy");
    }

    /// Артист без альбомов, треков и прослушиваний — шум выдачи: его прячут
    /// и теневая выдача, и живой путь, кроме точного совпадения имени.
    #[tokio::test]
    async fn search_hides_artists_without_any_content() {
        let db = crate::db::test_pool().await;
        for (id, name) in [
            ("ytm-artist-ghost", "Ghost"),
            ("ytm-artist-singer", "Singer"),
        ] {
            sqlx::query(
                "INSERT INTO ytm_artists (artist_id, name, created_at, synced_at)
                 VALUES (?, ?, 1, 1)",
            )
            .bind(id)
            .bind(name)
            .execute(&db)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO ytm_tracks (video_id, title, artist, album, created_at, last_used_at)
             VALUES ('vid-singer', 'Song', 'Singer', '', 1, 1)",
        )
        .execute(&db)
        .await
        .unwrap();

        assert!(
            shadow_artists(&db, "gho", 5).await.unwrap().is_empty(),
            "имя без содержимого не результат поиска"
        );
        assert_eq!(
            shadow_artists(&db, "Ghost", 5).await.unwrap().len(),
            1,
            "точное совпадение имени показываем"
        );
        assert!(!artist_is_visible(&db, "ytm-artist-ghost", "Ghost", "gho")
            .await
            .unwrap());
        assert!(artist_is_visible(&db, "ytm-artist-ghost", "Ghost", "Ghost")
            .await
            .unwrap());
        assert_eq!(
            shadow_artists(&db, "sing", 5).await.unwrap().len(),
            1,
            "трек без альбома — уже не шум"
        );
        assert!(artist_is_visible(&db, "ytm-artist-singer", "Singer", "sin")
            .await
            .unwrap());
    }

    /// Артист из живого поиска, у которого 14 видимых альбомов: 12 своих без
    /// подтверждённого счётчика треков и 2 старых без владельца. Рядом лежит
    /// шум: подтверждённо пустой альбом и альбом с пустым названием.
    async fn seed_nagart(db: &SqlitePool) -> String {
        let id = artist_id_for("NAGART");
        sqlx::query(
            "INSERT INTO ytm_artists (artist_id, name, created_at, synced_at)
             VALUES (?, 'NAGART', 1, 1)",
        )
        .bind(&id)
        .execute(db)
        .await
        .unwrap();
        for n in 0..12 {
            let title = format!("Album {n:02}");
            sqlx::query(
                "INSERT INTO ytm_albums
                     (album_id, title, artist, artist_id, track_count, created_at, synced_at)
                 VALUES (?, ?, 'NAGART', ?, 0, 1, 1)",
            )
            .bind(album_id_for("NAGART", &title))
            .bind(&title)
            .bind(&id)
            .execute(db)
            .await
            .unwrap();
        }
        for title in ["Legacy One", "Legacy Two"] {
            sqlx::query(
                "INSERT INTO ytm_albums
                     (album_id, title, artist, artist_id, track_count, created_at, synced_at)
                 VALUES (?, ?, 'NAGART', '', 1, 1, 1)",
            )
            .bind(album_id_for("NAGART", title))
            .bind(title)
            .execute(db)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO ytm_albums
                 (album_id, title, artist, artist_id, track_count, track_count_confirmed,
                  created_at, synced_at)
             VALUES ('ytm-album-empty', 'Пустой', 'NAGART', ?, 0, 1, 1, 1)",
        )
        .bind(&id)
        .execute(db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO ytm_albums
                 (album_id, title, artist, artist_id, track_count, created_at, synced_at)
             VALUES ('ytm-album-noname', '   ', 'NAGART', ?, 0, 1, 1)",
        )
        .bind(&id)
        .execute(db)
        .await
        .unwrap();
        id
    }

    #[tokio::test]
    async fn artist_album_count_matches_discography_on_every_path() {
        let db = crate::db::test_pool().await;
        let id = seed_nagart(&db).await;

        let list = albums_by_artist(&db, &id).await.unwrap();
        assert_eq!(list.len(), 14, "страница артиста: 12 своих + 2 старых");
        assert_eq!(artist_album_count(&db, &id).await.unwrap(), 14);

        let shadow = shadow_artists(&db, "nagart", 5).await.unwrap();
        assert_eq!(shadow.len(), 1);
        assert_eq!(shadow[0].0.album_count, 14, "теневая выдача");

        let live = remember_search_artist(
            &db,
            &innertube::Artist {
                browse_id: "UCnagart".into(),
                name: "NAGART".into(),
                thumbnail: String::new(),
                description: String::new(),
            },
        )
        .await
        .unwrap();
        assert_eq!(live.album_count, 14, "живой путь после remember");

        assert_eq!(artist_by_id(&db, &id).await.unwrap().album_count, 14);
        let counts = artist_album_counts(&db, std::slice::from_ref(&id))
            .await
            .unwrap();
        assert_eq!(counts[&id], 14, "пакетный счётчик для списков");
    }

    #[test]
    fn letter_groups_cover_ascii_cyrillic_and_junk() {
        assert!(LETTER_GROUPS.len() <= 30);
        assert_eq!(group_for("Adele").id, "ytm-group-a-e");
        assert_eq!(group_for("radiohead").id, "ytm-group-p-t");
        assert_eq!(group_for("Мумий Тролль").id, "ytm-group-cyr-m-r");
        assert_eq!(group_for("яблоко").id, "ytm-group-cyr-c-ya");
        assert_eq!(group_for("2Pac").id, "ytm-group-digits");
        assert_eq!(group_for("!!!").id, "ytm-group-hash");
        assert_eq!(
            group_by_id("ytm-group-hash").unwrap().name(),
            "YouTube Music · #"
        );
        assert!(group_by_id("ytm-album-x").is_none());
    }
}
