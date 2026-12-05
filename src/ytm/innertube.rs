//! Minimal YouTube Music InnerTube client (the JSON API used by
//! music.youtube.com): search, liked songs and the signed-in account.

use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};

use super::cookies::{self, Cookie};

const ORIGIN: &str = "https://music.youtube.com";
const CLIENT_NAME: &str = "WEB_REMIX";
const CLIENT_VERSION: &str = "1.20250101.01.00";
pub const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";
/// `params` value that restricts search results to songs.
const SONGS_FILTER: &str = "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D";

#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// InnerTube `browseId` альбома (`MPREb…`) — позволяет подтянуть полную
    /// страницу альбома: год, номера треков, обложку.
    pub album_id: Option<String>,
    pub duration_secs: i64,
    pub thumbnail: String,
}

/// Строка трека на странице альбома.
#[derive(Debug, Clone, PartialEq)]
pub struct AlbumTrack {
    pub video_id: String,
    pub title: String,
    pub track_number: Option<i64>,
    /// Исполнитель строки (на сборниках отличается от исполнителя альбома).
    pub artist: String,
    pub duration_secs: i64,
}

/// Полная страница альбома (`browseId: MPREb…`).
#[derive(Debug, Clone, PartialEq)]
pub struct Album {
    pub browse_id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<i64>,
    pub thumbnail: String,
    pub tracks: Vec<AlbumTrack>,
}

/// Категория раздела «Настроения и жанры».
#[derive(Debug, Clone, PartialEq)]
pub struct Mood {
    pub browse_id: String,
    pub title: String,
}

/// Подборка внутри категории (обычный плейлист YouTube Music).
#[derive(Debug, Clone, PartialEq)]
pub struct MoodPlaylist {
    pub playlist_id: String,
    pub title: String,
    pub thumbnail: String,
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

/// The "Liked music" auto playlist (first page).
pub async fn liked(
    client: &reqwest::Client,
    cookies: &[Cookie],
    limit: usize,
) -> Result<Vec<Song>> {
    let data = call(client, "browse", cookies, json!({ "browseId": "VLLM" })).await?;
    Ok(parse_songs(&data, limit))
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

/// Полная страница альбома по `browseId` (`MPREb…`): название, исполнитель,
/// год, обложка и упорядоченный список треков с номерами.
pub async fn album(client: &reqwest::Client, cookies: &[Cookie], browse_id: &str) -> Result<Album> {
    let data = call(client, "browse", cookies, json!({ "browseId": browse_id })).await?;
    parse_album(&data, browse_id)
}

/// Категории «Настроений и жанров» YouTube Music (FEmusic_moods_and_genres):
/// те же жанры, что видны на главной music.youtube.com. Публичные данные —
/// работают и анонимно, без cookies профиля.
pub async fn moods(client: &reqwest::Client, cookies: &[Cookie]) -> Result<Vec<Mood>> {
    let data = call(
        client,
        "browse",
        cookies,
        json!({ "browseId": "FEmusic_moods_and_genres" }),
    )
    .await?;
    Ok(parse_moods(&data))
}

/// Категории из ответа browse: кнопки «Настроений и жанров».
fn parse_moods(data: &Value) -> Vec<Mood> {
    let mut items = Vec::new();
    collect_key(data, "musicNavigationButtonRenderer", &mut items);
    items
        .iter()
        .filter_map(|item| {
            let title = item.get("buttonText").map(runs_text).filter(|t| !t.is_empty())?;
            let browse_id = item
                .pointer("/navigationEndpoint/browseEndpoint/browseId")
                .and_then(Value::as_str)
                .filter(|id| id.starts_with("FEmusic_"))?
                .to_string();
            Some(Mood { browse_id, title })
        })
        .collect()
}

/// Подборки одной категории жанра: список плейлистов с названиями.
pub async fn mood_playlists(
    client: &reqwest::Client,
    cookies: &[Cookie],
    mood_browse_id: &str,
) -> Result<Vec<MoodPlaylist>> {
    let data = call(client, "browse", cookies, json!({ "browseId": mood_browse_id })).await?;
    Ok(parse_mood_playlists(&data))
}

/// Подборки категории: карточки musicTwoRowItemRenderer с плейлистами
/// (browseId «VL…» или watchPlaylistEndpoint). Дубли отсеиваются.
fn parse_mood_playlists(data: &Value) -> Vec<MoodPlaylist> {
    let mut items = Vec::new();
    collect_key(data, "musicTwoRowItemRenderer", &mut items);
    let mut playlists: Vec<MoodPlaylist> = Vec::new();
    for item in &items {
        let title = item.get("title").map(runs_text).filter(|t| !t.is_empty());
        let thumbnail = item
            .pointer("/thumbnailRenderer/musicThumbnailRenderer/thumbnail/thumbnails")
            .or_else(|| item.pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails"))
            .and_then(Value::as_array)
            .and_then(|thumbs| thumbs.last())
            .and_then(|thumb| thumb.get("url"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        // Подборки приходят как browseId «VL…», альбомы — «MPREb…», радио —
        // «RD…». Жанры собираем только из настоящих плейлистов.
        let playlist_id = item
            .pointer("/navigationEndpoint/watchPlaylistEndpoint/playlistId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                item.pointer("/navigationEndpoint/browseEndpoint/browseId")
                    .and_then(Value::as_str)
                    .and_then(|id| id.strip_prefix("VL"))
                    .map(str::to_string)
            });
        if let (Some(title), Some(playlist_id)) = (title, playlist_id) {
            if !playlists.iter().any(|p| p.playlist_id == playlist_id) {
                playlists.push(MoodPlaylist {
                    playlist_id,
                    title,
                    thumbnail: thumbnail.to_string(),
                });
            }
        }
    }
    playlists
}

/// Треки плейлиста YouTube Music (в том числе жанровой подборки). Возвращает
/// название плейлиста и треки с альбомами и исполнителями.
pub async fn playlist(
    client: &reqwest::Client,
    cookies: &[Cookie],
    playlist_id: &str,
    limit: usize,
) -> Result<(String, Vec<Song>)> {
    let browse_id = if playlist_id.starts_with("VL") {
        playlist_id.to_string()
    } else {
        format!("VL{playlist_id}")
    };
    let data = call(client, "browse", cookies, json!({ "browseId": browse_id })).await?;
    let title = find_key(&data, "musicResponsiveHeaderRenderer")
        .or_else(|| find_key(&data, "musicDetailHeaderRenderer"))
        .and_then(|header| header.get("title"))
        .map(runs_text)
        .unwrap_or_default();
    let songs = parse_songs(&data, limit);
    Ok((title, songs))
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

/// `player` -> `videoDetails`. Длительность приходит строкой секунд, альбом
/// не приходит вовсе — его знает только поиск, поэтому остаётся пустым.
fn parse_song_meta(data: &Value, video_id: &str) -> Result<Song> {
    let status = data
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str);
    if status.is_some_and(|status| status != "OK") {
        let reason = data
            .pointer("/playabilityStatus/reason")
            .and_then(Value::as_str)
            .unwrap_or("video unavailable");
        return Err(anyhow!("YouTube Music: {reason}"));
    }
    let details = data
        .get("videoDetails")
        .ok_or_else(|| anyhow!("YouTube Music: пустой ответ player"))?;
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
        return Err(anyhow!("YouTube Music: у трека нет названия"));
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
        video_id: id.to_string(),
        title,
        artist: details
            .get("author")
            .and_then(Value::as_str)
            .map(clean_channel_name)
            .filter(|author| !author.is_empty())
            .unwrap_or_else(|| super::ARTIST_NAME.to_string()),
        album: String::new(),
        album_id: None,
        duration_secs,
        thumbnail,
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

    let mut artists: Vec<String> = Vec::new();
    let mut album = String::new();
    let mut duration_secs = 0;
    // В byline радио нет ссылок на страницы, поэтому порядок каноничен:
    // «Исполнитель • Альбом • 3:59». У треков без альбома вторым сегментом
    // идёт счётчик просмотров или лайков — его пропускаем.
    for run in item
        .get("longBylineText")
        .map(runs_text)
        .unwrap_or_default()
        .split('•')
    {
        let text = run.trim();
        if text.is_empty() || is_stat_segment(text) {
            continue;
        }
        if let Some(seconds) = parse_duration(text) {
            duration_secs = seconds;
        } else if artists.is_empty() {
            artists.push(text.to_string());
        } else if album.is_empty() {
            album = text.to_string();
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
        video_id,
        title,
        artist: if artists.is_empty() {
            super::ARTIST_NAME.to_string()
        } else {
            artists.join(", ")
        },
        album,
        // В byline радио нет ссылок на страницы альбомов — browseId не достать.
        album_id: None,
        duration_secs,
        thumbnail,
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
        // Строки альбомных страниц и часть карточек поиска прячут videoId в
        // первом столбце (за navigationEndpoint названия).
        .or_else(|| {
            item.pointer(
                "/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId",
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
    let mut album = String::new();
    let mut album_id: Option<String> = None;
    let mut duration_secs = 0;
    for run in &details {
        let text = run.get("text").and_then(Value::as_str).unwrap_or("").trim();
        match page_type(run) {
            Some("MUSIC_PAGE_TYPE_ARTIST") | Some("MUSIC_PAGE_TYPE_USER_CHANNEL") => {
                artists.push(text.to_string())
            }
            Some("MUSIC_PAGE_TYPE_ALBUM") => {
                album = text.to_string();
                // Запоминаем browseId альбома: с ним сервер может подтянуть
                // полную страницу альбома — год, номера треков, обложку.
                album_id = run
                    .pointer("/navigationEndpoint/browseEndpoint/browseId")
                    .and_then(Value::as_str)
                    .filter(|id| id.starts_with("MPREb"))
                    .map(str::to_string);
            }
            _ => {
                if let Some(seconds) = parse_duration(text) {
                    duration_secs = seconds;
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
        video_id,
        title,
        artist: if artists.is_empty() {
            // Загруженные видео и часть карточек отдают канал без ссылки:
            // «Artist - Topic» и «Artist - VEVO» превращаем в имя артиста.
            details
                .first()
                .and_then(|run| run.get("text"))
                .and_then(Value::as_str)
                .map(clean_channel_name)
                .filter(|first| !first.is_empty() && parse_duration(first).is_none())
                .unwrap_or_else(|| super::ARTIST_NAME.to_string())
        } else {
            artists.join(", ")
        },
        album,
        album_id,
        duration_secs,
        thumbnail,
    })
}

/// Полная страница альбома: шапка (название, исполнитель, год, обложка) плюс
/// упорядоченные строки треков с номерами.
fn parse_album(data: &Value, browse_id: &str) -> Result<Album> {
    let Some(header) = find_key(data, "musicDetailHeaderRenderer")
        .or_else(|| find_key(data, "musicResponsiveHeaderRenderer"))
    else {
        return Err(anyhow!("YouTube Music: у альбома нет шапки"));
    };
    let title = header.get("title").map(runs_text).unwrap_or_default();
    if title.is_empty() {
        return Err(anyhow!("YouTube Music: у альбома нет названия"));
    }

    // Подзаголовок: «Исполнитель • 2019 • 11 songs, 45 min». Исполнитель —
    // ссылка на страницу артиста, год узнаём по четырём цифрам.
    let mut artist = String::new();
    let mut year = None;
    if let Some(runs) = header.pointer("/subtitle/runs").and_then(Value::as_array) {
        for run in runs {
            let text = run.get("text").and_then(Value::as_str).unwrap_or("").trim();
            if text.is_empty() || text == "•" {
                continue;
            }
            if page_type(run) == Some("MUSIC_PAGE_TYPE_ARTIST") {
                artist = text.to_string();
            } else if year.is_none() {
                year = parse_year(text);
            }
        }
    }
    if artist.is_empty() {
        artist = super::ARTIST_NAME.to_string();
    }

    let thumbnail = header
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .or_else(|| header.pointer("/thumbnail/thumbnails"))
        .and_then(Value::as_array)
        .and_then(|thumbs| thumbs.last())
        .and_then(|thumb| thumb.get("url"))
        .and_then(Value::as_str)
        .map(upscale_thumbnail)
        .unwrap_or_default();

    let mut rows = Vec::new();
    collect_key(data, "musicPlaylistShelfRenderer", &mut rows);
    if rows.is_empty() {
        collect_key(data, "musicShelfRenderer", &mut rows);
    }
    let mut tracks: Vec<AlbumTrack> = Vec::new();
    for row in &rows {
        let Some(contents) = row.get("contents").and_then(Value::as_array) else {
            continue;
        };
        for item in contents {
            // Содержимое полки — обёрнутые musicResponsiveListItemRenderer;
            // на всякий случай допускаем и уже развёрнутые объекты.
            let inner = item
                .get("musicResponsiveListItemRenderer")
                .unwrap_or(item);
            if let Some(track) = parse_album_row(inner) {
                if !tracks
                    .iter()
                    .any(|existing| existing.video_id == track.video_id)
                {
                    tracks.push(track);
                }
            }
        }
    }
    if tracks.is_empty() {
        return Err(anyhow!("YouTube Music: у альбома нет треков"));
    }

    Ok(Album {
        browse_id: browse_id.to_string(),
        title,
        artist,
        year,
        thumbnail,
        tracks,
    })
}

/// Строка трека на странице альбома: первый столбец — номер и название,
/// второй — длительность (у сборников ещё и исполнитель).
fn parse_album_row(item: &Value) -> Option<AlbumTrack> {
    let video_id = item
        .pointer("/playlistItemData/videoId")
        .or_else(|| {
            item.pointer(
                "/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId",
            )
        })
        .or_else(|| {
            item.pointer(
                "/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId",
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

    // Первый столбец: {"1", "Название"} — или просто название (у некоторых
    // синглов). Отдельный run из одних цифр — это номер трека.
    let runs = column_runs(0);
    let mut track_number: Option<i64> = None;
    let mut title = String::new();
    for (index, run) in runs.iter().enumerate() {
        let text = run
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if index == 0
            && runs.len() > 1
            && track_number.is_none()
            && !text.is_empty()
            && text.len() <= 4
            && text.chars().all(|c| c.is_ascii_digit())
        {
            track_number = text.parse().ok();
            continue;
        }
        title.push_str(text);
    }
    if title.is_empty() {
        return None;
    }

    let mut artist = String::new();
    let mut duration_secs = 0;
    for run in column_runs(1) {
        let text = run
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if page_type(run) == Some("MUSIC_PAGE_TYPE_ARTIST") {
            artist = text.to_string();
        } else if duration_secs == 0 {
            duration_secs = parse_duration(text).unwrap_or(0);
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

    Some(AlbumTrack {
        video_id,
        title,
        track_number,
        artist,
        duration_secs,
    })
}

/// «1979», «2019» — год из подзаголовка альбома.
fn parse_year(text: &str) -> Option<i64> {
    let year = text.trim();
    if year.len() == 4 && year.chars().all(|c| c.is_ascii_digit()) {
        year.parse().ok().filter(|y| (1900..2100).contains(y))
    } else {
        None
    }
}

/// Каналы загрузки маскируются под артистов: «Artist - Topic», «Artist - VEVO»,
/// «Artist - Official». Для метаданных оставляем только имя артиста.
fn clean_channel_name(name: &str) -> String {
    let name = name.trim();
    for suffix in [" - Topic", " – Topic", "- Topic", " - VEVO", " - Official"] {
        if let Some(base) = name.strip_suffix(suffix) {
            return base.trim().to_string();
        }
    }
    name.to_string()
}

fn page_type(run: &Value) -> Option<&str> {
    run.pointer(
        "/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType",
    )
    .and_then(Value::as_str)
}

fn runs_text(value: &Value) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn parses_search_result_item() {
        let data = json!({ "contents": [{ "musicResponsiveListItemRenderer": {
            "playlistItemData": { "videoId": "abc" },
            "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                { "url": "https://lh3.googleusercontent.com/x=w60-h60-l90-rj" } ] } } },
            "flexColumns": [
                column(vec![run("Creep", None)]),
                column(vec![
                    run("Radiohead", Some("MUSIC_PAGE_TYPE_ARTIST")),
                    run(" • ", None),
                    run("Pablo Honey", Some("MUSIC_PAGE_TYPE_ALBUM")),
                    run(" • ", None),
                    run("3:59", None)
                ])
            ]
        }}]});
        let songs = parse_songs(&data, 10);
        assert_eq!(
            songs,
            vec![Song {
                video_id: "abc".into(),
                title: "Creep".into(),
                artist: "Radiohead".into(),
                album: "Pablo Honey".into(),
                album_id: None,
                duration_secs: 239,
                thumbnail: "https://lh3.googleusercontent.com/x=w544-h544-l90-rj".into(),
            }]
        );
    }

    #[test]
    fn search_item_keeps_album_browse_id() {
        let data = json!({ "contents": [{ "musicResponsiveListItemRenderer": {
            "playlistItemData": { "videoId": "abc" },
            "flexColumns": [
                column(vec![run("No Surprises", None)]),
                column(vec![
                    run("Radiohead", Some("MUSIC_PAGE_TYPE_ARTIST")),
                    run(" • ", None),
                    { let mut run = run("OK Computer", Some("MUSIC_PAGE_TYPE_ALBUM"));
                      run["navigationEndpoint"]["browseEndpoint"]["browseId"] = json!("MPREb_album1");
                      run },
                    run(" • ", None),
                    run("3:49", None)
                ])
            ]
        }}]});
        let songs = parse_songs(&data, 10);
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].album_id.as_deref(), Some("MPREb_album1"));
        assert_eq!(songs[0].album, "OK Computer");
        assert_eq!(songs[0].artist, "Radiohead");
        assert_eq!(songs[0].duration_secs, 229);
    }

    #[test]
    fn channel_suffixes_are_stripped_from_author() {
        assert_eq!(clean_channel_name("Radiohead - Topic"), "Radiohead");
        assert_eq!(clean_channel_name("PSY - VEVO"), "PSY");
        assert_eq!(clean_channel_name("French 79 - Official"), "French 79");
        assert_eq!(clean_channel_name("No Suffix"), "No Suffix");
        assert_eq!(clean_channel_name(" - Topic"), "");
    }

    #[test]
    fn parses_player_author_without_topic() {
        let data = json!({
            "playabilityStatus": { "status": "OK" },
            "videoDetails": {
                "videoId": "9bZkp7q19f0",
                "title": "Song",
                "author": "PSY - Topic",
                "lengthSeconds": "253"
            }
        });
        let song = parse_song_meta(&data, "9bZkp7q19f0").unwrap();
        assert_eq!(song.artist, "PSY");
        assert_eq!(song.album_id, None);
    }

    #[test]
    fn parses_album_page_with_header_and_numbered_rows() {
        let header = json!({
            "musicDetailHeaderRenderer": {
                "title": { "runs": [{ "text": "OK Computer" }] },
                "subtitle": { "runs": [
                    { "text": "Radiohead",
                      "navigationEndpoint": { "browseEndpoint": { "browseEndpointContextSupportedConfigs":
                        { "browseEndpointContextMusicConfig": { "pageType": "MUSIC_PAGE_TYPE_ARTIST" } } } } },
                    { "text": " • " },
                    { "text": "1997" },
                    { "text": " • " },
                    { "text": "12 songs, 53 min" }
                ] },
                "thumbnail": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                    { "url": "https://lh3.googleusercontent.com/ok=w60-h60-l90-rj" } ] } } }
            }
        });
        let album_row = |index: &str, title: &str, video: &str, duration: &str| json!({
            "musicResponsiveListItemRenderer": {
                "playlistItemData": { "videoId": video },
                "flexColumns": [
                    column(vec![run(index, None), run(title, None)]),
                    column(vec![run(duration, None)])
                ]
            }
        });
        let data = json!({
            "contents": { "singleColumnBrowseResultsRenderer": { "tabs": [
                { "tabRenderer": { "content": { "sectionListRenderer": { "contents": [
                    header,
                    { "musicPlaylistShelfRenderer": { "contents": [
                        album_row("1", "Airbag", "v1", "4:44"),
                        album_row("2", "Paranoid Android", "v2", "6:23"),
                        // Строка сборника: исполнитель в отдельном run.
                        { "musicResponsiveListItemRenderer": {
                            "playlistItemData": { "videoId": "v3" },
                            "flexColumns": [
                                column(vec![run("3", None), run("Exit Music", None)]),
                                column(vec![
                                    run("Radiohead", Some("MUSIC_PAGE_TYPE_ARTIST")),
                                    run("4:24", None)
                                ])
                            ]
                        } }
                    ] } }
                ] } } } }
            ] } }
        });
        let album = parse_album(&data, "MPREb_test1").unwrap();
        assert_eq!(album.browse_id, "MPREb_test1");
        assert_eq!(album.title, "OK Computer");
        assert_eq!(album.artist, "Radiohead");
        assert_eq!(album.year, Some(1997));
        assert_eq!(
            album.thumbnail,
            "https://lh3.googleusercontent.com/ok=w544-h544-l90-rj"
        );
        assert_eq!(album.tracks.len(), 3);
        assert_eq!(album.tracks[0].track_number, Some(1));
        assert_eq!(album.tracks[0].title, "Airbag");
        assert_eq!(album.tracks[0].duration_secs, 284);
        assert_eq!(album.tracks[2].artist, "Radiohead");
    }

    #[test]
    fn parses_moods_and_mood_playlists() {
        let mood = |title: &str, browse_id: &str| json!({
            "musicNavigationButtonRenderer": {
                "buttonText": { "runs": [{ "text": title }] },
                "navigationEndpoint": { "browseEndpoint": { "browseId": browse_id } }
            }
        });
        let data = json!({ "contents": {
            "singleColumnBrowseResultsRenderer": { "tabs": [ { "tabRenderer": { "content": {
                "sectionListRenderer": { "contents": [
                    { "gridRenderer": { "items": [
                        mood("Рок", "FEmusic_moods_rock"), mood("Джаз", "FEmusic_moods_jazz")
                    ] } }
                ] } } } } ] } }
        });
        let moods = parse_moods(&data);
        assert_eq!(moods.len(), 2);
        assert_eq!(moods[0].title, "Рок");
        assert_eq!(moods[1].browse_id, "FEmusic_moods_jazz");

        let playlist_item = |title: &str, browse_id: &str| json!({
            "musicTwoRowItemRenderer": {
                "title": { "runs": [{ "text": title }] },
                "navigationEndpoint": { "browseEndpoint": { "browseId": browse_id } },
                "thumbnailRenderer": { "musicThumbnailRenderer": { "thumbnail": { "thumbnails": [
                    { "url": "https://lh3.googleusercontent.com/p=w60-h60-l90-rj" } ] } } }
            }
        });
        let data = json!({ "contents": [
            playlist_item("Rock Classics", "VLPL_a1"),
            playlist_item("Rock Rally", "VLPL_a2"),
            playlist_item("Дубль", "VLPL_a1"),
            playlist_item("Album, не плейлист", "MPREb_x")
        ] });
        let playlists = parse_mood_playlists(&data);
        assert_eq!(playlists.len(), 2);
        assert_eq!(playlists[0].playlist_id, "PL_a1");
        assert_eq!(playlists[1].playlist_id, "PL_a2");
        assert_eq!(
            playlists[0].thumbnail,
            "https://lh3.googleusercontent.com/p=w60-h60-l90-rj"
        );
    }

    #[test]
    fn years_parse_only_from_plausible_strings() {
        assert_eq!(parse_year("1997"), Some(1997));
        assert_eq!(parse_year("2019"), Some(2019));
        assert_eq!(parse_year("12 songs"), None);
        assert_eq!(parse_year("85"), None);
    }

    #[test]
    fn album_row_index_ignores_numeric_titles_without_index_run() {
        // Одна run: «99» — это название, а не номер трека.
        let item = json!({
            "musicResponsiveListItemRenderer": {
                "playlistItemData": { "videoId": "v9" },
                "flexColumns": [
                    column(vec![run("99", None)]),
                    column(vec![run("2:22", None)])
                ]
            }
        });
        let track = parse_album_row(&item["musicResponsiveListItemRenderer"]).unwrap();
        assert_eq!(track.title, "99");
        assert_eq!(track.track_number, None);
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
}
