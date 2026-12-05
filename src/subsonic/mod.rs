//! Subsonic API compatibility layer.
//!
//! The handlers read many joined columns as tuples, so clippy's complexity
//! limits are not useful here.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

use axum::{
    body::{to_bytes, Body},
    extract::{Path, Query, RawQuery, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{on, MethodFilter},
    Extension, Json, Router,
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::auth::{self, AuthUser};
use crate::AppState;

const VERSION: &str = "1.16.1";

pub fn routes(state: Arc<RwLock<AppState>>) -> Router<Arc<RwLock<AppState>>> {
    let mut router: Router<Arc<RwLock<AppState>>> = Router::new();

    macro_rules! route {
        ($path:literal, $handler:expr) => {
            router = router
                .route(
                    concat!($path, ".view"),
                    on(
                        MethodFilter::GET
                            .or(MethodFilter::POST)
                            .or(MethodFilter::HEAD),
                        $handler,
                    ),
                )
                .route(
                    $path,
                    on(
                        MethodFilter::GET
                            .or(MethodFilter::POST)
                            .or(MethodFilter::HEAD),
                        $handler,
                    ),
                );
        };
    }

    route!("/ping", ping);
    route!("/getLicense", get_license);
    route!("/getUser", get_user);
    route!("/getMusicFolders", get_music_folders);
    route!("/getIndexes", get_indexes);
    route!("/getArtists", get_artists);
    route!("/getMusicDirectory", get_music_directory);
    route!("/getArtist", get_artist);
    route!("/getArtistInfo", get_artist_info);
    route!("/getArtistInfo2", get_artist_info);
    route!("/getAlbumInfo", get_album_info);
    route!("/getAlbumInfo2", get_album_info);
    route!("/getTopSongs", get_top_songs);
    route!("/getSimilarSongs", get_similar_songs);
    route!("/getSimilarSongs2", get_similar_songs);
    route!("/getAlbum", get_album);
    route!("/getSong", get_song);
    route!("/getAlbumList", get_album_list);
    route!("/getAlbumList2", get_album_list);
    route!("/getRandomSongs", get_random_songs);
    route!("/getStarred2", get_starred);
    route!("/getStarred", get_starred);
    route!("/search2", search3);
    route!("/search3", search3);
    route!("/getGenres", get_genres);
    route!("/getLyrics", get_lyrics);
    route!("/getCoverArt", get_cover_art);
    route!("/stream", stream);
    route!("/download", stream);
    route!("/getPlaylists", get_playlists);
    route!("/getPlaylist", get_playlist);
    route!("/createPlaylist", create_playlist);
    route!("/updatePlaylist", update_playlist);
    route!("/deletePlaylist", delete_playlist);
    route!("/star", star);
    route!("/unstar", unstar);
    route!("/setRating", set_rating);
    route!("/scrobble", scrobble);
    route!("/getScanStatus", get_scan_status);
    route!("/startScan", start_scan);
    route!("/getOpenSubsonicExtensions", open_subsonic_extensions);

    // Common misconfiguration: the client base URL already ends in `/rest`,
    // so requests arrive as `/rest/rest/ping.view`. Strip the duplicate.
    router = router.route(
        "/rest/*path",
        on(
            MethodFilter::GET
                .or(MethodFilter::POST)
                .or(MethodFilter::HEAD),
            strip_rest_prefix,
        ),
    );

    router
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            subsonic_middleware,
        ))
        .with_state(state)
}

/// One middleware for the whole REST surface:
/// 1. turn POST form bodies into query parameters (many clients use POST),
/// 2. authenticate Subsonic credentials or the browser session cookie,
/// 3. render XML for clients that did not ask for JSON.
async fn subsonic_middleware(
    State(state): State<Arc<RwLock<AppState>>>,
    mut request: Request,
    next: Next,
) -> Response {
    let (mut parts, body) = request.into_parts();
    let mut query = parts.uri.query().unwrap_or("").to_string();

    if parts.method == Method::POST {
        let bytes = to_bytes(body, 2 * 1024 * 1024).await.unwrap_or_default();
        let form = String::from_utf8_lossy(&bytes).to_string();
        if !form.trim().is_empty() {
            if !query.is_empty() {
                query.push('&');
            }
            query.push_str(form.trim());
        }
        parts.method = Method::GET;
        let merged = if query.is_empty() {
            parts.uri.path().to_string()
        } else {
            format!("{}?{}", parts.uri.path(), query)
        };
        if let Ok(uri) = merged.parse::<Uri>() {
            parts.uri = uri;
        }
        request = Request::from_parts(parts, Body::empty());
    } else {
        request = Request::from_parts(parts, body);
    }

    let wants_json = query_wants_json(request.uri().query().unwrap_or(""));
    let params: HashMap<String, String> = parse_raw_params(request.uri().query())
        .into_iter()
        .collect();
    let db = state.read().await.db.clone();

    let Some(user) = auth::authenticate_subsonic(&db, &params, request.headers()).await else {
        return auth_failure_response(wants_json);
    };
    request.extensions_mut().insert(user);

    let response = next.run(request).await;
    if wants_json {
        return response;
    }

    let is_json = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.starts_with("application/json"))
        .unwrap_or(false);

    if !is_json {
        return response;
    }

    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = to_bytes(body, 8 * 1024 * 1024).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    let root = value.get("subsonic-response").unwrap_or(&value);
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    write_xml_element(&mut xml, "subsonic-response", root, true);

    parts.headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/xml; charset=utf-8"),
    );
    Response::from_parts(parts, Body::from(xml))
}

async fn strip_rest_prefix(Path(path): Path<String>, RawQuery(raw): RawQuery) -> Response {
    let suffix = raw.map(|query| format!("?{}", query)).unwrap_or_default();
    axum::response::Redirect::temporary(&format!("/rest/{}{}", path, suffix)).into_response()
}

fn query_wants_json(query: &str) -> bool {
    query.split('&').any(|pair| {
        let mut parts = pair.splitn(2, '=');
        let key = parts.next().unwrap_or("");
        let value = parts.next().unwrap_or("");
        (key.eq_ignore_ascii_case("f"))
            && (value.eq_ignore_ascii_case("json") || value.eq_ignore_ascii_case("jsonp"))
    })
}

fn auth_failure_response(json: bool) -> Response {
    if json {
        return Json(json!({
            "subsonic-response": {
                "status": "failed",
                "version": VERSION,
                "error": { "code": 40, "message": "Wrong username or password" }
            }
        }))
        .into_response();
    }

    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <subsonic-response xmlns=\"http://subsonic.org/restapi\" status=\"failed\" version=\"{}\">\
         <error code=\"40\" message=\"Wrong username or password\"/></subsonic-response>",
        VERSION
    );
    (
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        body,
    )
        .into_response()
}

fn write_xml_element(out: &mut String, name: &str, value: &Value, is_root: bool) {
    match value {
        Value::Array(items) => {
            for item in items {
                write_xml_element(out, name, item, false);
            }
        }
        Value::Object(map) => {
            out.push('<');
            out.push_str(name);
            if is_root {
                out.push_str(" xmlns=\"http://subsonic.org/restapi\"");
            }

            let mut children: Vec<(&String, &Value)> = Vec::new();
            let mut text_content: Option<&str> = None;

            for (key, item) in map {
                match item {
                    Value::Null => {}
                    Value::Object(_) | Value::Array(_) => children.push((key, item)),
                    Value::String(text) if key == "value" && name == "lyrics" => {
                        text_content = Some(text)
                    }
                    Value::String(text) => write_xml_attr(out, key, text),
                    Value::Bool(flag) => {
                        write_xml_attr(out, key, if *flag { "true" } else { "false" })
                    }
                    Value::Number(number) => write_xml_attr(out, key, &number.to_string()),
                }
            }

            if let Some(text) = text_content {
                out.push('>');
                write_xml_text(out, text);
                out.push_str("</");
                out.push_str(name);
                out.push('>');
                return;
            }

            if children.is_empty() {
                out.push_str("/>");
                return;
            }

            out.push('>');
            for (key, item) in children {
                write_xml_element(out, key, item, false);
            }
            out.push_str("</");
            out.push_str(name);
            out.push('>');
        }
        Value::String(text) => {
            out.push('<');
            out.push_str(name);
            out.push('>');
            write_xml_text(out, text);
            out.push_str("</");
            out.push_str(name);
            out.push('>');
        }
        Value::Bool(flag) => {
            out.push('<');
            out.push_str(name);
            out.push('>');
            out.push_str(if *flag { "true" } else { "false" });
            out.push_str("</");
            out.push_str(name);
            out.push('>');
        }
        Value::Number(number) => {
            out.push('<');
            out.push_str(name);
            out.push('>');
            out.push_str(&number.to_string());
            out.push_str("</");
            out.push_str(name);
            out.push('>');
        }
        Value::Null => {}
    }
}

fn write_xml_attr(out: &mut String, key: &str, value: &str) {
    out.push(' ');
    out.push_str(key);
    out.push_str("=\"");
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out.push('"');
}

fn write_xml_text(out: &mut String, value: &str) {
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

// ---------------------------------------------------------------------------
// Response helpers
// ---------------------------------------------------------------------------

fn ok(mut extra: Value) -> Json<Value> {
    if let Some(obj) = extra.as_object_mut() {
        obj.insert("status".to_string(), json!("ok"));
        obj.insert("version".to_string(), json!(VERSION));
    }
    Json(json!({ "subsonic-response": extra }))
}

fn fail(code: i32, message: &str) -> Json<Value> {
    Json(json!({
        "subsonic-response": {
            "status": "failed",
            "version": VERSION,
            "error": { "code": code, "message": message }
        }
    }))
}

async fn pool(state: &Arc<RwLock<AppState>>) -> sqlx::SqlitePool {
    state.read().await.db.clone()
}

fn str_param(params: &HashMap<String, String>, key: &str) -> Option<String> {
    params
        .get(key)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn int_param(params: &HashMap<String, String>, key: &str, default: i64) -> i64 {
    params
        .get(key)
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
        .clamp(0, 10_000)
}

fn artist_json(id: &str, name: &str, album_count: i64) -> Value {
    json!({
        "id": id,
        "name": name,
        "albumCount": album_count,
        "coverArt": id
    })
}

fn album_json(
    id: &str,
    name: &str,
    artist: &str,
    artist_id: &str,
    song_count: i64,
    duration: i64,
    year: Option<i64>,
    created: i64,
) -> Value {
    json!({
        "id": id,
        "name": name,
        "artist": artist,
        "artistId": artist_id,
        "coverArt": id,
        "songCount": song_count,
        "duration": duration,
        "year": year,
        "created": chrono::DateTime::from_timestamp(created, 0)
            .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        "playCount": 0,
        "album": name
    })
}

pub(crate) fn song_json(
    id: &str,
    title: &str,
    album: &str,
    album_id: &str,
    artist: &str,
    artist_id: &str,
    track: Option<i64>,
    year: Option<i64>,
    duration: i64,
    bitrate: Option<i64>,
    size: i64,
    suffix: &str,
    content_type: &str,
    path: &str,
    created: i64,
    starred: bool,
) -> Value {
    json!({
        "id": id,
        "parent": album_id,
        "isDir": false,
        "title": title,
        "album": album,
        "albumId": album_id,
        "artist": artist,
        "artistId": artist_id,
        "coverArt": album_id,
        "track": if track == Some(0) { Value::Null } else { json!(track) },
        "year": year,
        "duration": duration,
        "bitRate": bitrate,
        "size": size,
        "suffix": suffix,
        "contentType": content_type,
        "isVideo": false,
        "path": path,
        "type": "music",
        "created": chrono::DateTime::from_timestamp(created, 0)
            .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        "starred": if starred { Some("") } else { None },
    })
}

/// Трек YouTube Music в полной форме Subsonic: с виртуальными albumId /
/// artistId, чтобы клиенты могли открыть альбом и артиста. Метаданные
/// приходят из теневой БД (год/номер/жанр — когда известны).
fn ytm_song_json(meta: &crate::ytm::TrackMeta, starred: bool) -> Value {
    let id = format!("{}{}", crate::ytm::ID_PREFIX, meta.video_id);
    let album_id = crate::ytm::album_id_for(&meta.artist, &meta.album);
    json!({
        "id": id,
        "parent": album_id,
        "isDir": false,
        "title": meta.title,
        "album": meta.album,
        "albumId": album_id,
        "artist": meta.artist,
        "artistId": crate::ytm::ARTIST_ID,
        "coverArt": id,
        "track": meta.track_number,
        "year": meta.year,
        "genre": if meta.genre.is_empty() { Value::Null } else { json!(meta.genre) },
        "duration": meta.duration_ms / 1000,
        "bitRate": Value::Null,
        "size": Value::Null,
        "suffix": "m4a",
        "contentType": "audio/mp4",
        "isVideo": false,
        "path": "",
        "type": "music",
        "source": "ytm",
        "created": chrono::DateTime::from_timestamp(meta.created_at, 0)
            .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        "starred": if starred { Some("") } else { None },
    })
}

// ---------------------------------------------------------------------------
// Basic endpoints
// ---------------------------------------------------------------------------

async fn ping(Query(_params): Query<HashMap<String, String>>) -> Json<Value> {
    ok(json!({}))
}

async fn get_license(Query(_params): Query<HashMap<String, String>>) -> Json<Value> {
    ok(json!({ "license": { "valid": true, "email": "", "licenseExpires": "" } }))
}

async fn get_user(
    Extension(user): Extension<AuthUser>,
    Query(_params): Query<HashMap<String, String>>,
) -> Json<Value> {
    ok(json!({
        "user": {
            "username": user.username,
            "email": "",
            "scrobblingEnabled": true,
            "adminRole": user.is_admin,
            "settingsRole": true,
            "downloadRole": true,
            "uploadRole": false,
            "playlistRole": true,
            "coverArtRole": true,
            "commentRole": false,
            "podcastRole": false,
            "streamRole": true,
            "jukeboxRole": false,
            "shareRole": false
        }
    }))
}

async fn get_music_folders(Query(_params): Query<HashMap<String, String>>) -> Json<Value> {
    ok(json!({
        "musicFolders": {
            "musicFolder": [{ "id": "1", "name": "Music" }]
        }
    }))
}

async fn open_subsonic_extensions(Query(_params): Query<HashMap<String, String>>) -> Json<Value> {
    ok(json!({ "openSubsonicExtensions": [] }))
}

// ---------------------------------------------------------------------------
// Artists
// ---------------------------------------------------------------------------

async fn load_index(
    db: &sqlx::SqlitePool,
    ytm_album_count: i64,
) -> Result<Vec<Value>, Json<Value>> {
    let rows: Vec<(String, String, i64)> = match sqlx::query_as(
        "SELECT artist_id, name, album_count FROM artists ORDER BY name COLLATE NOCASE",
    )
    .fetch_all(db)
    .await
    {
        Ok(rows) => rows,
        Err(e) => {
            tracing::error!("getIndexes: {}", e);
            return Err(fail(0, "Database error"));
        }
    };

    let mut groups: std::collections::BTreeMap<String, Vec<Value>> =
        std::collections::BTreeMap::new();

    for (id, name, album_count) in rows {
        let first = name
            .chars()
            .next()
            .unwrap_or('#')
            .to_uppercase()
            .next()
            .unwrap_or('#');
        let group = if first.is_alphabetic() {
            first.to_string()
        } else {
            "#".to_string()
        };
        groups
            .entry(group)
            .or_default()
            .push(artist_json(&id, &name, album_count));
    }

    // Виртуальный артист «YouTube Music»: под ним — альбомы из теневой БД
    // метаданных. Мобильные клиенты открывают его как обычного артиста.
    if ytm_album_count > 0 {
        groups.entry("Y".to_string()).or_default().push(artist_json(
            crate::ytm::ARTIST_ID,
            crate::ytm::ARTIST_NAME,
            ytm_album_count,
        ));
    }

    Ok(groups
        .into_iter()
        .map(|(name, artists)| json!({ "name": name, "artist": artists }))
        .collect())
}

/// Сколько виртуальных альбомов YouTube Music накопилось в теневой БД.
async fn ytm_album_count(db: &sqlx::SqlitePool) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM (
             SELECT artist, CASE WHEN album = '' THEN 'x' ELSE album END AS a
             FROM ytm_tracks GROUP BY artist, a
         )",
    )
    .fetch_one(db)
    .await
    .unwrap_or(0)
}

async fn get_indexes(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(_params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let db = pool(&state).await;
    let config = state.read().await.config.clone();
    let ytm_count = if config.ytm_enabled {
        ytm_album_count(&db).await
    } else {
        0
    };
    match load_index(&db, ytm_count).await {
        Ok(index) => ok(json!({
            "indexes": { "ignoredArticles": "", "index": index }
        })),
        Err(error) => error,
    }
}

async fn get_artists(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(_params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let db = pool(&state).await;
    let config = state.read().await.config.clone();
    let ytm_count = if config.ytm_enabled {
        ytm_album_count(&db).await
    } else {
        0
    };
    match load_index(&db, ytm_count).await {
        Ok(index) => ok(json!({
            "artists": { "ignoredArticles": "", "index": index }
        })),
        Err(error) => error,
    }
}

async fn get_artist(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(id) = str_param(&params, "id") else {
        return fail(10, "Required parameter id is missing");
    };
    let db = pool(&state).await;

    // Виртуальный артист: альбомы собираются из теневой БД YouTube Music.
    if id == crate::ytm::ARTIST_ID {
        let albums = crate::ytm::albums(&db).await.unwrap_or_default();
        let album_list: Vec<Value> = albums
            .iter()
            .map(|album| {
                album_json(
                    &album.id,
                    &album.album,
                    &album.artist,
                    crate::ytm::ARTIST_ID,
                    album.track_count,
                    album.duration_ms / 1000,
                    None,
                    album.created_at,
                )
            })
            .collect();
        return ok(json!({
            "artist": {
                "id": crate::ytm::ARTIST_ID,
                "name": crate::ytm::ARTIST_NAME,
                "albumCount": album_list.len(),
                "coverArt": crate::ytm::ARTIST_ID,
                "album": album_list
            }
        }));
    }

    let artist: Option<(String, String, i64)> =
        sqlx::query_as("SELECT artist_id, name, album_count FROM artists WHERE artist_id = ?")