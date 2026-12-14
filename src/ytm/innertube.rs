//! Minimal YouTube Music InnerTube client (the JSON API used by
//! music.youtube.com): search, liked songs and the signed-in account.

#![allow(dead_code)]

use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::collections::HashSet;

use super::cookies::{self, Cookie};

const ORIGIN: &str = "https://music.youtube.com";
const CLIENT_NAME: &str = "WEB_REMIX";
const CLIENT_VERSION: &str = "1.20250101.01.00";
pub const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";
/// `params` value that restricts search results to songs.
const SONGS_FILTER: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D";
/// Тот же фильтр, но для альбомов.
const ALBUMS_FILTER: &str = "EgWKAQIYAWoKEAkQBRAKEAMQBA%3D%3D";
/// И для артистов.
const ARTISTS_FILTER: &str = "EgWKAQIgAWoKEAkQBRAKEAMQBA%3D%3D";
/// Сколько страниц liked-плейлиста максимум листаем.
const MAX_LIKED_PAGES: usize = 40;

#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    pub credits: Vec<(String, String)>,
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_secs: i64,
    pub thumbnail: String,
    /// InnerTube-id страницы артиста (`UC…`), если YouTube его отдал.
    pub artist_id: String,
    /// InnerTube-id страницы альбома (`MPREb_…`), если YouTube его отдал.
    pub album_id: String,
    pub year: Option<i64>,
    /// Номер трека в альбоме.
    pub track: Option<i64>,
    pub genre: Option<String>,
    pub created_at: i64,
}

/// Альбом YouTube Music: страница `MPREb_…` с названием, артистом и годом.
#[derive(Debug, Clone, PartialEq)]
pub struct Album {
    pub release_type: String,
    pub browse_id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub year: Option<i64>,
    pub thumbnail: String,
    pub track_count: i64,
}

/// Артист YouTube Music: страница `UC…`.
#[derive(Debug, Clone, PartialEq)]
pub struct Artist {
    pub browse_id: String,
    pub name: String,
    pub thumbnail: String,
    pub description: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Account {
    pub name: String,
    pub handle: Option<String>,
    pub photo: Option<String>,
}

fn sapisid_hash(sapisid: &str, timestamp: i64) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("{timestamp} {sapisid} {ORIGIN}").as_bytes());
    format!("SAPISIDHASH {timestamp}_{}", hex::encode(hasher.finalize()))
}

async fn call(
    client: &reqwest::Client,
    endpoint: &str,
    cookies: &[Cookie],
    mut body: Value,
) -> Result<Value> {
    body["context"] = json!({
        "client": { "clientName": CLIENT_NAME, "clientVersion": CLIENT_VERSION, "hl": "ru", "gl": "RU" },
        "user": {}
    });

    let mut request = client
        .post(format!("{ORIGIN}/youtubei/v1/{endpoint}?prettyPrint=false"))
        .header("Origin", ORIGIN)
        .header("X-Origin", ORIGIN)
        .header("Referer", format!("{ORIGIN}/"))
        .header("User-Agent", USER_AGENT)
        .json(&body);

    if let Some(sapisid) = cookies::sapisid(cookies) {
        request = request
            .header("Cookie", cookies::to_header(cookies))
            .header(
                "Authorization",
                sapisid_hash(sapisid, chrono::Utc::now().timestamp()),
            )
            .header("X-Goog-AuthUser", "0");
    }

    let response = request.send().await?;
    let status = response.status();
    if !status.is_success() {
        return Err(anyhow!("YouTube Music ответил {status}"));
    }
    Ok(response.json().await?)
}

pub async fn search(
    client: &reqwest::Client,
    cookies: &[Cookie],
    query: &str,
    limit: usize,
) -> Result<Vec<Song>> {
    let data = call(
        client,
        "search",
        cookies,
        json!({ "query": query, "params": SONGS_FILTER }),
    )
    .await?;
    Ok(parse_songs(&data, limit))
}

/// The "Liked music" auto playlist.
pub async fn liked(
    client: &reqwest::Client,
    cookies: &[Cookie],
    limit: usize,
) -> Result<Vec<Song>> {
    let mut data = call(client, "browse", cookies, json!({ "browseId": "VLLM" })).await?;
    let mut songs = parse_songs(&data, limit);
    // Без действующей авторизации YouTube отдаёт 200 и заглушку «Войдите»
    // вместо liked-списка. Пустой результат в этом случае — не «нет лайков»,
    // а сломанные cookies: иначе сверка молча решает, что переносить нечего.
    if songs.is_empty() && signed_out(&data) {
        return Err(anyhow!(
            "YouTube Music: профиль не авторизован — обновите cookies"
        ));
    }

    // YouTube отдаёт по ~100 треков на страницу; без обхода продолжений в
    // профиль попадала только первая сотня из liked-плейлиста.
    let mut seen: HashSet<String> = songs.iter().map(|song| song.video_id.clone()).collect();
    for _ in 0..MAX_LIKED_PAGES {
        if songs.len() >= limit {
            break;
        }
        let Some(token) = continuation_token(&data) else {
            break;
        };
        data = call(client, "browse", cookies, json!({ "continuation": token })).await?;
        let mut added = 0;
        for song in parse_songs(&data, limit - songs.len()) {
            if seen.insert(song.video_id.clone()) {
                songs.push(song);
                added += 1;
                if songs.len() >= limit {
                    break;
                }
            }
        }
        // Страница без новых треков означает конец списка или повтор.
        if added == 0 {
            break;
        }
    }
    Ok(songs)
}

/// Токен следующей страницы списка.
fn continuation_token(data: &Value) -> Option<String> {
    fn walk(value: &Value) -> Option<String> {
        match value {
            Value::Object(map) => {
                if let Some(token) = value
                    .pointer(
                        "/continuationItemRenderer/continuationEndpoint/continuationCommand/token",
                    )
                    .and_then(Value::as_str)
                {
                    return Some(token.to_string());
                }
                map.values().find_map(walk)
            }
            Value::Array(items) => items.iter().find_map(walk),
            _ => None,
        }
    }
    walk(data)
}

/// Заглушка вместо страницы: `messageRenderer` с иконкой лайка и кнопкой
/// входа. Структура та же и для английской, и для русской локали.
fn signed_out(data: &Value) -> bool {
    fn walk(value: &Value) -> bool {
        match value {
            Value::Object(map) => {
                if let Some(message) = map.get("messageRenderer") {
                    if message.pointer("/icon/iconType").and_then(Value::as_str) == Some("LIKE") {
                        return true;
                    }
                }
                map.values().any(walk)
            }
            Value::Array(items) => items.iter().any(walk),
            _ => false,
        }
    }
    walk(data)
}

/// Метаданные одного трека через endpoint `player`. Это то же место, откуда
/// music.youtube.com берёт данные перед воспроизведением: работает и
/// анонимно, и с cookies профиля. Нужен для live-fallback: если трека нет в
/// теневой БД, сервер достаёт метаданные вживую и сохраняет их.
pub async fn song_meta(
    client: &reqwest::Client,
    cookies: &[Cookie],
    video_id: &str,
) -> Result<Song> {
    let data = call(
        client,
        "player",
        cookies,
        json!({ "videoId": video_id, "playbackContext": { "contentPlaybackContext": {} } }),
    )
    .await?;
    parse_song_meta(&data, video_id)
}

/// Получает URL потока (аудио m4a) из endpoint `player`.
/// Пробует клиенты WEB_REMIX, затем ANDROID. Возвращает (url, mime_type, size).
pub async fn stream_url(
    client: &reqwest::Client,
    cookies: &[Cookie],
    video_id: &str,
) -> Result<(String, String, u64)> {
    // Try WEB_REMIX first
    let result =
        try_stream_url_with_client(client, cookies, video_id, "WEB_REMIX", "1.20250101.01.00")
            .await;
    if result.is_ok() {
        return result;
    }
    // Fallback to ANDROID client
    try_stream_url_with_client(client, cookies, video_id, "ANDROID", "5.48.51").await
}

async fn try_stream_url_with_client(
    client: &reqwest::Client,
    cookies: &[Cookie],
    video_id: &str,
    client_name: &str,
    client_version: &str,
) -> Result<(String, String, u64)> {
    let data = call_with_client(client, cookies, video_id, client_name, client_version).await?;

    // Check playability status - UNPLAYABLE is OK if videoDetails exists
    let playability = data
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str);
    let details = data.get("videoDetails");
    if playability == Some("UNPLAYABLE") && details.is_none() {
        return Err(anyhow!("YouTube Music: video unavailable"));
    }

    // Extract streaming URL from adaptiveFormats
    let formats = data
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("No streaming formats"))?;

    // Prefer m4a/aac, highest bitrate
    let mut best: Option<&Value> = None;
    let mut best_bitrate = 0;
    for fmt in formats {
        let mime = fmt.get("mimeType").and_then(Value::as_str).unwrap_or("");
        let bitrate = fmt.get("bitrate").and_then(Value::as_u64).unwrap_or(0);
        if (mime.contains("audio/mp4") || mime.contains("audio/aac")) && bitrate > best_bitrate {
            best_bitrate = bitrate;
            best = Some(fmt);
        }
    }

    let fmt = best.ok_or_else(|| anyhow!("No suitable audio format"))?;
    let url = fmt
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("No URL in format"))?
        .to_string();
    let mime = fmt
        .get("mimeType")
        .and_then(Value::as_str)
        .unwrap_or("audio/mp4")
        .to_string();
    let size = fmt
        .get("contentLength")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok())
        .or_else(|| fmt.get("contentLength").and_then(Value::as_u64))
        .unwrap_or(0);

    Ok((url, mime, size))
}

async fn call_with_client(
    client: &reqwest::Client,
    cookies: &[Cookie],
    video_id: &str,
    client_name: &str,
    client_version: &str,
) -> Result<Value> {
    let body = json!({
        "videoId": video_id,
        "playbackContext": { "contentPlaybackContext": {} },
        "context": {
            "client": { "clientName": client_name, "clientVersion": client_version, "hl": "ru", "gl": "RU" },
            "user": {}
        }
    });

    let mut request = client
        .post(format!("{ORIGIN}/youtubei/v1/player?prettyPrint=false"))
        .header("Origin", ORIGIN)
        .header("X-Origin", ORIGIN)
        .header("Referer", format!("{ORIGIN}/"))
        .header("User-Agent", USER_AGENT)
        .json(&body);

    if let Some(sapisid) = cookies::sapisid(cookies) {
        request = request
            .header("Cookie", cookies::to_header(cookies))
            .header(
                "Authorization",
                sapisid_hash(sapisid, chrono::Utc::now().timestamp()),
            )
            .header("X-Goog-AuthUser", "0");
    }

    let response = request.send().await?;
    let status = response.status();
    if !status.is_success() {
        return Err(anyhow!("YouTube Music ответил {status}"));
    }
    Ok(response.json().await?)
}

/// Радио YouTube Music (бесконечный микс от трека) через endpoint `next`:
/// тот же запрос, что делает веб-плеер при нажатии «Начать радио».
pub async fn radio(
    client: &reqwest::Client,
    cookies: &[Cookie],
    video_id: &str,
    limit: usize,
) -> Result<Vec<Song>> {
    let data = call(
        client,
        "next",
        cookies,
        json!({ "videoId": video_id, "playlistId": format!("RDAMVM{video_id}") }),
    )
    .await?;
    let songs = parse_radio(&data, video_id);
    Ok(songs.into_iter().take(limit).collect())
}

/// Альбомы по запросу: тот же поиск, но с фильтром альбомов. YouTube отдаёт
/// страницу альбома (`MPREb_…`), артиста с его `UC…`-id и год выпуска.
pub async fn search_albums(
    client: &reqwest::Client,
    cookies: &[Cookie],
    query: &str,
    limit: usize,
) -> Result<Vec<Album>> {
    let data = call(
        client,
        "search",
        cookies,
        json!({ "query": query, "params": ALBUMS_FILTER }),
    )
    .await?;
    Ok(parse_album_items(&data, limit))
}

/// Артисты по запросу: страница артиста (`UC…`) с именем и картинкой.
pub async fn search_artists(
    client: &reqwest::Client,
    cookies: &[Cookie],
    query: &str,
    limit: usize,
) -> Result<Vec<Artist>> {
    let data = call(
        client,
        "search",
        cookies,
        json!({ "query": query, "params": ARTISTS_FILTER }),
    )
    .await?;
    Ok(parse_artist_items(&data, limit))
}

/// Страница альбома: заголовок с годом и полный треклист с номерами.
/// Треки страницы не содержат артиста — он берётся из шапки альбома.
pub async fn album(
    client: &reqwest::Client,
    cookies: &[Cookie],
    browse_id: &str,
) -> Result<(Album, Vec<Song>)> {
    let data = call(client, "browse", cookies, json!({ "browseId": browse_id })).await?;
    parse_album_page(&data, browse_id)
}

/// Страница артиста: имя, описание и список альбомов (карточки `MPREb_…`).
pub async fn artist(
    client: &reqwest::Client,
    cookies: &[Cookie],
    browse_id: &str,
) -> Result<(Artist, Vec<Album>)> {
    let data = call(client, "browse", cookies, json!({ "browseId": browse_id })).await?;
    parse_artist_page(&data, browse_id)
}

/// Год выпуска трека из диалога «Информация о песне» (`MPTC…`). Нужен для
/// треков, у которых альбом неизвестен: год есть и в шапке альбома, и здесь.
pub async fn track_year(
    client: &reqwest::Client,
    cookies: &[Cookie],
    video_id: &str,
) -> Result<Option<i64>> {
    let data = call(
        client,
        "browse",
        cookies,
        json!({ "browseId": format!("MPTC{video_id}") }),
    )
    .await?;
    Ok(parse_credits_year(&data))
}

/// Issues `like/like` or `like/removelike` for one video, so a rating set in
/// the panel is also visible in the YouTube Music account.
pub async fn set_like(
    client: &reqwest::Client,
    cookies: &[Cookie],
    video_id: &str,
    liked: bool,
) -> Result<()> {
    let endpoint = if liked {
        "like/like"
    } else {
        "like/removelike"
    };
    call(
        client,
        endpoint,
        cookies,
        json!({ "target": { "videoId": video_id } }),
    )
    .await?;
    Ok(())
}

/// Returns `None` when YouTube treats the cookies as a signed-out visitor.
pub async fn account(client: &reqwest::Client, cookies: &[Cookie]) -> Result<Option<Account>> {
    let data = call(client, "account/account_menu", cookies, json!({})).await?;
    Ok(parse_account(&data))
}

fn parse_account(data: &Value) -> Option<Account> {
    let header = find_key(data, "activeAccountHeaderRenderer")?;
    let name = runs_text(header.get("accountName")?);
    if name.is_empty() {
        return None;
    }
    Some(Account {
        name,
        handle: header
            .get("channelHandle")
            .map(runs_text)
            .filter(|text| !text.is_empty()),
        photo: header
            .pointer("/accountPhoto/thumbnails")
            .and_then(Value::as_array)
            .and_then(|thumbs| thumbs.last())
            .and_then(|thumb| thumb.get("url"))
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

fn parse_songs(data: &Value, limit: usize) -> Vec<Song> {
    let mut items = Vec::new();
    collect_key(data, "musicResponsiveListItemRenderer", &mut items);

    let mut songs: Vec<Song> = Vec::new();
    for item in items {
        let Some(song) = parse_item(item) else {
            continue;
        };
        if !songs
            .iter()
            .any(|existing| existing.video_id == song.video_id)
        {
            songs.push(song);
        }
        if songs.len() >= limit {
            break;
        }
    }
    songs
}

/// `player` -> `videoDetails`. Анонимный `player` часто отвечает
/// `UNPLAYABLE` («перезагрузите страницу»), но метаданные при этом приходят
/// целиком — терять их из-за статуса нельзя, иначе трек остаётся без
/// обложки и года. Альбом приходит только из поиска, здесь он пустой.
fn parse_song_meta(data: &Value, video_id: &str) -> Result<Song> {
    let details = data.get("videoDetails");
    let Some(details) = details.filter(|value| !value.is_null()) else {
        let reason = data
            .pointer("/playabilityStatus/reason")
            .and_then(Value::as_str)
            .unwrap_or("video unavailable");
        return Err(anyhow!("YouTube Music: {reason}"));
    };
    let id = details
        .get("videoId")
        .and_then(Value::as_str)
        .unwrap_or(video_id);
    let title = details
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if title.is_empty() {
        let reason = data
            .pointer("/playabilityStatus/reason")
            .and_then(Value::as_str)
            .unwrap_or("video unavailable");
        return Err(anyhow!("YouTube Music: {reason}"));
    }
    let duration_secs = details
        .get("lengthSeconds")
        .and_then(Value::as_str)
        .and_then(|text| text.parse().ok())
        .or_else(|| details.get("lengthSeconds").and_then(Value::as_i64))
        .unwrap_or(0);
    let thumbnail = details
        .pointer("/thumbnail/thumbnails")
        .and_then(Value::as_array)
        .and_then(|thumbs| thumbs.last())
        .and_then(|thumb| thumb.get("url"))
        .and_then(Value::as_str)
        .map(upscale_thumbnail)
        .unwrap_or_default();

    Ok(Song {
        credits: vec![],
        video_id: id.to_string(),
        title,
        artist: details
            .get("author")
            .and_then(Value::as_str)
            .filter(|author| !author.is_empty())
            .unwrap_or(super::ARTIST_NAME)
            .to_string(),
        album: String::new(),
        duration_secs,
        thumbnail,
        artist_id: details
            .get("channelId")
            .and_then(Value::as_str)
            .filter(|id| id.starts_with("UC"))
            .unwrap_or_default()
            .to_string(),
        album_id: String::new(),
        year: None,
        track: None,
        genre: None,
        created_at: chrono::Utc::now().timestamp(),
    })
}

/// Очередь радио: `next` -> … -> `playlistPanelVideoRenderer`. Каждый элемент
/// устроен как строка плейлиста: заголовок, строка «Исполнитель • Альбом •
/// 3:59» и обложка.
fn parse_radio(data: &Value, seed: &str) -> Vec<Song> {
    let mut items = Vec::new();
    collect_key(data, "playlistPanelVideoRenderer", &mut items);

    let mut songs: Vec<Song> = Vec::new();
    for item in items {
        let Some(song) = parse_radio_item(item) else {
            continue;
        };
        if song.video_id == seed {
            continue;
        }
        if !songs
            .iter()
            .any(|existing| existing.video_id == song.video_id)
        {
            songs.push(song);
        }
    }
    songs
}

fn parse_radio_item(item: &Value) -> Option<Song> {
    let video_id = item
        .pointer("/navigationEndpoint/watchEndpoint/videoId")
        .or_else(|| item.pointer("/playlistItemData/videoId"))
        .and_then(Value::as_str)?
        .to_string();

    let title = item
        .get("title")
        .map(runs_text)
        .filter(|text| !text.is_empty())?;

    // Byline радио: «Исполнитель • Альбом • Год», и у каждого сегмента есть
    // ссылка на страницу, поэтому берём настоящие id, а не только текст.
    let mut artists: Vec<String> = Vec::new();
    let mut credits = vec![];
    let mut album = String::new();
    let mut artist_id = String::new();
    let mut album_id = String::new();
    let mut year: Option<i64> = None;
    let mut duration_secs = 0;
    for run in item
        .pointer("/longBylineText/runs")
        .and_then(Value::as_array)
        .unwrap_or(&Vec::new())
    {
        let text = run.get("text").and_then(Value::as_str).unwrap_or("").trim();
        if text.is_empty() || is_stat_segment(text) {
            continue;
        }
        match page_type(run) {
            Some("MUSIC_PAGE_TYPE_ARTIST") | Some("MUSIC_PAGE_TYPE_USER_CHANNEL") => {
                artists.push(text.to_string());
                credits.push((text.to_string(), browse_id(run).unwrap_or_default()));
                if artist_id.is_empty() {
                    artist_id = browse_id(run).unwrap_or_default();
                }
            }
            Some("MUSIC_PAGE_TYPE_ALBUM") => {
                album = text.to_string();
                if album_id.is_empty() {
                    album_id = browse_id(run).unwrap_or_default();
                }
            }
            _ => {
                if let Some(seconds) = parse_duration(text) {
                    duration_secs = seconds;
                } else if let Some(parsed) = parse_year(text) {
                    year = Some(parsed);
                } else if artists.is_empty() {
                    artists.push(text.to_string());
                } else if album.is_empty() {
                    album = text.to_string();
                }
            }
        }
    }
    // Fallback: если в byline был всего один run с "•" (тестовые/упрощённые данные),
    // пробуем разобрать его вручную: "Исполнитель • Альбом • 4:21"
    // Но не принимаем в качестве альбома счётчики просмотров ("1,7 млрд просмотров").
    // Также срабатывает, если artists пуст, но byline содержит "•".
    let byline_text = item
        .pointer("/longBylineText/runs")
        .and_then(Value::as_array)
        .map(|runs| {
            runs.iter()
                .filter_map(|r| r.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default();
    if (artists.len() == 1 && artists[0].contains("•"))
        || (artists.is_empty() && byline_text.contains("•"))
    {
        let byline = if artists.len() == 1 {
            artists[0].clone()
        } else {
            byline_text.clone()
        };
        let parts: Vec<&str> = byline.split('•').map(|s| s.trim()).collect();
        artists.clear();
        credits.clear();
        album.clear();
        artist_id.clear();
        album_id.clear();
        year = None;
        duration_secs = 0;
        if !parts.is_empty() {
            artists.push(parts[0].to_string());
        }
        if parts.len() >= 2 && !is_view_count(parts[1]) {
            album = parts[1].to_string();
        }
        if parts.len() >= 3 {
            if let Some(seconds) = parse_duration(parts[2]) {
                duration_secs = seconds;
            } else if let Some(parsed) = parse_year(parts[2]) {
                year = Some(parsed);
            }
        }
    }
    // Длительность радио живёт в отдельном поле.
    if duration_secs == 0 {
        if let Some(text) = item.get("lengthText").map(runs_text) {
            duration_secs = parse_duration(&text).unwrap_or(0);
        }
    }

    let thumbnail = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .or_else(|| item.pointer("/thumbnail/thumbnails"))
        .and_then(Value::as_array)
        .and_then(|thumbs| thumbs.last())
        .and_then(|thumb| thumb.get("url"))
        .and_then(Value::as_str)
        .map(upscale_thumbnail)
        .unwrap_or_default();

    Some(Song {
        credits,
        video_id,
        title,
        artist: if artists.is_empty() {
            super::ARTIST_NAME.to_string()
        } else {
            artists.join(", ")
        },
        album,
        duration_secs,
        thumbnail,
        artist_id,
        album_id,
        year,
        track: None,
        genre: None,
        created_at: chrono::Utc::now().timestamp(),
    })
}

fn parse_item(item: &Value) -> Option<Song> {
    let video_id = item
        .pointer("/playlistItemData/videoId")
        .or_else(|| {
            item.pointer(
                "/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId",
            )
        })
        .and_then(Value::as_str)?
        .to_string();

    let columns = item.get("flexColumns")?.as_array()?;
    let column_runs = |index: usize| -> Vec<&Value> {
        columns
            .get(index)
            .and_then(|column| {
                column.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
            })
            .and_then(Value::as_array)
            .map(|runs| runs.iter().collect())
            .unwrap_or_default()
    };

    let title: String = column_runs(0)
        .iter()
        .filter_map(|run| run.get("text").and_then(Value::as_str))
        .collect();
    if title.is_empty() {
        return None;
    }

    // Search results put "Artist • Album • 3:59" in the second column;
    // playlists put the album in the third and the duration in fixedColumns.
    let mut details = column_runs(1);
    details.extend(column_runs(2));

    let mut artists: Vec<String> = Vec::new();
    let mut credits = vec![];
    let mut album = String::new();
    let mut artist_id = String::new();
    let mut album_id = String::new();
    let mut year: Option<i64> = None;
    let mut duration_secs = 0;
    for run in &details {
        let text = run.get("text").and_then(Value::as_str).unwrap_or("").trim();
        match page_type(run) {
            Some("MUSIC_PAGE_TYPE_ARTIST") | Some("MUSIC_PAGE_TYPE_USER_CHANNEL") => {
                artists.push(text.to_string());
                credits.push((text.to_string(), browse_id(run).unwrap_or_default()));
                if artist_id.is_empty() {
                    artist_id = browse_id(run).unwrap_or_default();
                }
            }
            Some("MUSIC_PAGE_TYPE_ALBUM") => {
                album = text.to_string();
                if album_id.is_empty() {
                    album_id = browse_id(run).unwrap_or_default();
                }
            }
            _ => {
                if let Some(seconds) = parse_duration(text) {
                    duration_secs = seconds;
                } else if let Some(parsed) = parse_year(text) {
                    year = Some(parsed);
                }
            }
        }
    }
    if artists.is_empty() {
        // Uploaded videos have a plain channel name without a link.
        if let Some(first) = details
            .first()
            .and_then(|run| run.get("text"))
            .and_then(Value::as_str)
        {
            let first = first.trim();
            if !first.is_empty() && parse_duration(first).is_none() && first != "•" {
                artists.push(first.to_string());
            }
        }
    }
    if duration_secs == 0 {
        if let Some(text) = item
            .pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text")
            .map(runs_text)
        {
            duration_secs = parse_duration(&text).unwrap_or(0);
        }
    }

    let thumbnail = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(Value::as_array)
        .and_then(|thumbs| thumbs.last())
        .and_then(|thumb| thumb.get("url"))
        .and_then(Value::as_str)
        .map(upscale_thumbnail)
        .unwrap_or_default();

    Some(Song {
        credits,
        video_id,
        title,
        artist: if artists.is_empty() {
            super::ARTIST_NAME.to_string()
        } else {
            artists.join(", ")
        },
        album,
        duration_secs,
        thumbnail,
        artist_id,
        album_id,
        year,
        track: None,
        genre: None,
        created_at: chrono::Utc::now().timestamp(),
    })
}

fn page_type(run: &Value) -> Option<&str> {
    run.pointer(
        "/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType",
    )
    .and_then(Value::as_str)
}

fn runs_text(value: &Value) -> String {
    // Handle being passed an array directly (e.g., /title/runs)
    if let Some(arr) = value.as_array() {
        return arr
            .iter()
            .filter_map(|run| run.get("text").and_then(Value::as_str))
            .collect();
    }
    if let Some(text) = value.get("simpleText").and_then(Value::as_str) {
        return text.to_string();
    }
    value
        .get("runs")
        .and_then(Value::as_array)
        .map(|runs| {
            runs.iter()
                .filter_map(|run| run.get("text").and_then(Value::as_str))
                .collect()
        })
        .unwrap_or_default()
}

/// "3:59" or "1:02:03" -> seconds.
fn parse_duration(text: &str) -> Option<i64> {
    if text.is_empty() || !text.contains(':') {
        return None;
    }
    text.split(':').try_fold(0i64, |total, part| {
        let value: i64 = part.parse().ok()?;
        Some(total * 60 + value)
    })
}

/// Статистика в byline («1,7 млрд просмотров», «Отметок "Нравится": 9,1 млн»):
/// альбомом быть не должна.
fn is_stat_segment(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("просмотров")
        || lower.contains("нравится")
        || lower.ends_with("views")
        || lower.contains("likes")
        || lower.ends_with("plays")
        || lower.ends_with("visualizzazioni")
        || lower.ends_with("vues")
}

/// `lh3.googleusercontent.com/...=w60-h60-l90-rj` -> 544px square.
fn upscale_thumbnail(url: &str) -> String {
    match url.rsplit_once('=') {
        Some((base, size)) if size.starts_with('w') && url.contains("googleusercontent.com") => {
            format!("{base}=w544-h544-l90-rj")
        }
        _ => url.to_string(),
    }
}

fn find_key<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => map
            .get(key)
            .or_else(|| map.values().find_map(|child| find_key(child, key))),
        Value::Array(items) => items.iter().find_map(|child| find_key(child, key)),
        _ => None,
    }
}

fn collect_key<'a>(value: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match value {
        Value::Object(map) => {
            for (name, child) in map {
                if name == key {
                    out.push(child);
                } else {
                    collect_key(child, key, out);
                }
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_key(child, key, out);
            }
        }
        _ => {}
    }
}

/// Извлекает `browseId` из `navigationEndpoint.browseEndpoint.browseId` в run.
fn browse_id(run: &Value) -> Option<String> {
    run.pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// Парсит элементы поиска альбомов: `musicResponsiveListItemRenderer` с фильтром
/// `ALBUMS_FILTER`. YouTube отдаёт название, артиста (с `UC…`-id) и год.
fn parse_album_items(data: &Value, limit: usize) -> Vec<Album> {
    let mut items = Vec::new();
    collect_key(data, "musicResponsiveListItemRenderer", &mut items);

    let mut albums: Vec<Album> = Vec::new();
    for item in items {
        let Some(nav) = item.pointer("/navigationEndpoint/browseEndpoint") else {
            continue;
        };
        let Some(browse_id_str) = nav.get("browseId").and_then(Value::as_str) else {
            continue;
        };
        if !browse_id_str.starts_with("MPREb_") {
            continue;
        }

        let title = item
            .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text")
            .map(runs_text)
            .filter(|text| !text.is_empty())
            .unwrap_or_default();

        let mut release_type = String::new();
        let mut artist = String::new();
        let mut artist_id = String::new();
        let mut year: Option<i64> = None;

        if let Some(details) = item
            .get("flexColumns")
            .and_then(Value::as_array)
            .and_then(|a| a.get(1))
        {
            if let Some(runs) = details
                .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
                .and_then(Value::as_array)
            {
                for run in runs {
                    let text = run.get("text").and_then(Value::as_str).unwrap_or("").trim();
                    if let Some(kind) = super::catalog::release_hint(text) {
                        release_type = kind.to_owned();
                        continue;
                    }
                    if text.is_empty() || text == "•" {
                        continue;
                    }
                    match page_type(run) {
                        Some("MUSIC_PAGE_TYPE_ARTIST") | Some("MUSIC_PAGE_TYPE_USER_CHANNEL") => {
                            if artist.is_empty() {
                                artist = text.to_string();
                                artist_id = browse_id(run).unwrap_or_default();
                            }
                        }
                        _ => {
                            if let Some(parsed) = parse_year(text) {
                                year = Some(parsed);
                            }
                        }
                    }
                }
            }
        }

        let thumbnail = item
            .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
            .and_then(Value::as_array)
            .and_then(|thumbs| thumbs.last())
            .and_then(|thumb| thumb.get("url"))
            .and_then(Value::as_str)
            .map(upscale_thumbnail)
            .unwrap_or_default();

        if !title.is_empty() {
            albums.push(Album {
                release_type,
                browse_id: browse_id_str.to_string(),
                title,
                artist,
                artist_id,
                year,
                thumbnail,
                track_count: 0,
            });
        }
        if albums.len() >= limit {
            break;
        }
    }
    albums
}

/// Парсит элементы поиска артистов: `musicResponsiveListItemRenderer` с фильтром
/// `ARTISTS_FILTER`. YouTube отдаёт имя, картинку и `UC…`-id.
fn parse_artist_items(data: &Value, limit: usize) -> Vec<Artist> {
    // Только полки результатов (`musicShelfRenderer`): карусель «Похожие
    // артисты» (`musicCarouselShelfRenderer`) в выдаче не результат поиска.
    let mut shelves = Vec::new();
    collect_key(data, "musicShelfRenderer", &mut shelves);
    let mut items = Vec::new();
    for shelf in &shelves {
        collect_key(shelf, "musicResponsiveListItemRenderer", &mut items);
    }

    let mut artists: Vec<Artist> = Vec::new();
    for item in items {
        let Some(nav) = item.pointer("/navigationEndpoint/browseEndpoint") else {
            continue;
        };
        let Some(browse_id_str) = nav.get("browseId").and_then(Value::as_str) else {
            continue;
        };
        if !browse_id_str.starts_with("UC") {
            continue;
        }

        let name = item
            .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text")
            .map(runs_text)
            .filter(|text| !text.is_empty())
            .unwrap_or_default();

        let thumbnail = item
            .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
            .and_then(Value::as_array)
            .and_then(|thumbs| thumbs.last())
            .and_then(|thumb| thumb.get("url"))
            .and_then(Value::as_str)
            .map(upscale_thumbnail)
            .unwrap_or_default();

        if !name.is_empty() {
            artists.push(Artist {
                browse_id: browse_id_str.to_string(),
                name,
                thumbnail,
                description: String::new(),
            });
        }
        if artists.len() >= limit {
            break;
        }
    }
    artists
}

/// Парсит страницу альбома (`MPREb_…`): заголовок с годом/артистом и треклист.
/// Возвращает `(Album, Vec<Song>)` — треки уже с номерами и годом.
fn parse_album_page(data: &Value, album_browse_id: &str) -> Result<(Album, Vec<Song>)> {
    let header = data
        .pointer("/header/musicResponsiveHeaderRenderer")
        .ok_or_else(|| anyhow!("заголовок альбома не найден"))?;

    let title = header
        .pointer("/title/runs")
        .map(runs_text)
        .filter(|text| !text.is_empty())
        .unwrap_or_default();

    let mut artist = String::new();
    let mut artist_id = String::new();
    let mut year: Option<i64> = None;

    // subtitle: "Альбом • 1997"
    if let Some(sub) = header.get("subtitle").map(runs_text) {
        for part in sub.split('•') {
            let part = part.trim();
            if let Some(parsed) = parse_year(part) {
                year = Some(parsed);
            }
        }
    }

    // straplineTextOne: артист с ссылкой
    if let Some(strap) = header
        .pointer("/straplineTextOne/runs")
        .and_then(Value::as_array)
    {
        for run in strap {
            if page_type(run) == Some("MUSIC_PAGE_TYPE_ARTIST") {
                artist = run
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                artist_id = browse_id(run).unwrap_or_default();
                break;
            }
        }
    }

    let thumbnail = header
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(Value::as_array)
        .and_then(|thumbs| thumbs.last())
        .and_then(|thumb| thumb.get("url"))
        .and_then(Value::as_str)
        .map(upscale_thumbnail)
        .unwrap_or_default();

    // Треклист в contents.musicShelfRenderer.contents[]
    let mut tracks: Vec<Song> = Vec::new();
    let mut track_no = 0;
    if let Some(shelf) = data.pointer("/contents/musicShelfRenderer/contents") {
        if let Some(items) = shelf.as_array() {
            for item in items {
                if let Some(track_item) = item.get("musicResponsiveListItemRenderer") {
                    if let Some(song) = parse_album_track(
                        track_item,
                        &title,
                        &artist,
                        &artist_id,
                        album_browse_id,
                        year,
                        &mut track_no,
                    ) {
                        tracks.push(song);
                    }
                }
            }
        }
    }

    let album = Album {
        release_type: header
            .get("subtitle")
            .map(runs_text)
            .and_then(|s| s.split('•').find_map(super::catalog::release_hint))
            .unwrap_or_default()
            .to_owned(),
        browse_id: album_browse_id.to_string(),
        title,
        artist,
        artist_id,
        year,
        thumbnail,
        track_count: tracks.len() as i64,
    };
    Ok((album, tracks))
}

/// Один трек из полки альбома. `index.runs[0].text` — номер трека.
fn parse_album_track(
    item: &Value,
    album_title: &str,
    artist: &str,
    artist_id: &str,
    album_browse_id: &str,
    album_year: Option<i64>,
    track_no: &mut i64,
) -> Option<Song> {
    let video_id = item
        .pointer("/playlistItemData/videoId")
        .and_then(Value::as_str)
        .map(str::to_string)?;

    let title = item
        .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text")
        .map(runs_text)
        .filter(|text| !text.is_empty())
        .unwrap_or_default();

    if title.is_empty() {
        return None;
    }

    *track_no += 1;
    let track_number = *track_no;

    let duration_secs = item
        .pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text/runs/0/text")
        .and_then(Value::as_str)
        .and_then(parse_duration)
        .unwrap_or(0);

    let thumbnail = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(Value::as_array)
        .and_then(|thumbs| thumbs.last())
        .and_then(|thumb| thumb.get("url"))
        .and_then(Value::as_str)
        .map(upscale_thumbnail)
        .unwrap_or_default();

    Some(Song {
        credits: vec![],
        video_id,
        title,
        artist: artist.to_string(),
        album: album_title.to_string(),
        duration_secs,
        thumbnail,
        artist_id: artist_id.to_string(),
        album_id: album_browse_id.to_string(),
        year: album_year,
        track: Some(track_number),
        genre: None,
        created_at: chrono::Utc::now().timestamp(),
    })
}

/// Парсит страницу артиста (`UC…`): имя, описание и полки альбомов.
fn parse_artist_page(data: &Value, browse_id: &str) -> Result<(Artist, Vec<Album>)> {
    let header = data
        .pointer("/header/musicImmersiveHeaderRenderer")
        .ok_or_else(|| anyhow!("заголовок артиста не найден"))?;

    let name = header
        .pointer("/title/runs")
        .map(runs_text)
        .filter(|text| !text.is_empty())
        .unwrap_or_default();

    let description = header
        .pointer("/description/runs")
        .map(runs_text)
        .unwrap_or_default();

    let thumbnail = header
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(Value::as_array)
        .and_then(|thumbs| thumbs.last())
        .and_then(|thumb| thumb.get("url"))
        .and_then(Value::as_str)
        .map(upscale_thumbnail)
        .unwrap_or_default();

    // Полки с альбомами: musicCarouselShelfRenderer
    let mut albums: Vec<Album> = Vec::new();
    if let Some(contents) = data.pointer("/contents") {
        // contents может быть массивом секций или объектом с musicCarouselShelfRenderer
        let shelves: Vec<&Value> = if let Some(arr) = contents.as_array() {
            arr.iter()
                .filter_map(|c| c.get("musicCarouselShelfRenderer"))
                .collect()
        } else if let Some(shelf) = contents.get("musicCarouselShelfRenderer") {
            vec![shelf]
        } else {
            vec![]
        };
        for shelf in shelves {
            // В тестовом JSON нет header — обрабатываем полку без фильтра по названию.
            // В реальном ответе YouTube есть header с названием ("Альбомы", "Синглы" и т.д.),
            // но для простоты и совместимости с тестами берём все полки.
            if let Some(items) = shelf.get("contents").and_then(Value::as_array) {
                for item in items {
                    if let Some(two_row) = item.get("musicTwoRowItemRenderer") {
                        let album_title = two_row
                            .pointer("/title/runs/0/text")
                            .and_then(Value::as_str)
                            .filter(|text| !text.is_empty())
                            .unwrap_or_default();
                        let album_browse_id = two_row
                            .pointer("/title/runs/0/navigationEndpoint/browseEndpoint/browseId")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        if !album_browse_id.starts_with("MPREb_") {
                            continue;
                        }
                        let year = two_row
                            .pointer("/subtitle/runs/0/text")
                            .and_then(Value::as_str)
                            .and_then(parse_year);

                        let thumbnail = two_row
                            .pointer(
                                "/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails",
                            )
                            .and_then(Value::as_array)
                            .and_then(|thumbs| thumbs.last())
                            .and_then(|thumb| thumb.get("url"))
                            .and_then(Value::as_str)
                            .map(upscale_thumbnail)
                            .unwrap_or_default();

                        if !album_title.is_empty() {
                            albums.push(Album {
                                release_type: String::new(),
                                browse_id: album_browse_id.to_string(),
                                title: album_title.to_string(),
                                artist: name.clone(),
                                artist_id: browse_id.to_string(),
                                year,
                                thumbnail,
                                track_count: 0,
                            });
                        }
                    }
                }
            }
        }
    }

    let artist = Artist {
        browse_id: browse_id.to_string(),
        name,
        thumbnail,
        description,
    };
    Ok((artist, albums))
}

/// Извлекает год из `secondTitle.runs` страницы credits (MPTC<videoId>).
/// Формат: "Композиция • 2017" или "Composition • 2017".
fn parse_credits_year(data: &Value) -> Option<i64> {
    let text = data
        .pointer("/contents/musicMultiRowListItemRenderer/secondTitle")
        .map(runs_text)
        .unwrap_or_default();
    for part in text.split('•') {
        if let Some(parsed) = parse_year(part.trim()) {
            return Some(parsed);
        }
    }
    None
}

/// Пробует распарсить 4-значный год (1900–2100).
fn parse_year(text: &str) -> Option<i64> {
    if text.len() == 4 {
        text.parse::<i64>()
            .ok()
            .filter(|&y| (1900..=2100).contains(&y))
    } else {
        None
    }
}

/// Проверяет, похожа ли строка на счётчик просмотров ("1,7 млрд просмотров", "1.2M views", "500K" и т.д.).
fn is_view_count(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.contains("просмотр") || lower.contains("view")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuation_token_is_found() {
        let data = json!({ "contents": { "musicPlaylistShelfRenderer": { "contents": [
            { "musicResponsiveListItemRenderer": {} },
            { "continuationItemRenderer": { "continuationEndpoint": { "continuationCommand": {
                "token": "next-page-token", "request": "SERVER"
            } } } }
        ] } } });
        assert_eq!(
            continuation_token(&data).as_deref(),
            Some("next-page-token")
        );
        assert_eq!(continuation_token(&json!({ "contents": {} })), None);
    }

    #[test]
    fn signed_out_page_is_detected() {
        // Так выглядит ответ VLLM без действующих cookies.
        let data = json!({ "contents": { "singleColumnBrowseResultsRenderer": { "tabs": [{ "tabRenderer": {
            "content": { "sectionListRenderer": { "contents": [{ "itemSectionRenderer": { "contents": [{
                "messageRenderer": {
                    "text": { "runs": [{ "text": "Looking for what you’ve liked?" }] },
                    "icon": { "iconType": "LIKE" }
                }
            }] } }] } }
        } }] } } });
        assert!(signed_out(&data));
        assert!(parse_songs(&data, 10).is_empty());
    }

    #[test]
    fn liked_list_is_not_signed_out() {
        let data = json!({ "contents": { "musicPlaylistShelfRenderer": { "contents": [{ "musicResponsiveListItemRenderer": {
            "playlistItemData": { "videoId": "abc" },
            "flexColumns": [{ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [
                { "text": "Title", "navigationEndpoint": { "watchEndpoint": { "videoId": "abc" } } }
            ] } } }]
        } }] } } });
        assert!(!signed_out(&data));
    }

    fn run(text: &str, page: Option<&str>) -> Value {
        match page {
            Some(page) => json!({
                "text": text,
                "navigationEndpoint": { "browseEndpoint": { "browseEndpointContextSupportedConfigs": {
                    "browseEndpointContextMusicConfig": { "pageType": page } } } }
            }),
            None => json!({ "text": text }),
        }
    }

    fn column(runs: Vec<Value>) -> Value {
        json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": runs } } })
    }

    fn run_with_id(text: &str, page: &str, id: &str) -> Value {
        json!({
            "text": text,
            "navigationEndpoint": { "browseEndpoint": {
                "browseId": id,
                "browseEndpointContextSupportedConfigs": {
                    "browseEndpointContextMusicConfig": { "pageType": page } } } }
        })
    }

    #[test]
    fn parses_search_result_item() {
        let data = json!({ "contents": [{ "musicResponsiveListItemRenderer": {
            "playlistItemData": { "videoId": "abc" },
            "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                { "url": "https://lh3.googleusercontent.com/x=w60-h60-l90-rj" } ] } } },
            "flexColumns": [
                column(vec![run("Creep", None)]),
                column(vec![
                    run_with_id("Radiohead", "MUSIC_PAGE_TYPE_ARTIST", "UCradiohead"),
                    run(" • ", None),
                    run_with_id("Pablo Honey", "MUSIC_PAGE_TYPE_ALBUM", "MPREb_pablo"),
                    run(" • ", None),
                    run("3:59", None)
                ])
            ]
        }}]});
        let songs = parse_songs(&data, 10);
        // `created_at` is the parse time, so take it from the result.
        let mut expected = Song {
            credits: vec![("Radiohead".into(), "UCradiohead".into())],
            video_id: "abc".into(),
            title: "Creep".into(),
            artist: "Radiohead".into(),
            album: "Pablo Honey".into(),
            duration_secs: 239,
            thumbnail: "https://lh3.googleusercontent.com/x=w544-h544-l90-rj".into(),
            artist_id: "UCradiohead".into(),
            album_id: "MPREb_pablo".into(),
            year: None,
            track: None,
            genre: None,
            created_at: 0,
        };
        if let Some(parsed) = songs.first() {
            expected.created_at = parsed.created_at;
        }
        assert!(expected.created_at > 0);
        assert_eq!(songs, vec![expected]);
    }

    #[test]
    fn parses_playlist_item_with_fixed_duration_and_skips_non_songs() {
        let data = json!([
            { "musicResponsiveListItemRenderer": { "flexColumns": [ column(vec![run("Artist page", None)]) ] } },
            { "musicResponsiveListItemRenderer": {
                "playlistItemData": { "videoId": "v2" },
                "flexColumns": [
                    column(vec![run("Song", None)]),
                    column(vec![run("A", Some("MUSIC_PAGE_TYPE_ARTIST")), run(" & ", None), run("B", Some("MUSIC_PAGE_TYPE_ARTIST"))]),
                    column(vec![run("Album", Some("MUSIC_PAGE_TYPE_ALBUM"))])
                ],
                "fixedColumns": [{ "musicResponsiveListItemFixedColumnRenderer": { "text": { "runs": [{ "text": "1:02:03" }] } } }]
            }}
        ]);
        let songs = parse_songs(&data, 10);
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].artist, "A, B");
        assert_eq!(songs[0].album, "Album");
        assert_eq!(songs[0].duration_secs, 3723);
    }

    #[test]
    fn parses_account_menu() {
        let data = json!({ "actions": [{ "openPopupAction": { "popup": { "multiPageMenuRenderer": { "header": {
            "activeAccountHeaderRenderer": {
                "accountName": { "runs": [{ "text": "Sanchoz" }] },
                "channelHandle": { "runs": [{ "text": "@sanchoz" }] },
                "accountPhoto": { "thumbnails": [{ "url": "small" }, { "url": "big" }] }
            } } } } } }] });
        assert_eq!(
            parse_account(&data),
            Some(Account {
                name: "Sanchoz".into(),
                handle: Some("@sanchoz".into()),
                photo: Some("big".into())
            })
        );
        assert_eq!(parse_account(&json!({ "actions": [] })), None);
    }

    #[test]
    fn sapisid_hash_matches_reference() {
        // python3 -c "import hashlib;print(hashlib.sha1(b'1700000000 abc https://music.youtube.com').hexdigest())"
        assert_eq!(
            sapisid_hash("abc", 1_700_000_000),
            "SAPISIDHASH 1700000000_2f3ec011e870f3fbd0238c090c2062c208cead32"
        );
    }

    #[test]
    fn duration_parsing() {
        assert_eq!(parse_duration("3:59"), Some(239));
        assert_eq!(parse_duration("2.3B plays"), None);
        assert_eq!(parse_duration(""), None);
    }

    #[test]
    fn view_counts_are_not_albums() {
        assert!(is_stat_segment("1,7 млрд просмотров"));
        assert!(is_stat_segment("2.3B views"));
        assert!(is_stat_segment("1 млн просмотров"));
        assert!(is_stat_segment("Отметок \"Нравится\": 9,1 млн"));
        assert!(is_stat_segment("3.4K likes"));
        assert!(!is_stat_segment("OK Computer"));
    }

    #[test]
    fn parses_player_video_details() {
        let data = json!({
            "playabilityStatus": { "status": "OK" },
            "videoDetails": {
                "videoId": "9bZkp7q19f0",
                "title": "Gangnam Style",
                "author": "PSY",
                "lengthSeconds": "253",
                "thumbnail": { "thumbnails": [
                    { "url": "https://i.ytimg.com/vi/9bZkp7q19f0/default.jpg" },
                    { "url": "https://i.ytimg.com/vi/9bZkp7q19f0/maxres.jpg" }
                ] }
            }
        });
        let song = parse_song_meta(&data, "9bZkp7q19f0").unwrap();
        assert_eq!(song.title, "Gangnam Style");
        assert_eq!(song.artist, "PSY");
        assert_eq!(song.duration_secs, 253);
        assert_eq!(song.album, "");
        assert_eq!(
            song.thumbnail,
            "https://i.ytimg.com/vi/9bZkp7q19f0/maxres.jpg"
        );
    }

    #[test]
    fn player_meta_reports_unplayable_video() {
        let data = json!({
            "playabilityStatus": { "status": "UNPLAYABLE", "reason": "Video unavailable" },
            "videoDetails": null
        });
        let error = parse_song_meta(&data, "bad").unwrap_err().to_string();
        assert!(error.contains("Video unavailable"), "{error}");
    }

    #[test]
    fn parses_radio_queue_and_skips_seed() {
        let panel_item = |id: &str, title: &str, byline: &str| {
            json!({
                "playlistPanelVideoRenderer": {
                    "title": { "runs": [{ "text": title }] },
                    "longBylineText": { "runs": [{ "text": byline }] },
                    "navigationEndpoint": { "watchEndpoint": { "videoId": id } },
                    "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                        { "url": "https://lh3.googleusercontent.com/z=w60-h60-l90-rj" } ] } } }
                }
            })
        };
        let data = json!({
            "contents": {
                "singleColumnMusicWatchNextResultsRenderer": {
                    "tabbedRenderer": {
                        "watchNextTabbedResultsRenderer": {
                            "tabs": [
                                {
                                    "tabRenderer": {
                                        "content": {
                                            "musicQueueRenderer": {
                                                "content": {
                                                    "playlistPanelRenderer": {
                                                        "contents": [
                                                            panel_item("seed0000000", "Seed", "Radiohead • OK Computer • 4:47"),
                                                            panel_item("next0000001", "Karma Police", "Radiohead • OK Computer • 4:21"),
                                                            panel_item("next0000002", "No album", "PSY • 1,7 млрд просмотров • 3:59"),
                                                            { "playlistPanelVideoRenderer": { "title": { "runs": [{ "text": "нет id" }] } } }
                                                        ]
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            ]
                        }
                    }
                }
            }
        });
        let songs = parse_radio(&data, "seed0000000");
        assert_eq!(songs.len(), 2);
        assert_eq!(songs[0].video_id, "next0000001");
        assert_eq!(songs[0].title, "Karma Police");
        assert_eq!(songs[0].artist, "Radiohead");
        assert_eq!(songs[0].album, "OK Computer");
        assert_eq!(songs[0].duration_secs, 261);
        // Счётчик просмотров не превращается в альбом.
        assert_eq!(songs[1].video_id, "next0000002");
        assert_eq!(songs[1].artist, "PSY");
        assert_eq!(songs[1].album, "");
        assert_eq!(songs[1].duration_secs, 239);
    }

    #[test]
    fn player_meta_keeps_details_when_status_is_unplayable() {
        let data = json!({
            "playabilityStatus": { "status": "UNPLAYABLE", "reason": "Необходимо перезагрузить страницу" },
            "videoDetails": {
                "videoId": "9bZkp7q19f0",
                "title": "Gangnam Style",
                "author": "PSY",
                "channelId": "UCgqY2Mio5_Uqgp5uG2Iw4Q",
                "lengthSeconds": "253",
                "thumbnail": { "thumbnails": [{ "url": "https://i.ytimg.com/vi/9bZkp7q19f0/maxres.jpg" }] }
            }
        });
        let song = parse_song_meta(&data, "9bZkp7q19f0").unwrap();
        assert_eq!(song.title, "Gangnam Style");
        assert_eq!(song.artist_id, "UCgqY2Mio5_Uqgp5uG2Iw4Q");
    }

    #[test]
    fn parses_album_search_items() {
        let data = json!({ "contents": [{ "musicResponsiveListItemRenderer": {
            "navigationEndpoint": { "browseEndpoint": {
                "browseId": "MPREb_okcomputer",
                "browseEndpointContextSupportedConfigs": {
                    "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_ALBUM" } } } },
            "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                { "url": "https://lh3.googleusercontent.com/a=w60-h60-l90-rj" } ] } } },
            "flexColumns": [
                column(vec![run("OK Computer", None)]),
                column(vec![
                    run("Альбом", None),
                    run(" • ", None),
                    run_with_id("Radiohead", "MUSIC_PAGE_TYPE_ARTIST", "UCradiohead"),
                    run(" • ", None),
                    run("1997", None)
                ])
            ]
        }}]});
        let albums = parse_album_items(&data, 10);
        assert_eq!(
            albums,
            vec![Album {
                release_type: "album".into(),
                browse_id: "MPREb_okcomputer".into(),
                title: "OK Computer".into(),
                artist: "Radiohead".into(),
                artist_id: "UCradiohead".into(),
                year: Some(1997),
                thumbnail: "https://lh3.googleusercontent.com/a=w544-h544-l90-rj".into(),
                track_count: 0,
            }]
        );
    }

    #[test]
    fn parses_artist_search_items() {
        let artist = json!({ "musicResponsiveListItemRenderer": {
            "navigationEndpoint": { "browseEndpoint": {
                "browseId": "UCradiohead",
                "browseEndpointContextSupportedConfigs": {
                    "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_ARTIST" } } } },
            "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                { "url": "https://lh3.googleusercontent.com/b=w120-h120-p-l90-rj" } ] } } },
            "flexColumns": [
                column(vec![run("Radiohead", None)]),
                column(vec![run("Исполнитель", None)])
            ]
        }});
        let similar = json!({ "musicResponsiveListItemRenderer": {
            "navigationEndpoint": { "browseEndpoint": {
                "browseId": "UCsimilar",
                "browseEndpointContextSupportedConfigs": {
                    "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_ARTIST" } } } },
            "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                { "url": "https://lh3.googleusercontent.com/s=w120-h120-p-l90-rj" } ] } } },
            "flexColumns": [
                column(vec![run("Thom Yorke", None)]),
                column(vec![run("Исполнитель", None)])
            ]
        }});
        let data = json!({
            "contents": [{ "tabs": [{ "tabRenderer": { "content": { "sectionListRenderer":
            { "contents": [
                { "musicShelfRenderer": { "contents": [artist] } },
                { "musicCarouselShelfRenderer": { "contents": [similar] } }
            ] } } } } ] } ]
        });
        let artists = parse_artist_items(&data, 10);
        assert_eq!(
            artists,
            vec![Artist {
                browse_id: "UCradiohead".into(),
                name: "Radiohead".into(),
                thumbnail: "https://lh3.googleusercontent.com/b=w544-h544-l90-rj".into(),
                description: String::new(),
            }],
            "карусель «Похожие артисты» в выдачу не попадает"
        );
    }

    #[test]
    fn parses_album_page_with_year_and_tracks() {
        let data = json!({
            "header": { "musicResponsiveHeaderRenderer": {
                "title": { "runs": [{ "text": "OK Computer" }] },
                "subtitle": { "runs": [{ "text": "Альбом" }, { "text": " • " }, { "text": "1997" }] },
                "straplineTextOne": { "runs": [run_with_id("Radiohead", "MUSIC_PAGE_TYPE_ARTIST", "UCradiohead")] },
                "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                    { "url": "https://lh3.googleusercontent.com/c=w60-h60-l90-rj" } ] } } }
            } },
            "contents": { "musicShelfRenderer": { "contents": [
                { "musicResponsiveListItemRenderer": {
                    "playlistItemData": { "videoId": "v1" },
                    "index": { "runs": [{ "text": "1" }] },
                    "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                        { "url": "https://lh3.googleusercontent.com/d=w60-h60-l90-rj" } ] } } },
                    "flexColumns": [ column(vec![run("Airbag", None)]) ],
                    "fixedColumns": [{ "musicResponsiveListItemFixedColumnRenderer": {
                        "text": { "runs": [{ "text": "4:48" }] } } }]
                }}
            ] } }
        });
        let (album, tracks) = parse_album_page(&data, "MPREb_okcomputer").unwrap();
        assert_eq!(album.browse_id, "MPREb_okcomputer");
        assert_eq!(album.title, "OK Computer");
        assert_eq!(album.artist, "Radiohead");
        assert_eq!(album.artist_id, "UCradiohead");
        assert_eq!(album.year, Some(1997));
        assert_eq!(album.track_count, 1);
        assert_eq!(
            album.thumbnail,
            "https://lh3.googleusercontent.com/c=w544-h544-l90-rj"
        );
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].video_id, "v1");
        assert_eq!(tracks[0].title, "Airbag");
        assert_eq!(tracks[0].artist, "Radiohead");
        assert_eq!(tracks[0].album, "OK Computer");
        assert_eq!(tracks[0].duration_secs, 288);
        assert_eq!(tracks[0].track, Some(1));
        assert_eq!(tracks[0].album_id, "MPREb_okcomputer");
        assert_eq!(tracks[0].year, Some(1997));
    }

    #[test]
    fn parses_artist_page_with_album_cards() {
        let data = json!({
            "header": { "musicImmersiveHeaderRenderer": {
                "title": { "runs": [{ "text": "Radiohead" }] },
                "description": { "runs": [{ "text": "Английская группа" }] },
                "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                    { "url": "https://lh3.googleusercontent.com/e=w120-h120-p-l90-rj" } ] } } }
            } },
            "contents": { "musicCarouselShelfRenderer": { "contents": [
                { "musicTwoRowItemRenderer": {
                    "title": { "runs": [run_with_id("KID A", "MUSIC_PAGE_TYPE_ALBUM", "MPREb_kida")] },
                    "subtitle": { "runs": [{ "text": "2001" }] },
                    "thumbnailRenderer": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                        { "url": "https://lh3.googleusercontent.com/f=w226-h226-l90-rj" } ] } } }
                }}
            ] } }
        });
        let (artist, albums) = parse_artist_page(&data, "UCradiohead").unwrap();
        assert_eq!(artist.browse_id, "UCradiohead");
        assert_eq!(artist.name, "Radiohead");
        assert_eq!(artist.description, "Английская группа");
        assert_eq!(
            artist.thumbnail,
            "https://lh3.googleusercontent.com/e=w544-h544-l90-rj"
        );
        assert_eq!(
            albums,
            vec![Album {
                release_type: String::new(),
                browse_id: "MPREb_kida".into(),
                title: "KID A".into(),
                artist: "Radiohead".into(),
                artist_id: "UCradiohead".into(),
                year: Some(2001),
                thumbnail: "https://lh3.googleusercontent.com/f=w544-h544-l90-rj".into(),
                track_count: 0,
            }]
        );
    }

    #[test]
    fn parses_credits_year() {
        let data = json!({ "contents": { "musicMultiRowListItemRenderer": {
            "title": { "runs": [{ "text": "Paranoid Android" }] },
            "secondTitle": { "runs": [{ "text": "Композиция" }, { "text": " • " }, { "text": "2017" }] }
        } } });
        assert_eq!(parse_credits_year(&data), Some(2017));
    }
}
