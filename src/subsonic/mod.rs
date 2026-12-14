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
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;

use crate::auth::{self, AuthUser};
use crate::AppState;

pub const VERSION: &str = "1.16.1";
pub const SERVER_NAME: &str = "rustream";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const OPENSONIC_VERSION: &str = "1";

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
    route!("/search2", search3_new);
    route!("/search3", search3_new);
    route!("/getGenres", get_genres);
    route!("/getSongsByGenre", get_songs_by_genre);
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

    let mut response = next.run(request).await;
    // Add OpenSubsonic identification headers to all responses
    response.headers_mut().insert(
        header::HeaderName::from_static("x-opensubsonic"),
        HeaderValue::from_static("true"),
    );
    response.headers_mut().insert(
        header::HeaderName::from_static("x-opensubsonic-version"),
        HeaderValue::from_static(OPENSONIC_VERSION),
    );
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
                "type": SERVER_NAME,
                "serverVersion": SERVER_VERSION,
                "openSubsonic": true,
                "error": { "code": 40, "message": "Wrong username or password" }
            }
        }))
        .into_response();
    }

    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <subsonic-response xmlns=\"http://subsonic.org/restapi\" status=\"failed\" version=\"{}\" type=\"{}\" serverVersion=\"{}\" openSubsonic=\"true\">\
         <error code=\"40\" message=\"Wrong username or password\"/></subsonic-response>",
        VERSION, SERVER_NAME, SERVER_VERSION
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
        obj.insert("type".to_string(), json!(SERVER_NAME));
        obj.insert("serverVersion".to_string(), json!(SERVER_VERSION));
        obj.insert("openSubsonic".to_string(), json!(true));
    }
    Json(json!({ "subsonic-response": extra }))
}

fn fail(code: i32, message: &str) -> Json<Value> {
    Json(json!({
        "subsonic-response": {
            "status": "failed",
            "version": VERSION,
            "type": SERVER_NAME,
            "serverVersion": SERVER_VERSION,
            "openSubsonic": true,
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
    let mut album = json!({
        "id": id,
        "name": name,
        "artist": artist,
        "artistId": artist_id,
        "coverArt": id,
        "songCount": song_count,
        "releaseTypes":[crate::ytm::catalog::release("",song_count)],
        "source":if id.starts_with(crate::ytm::ALBUM_PREFIX){"ytm"}else{"local"},
        "duration": duration,
        "created": chrono::DateTime::from_timestamp(created, 0)
            .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        "playCount": 0,
        "album": name
    });
    // Клиенты рисуют «null» рядом с названием, если год неизвестен: лучше
    // опустить ключ совсем, чем отдавать пустое значение.
    if let Some(year) = year {
        album["year"] = json!(year);
    }
    album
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
/// приходят из теневой БД.
fn ytm_song_json(meta: &crate::ytm::TrackMeta, starred: bool) -> Value {
    let id = format!("{}{}", crate::ytm::ID_PREFIX, meta.video_id);
    let album_id = &meta.album_id;
    json!({
        "id": id,
        "parent": album_id,
        "isDir": false,
        "title": meta.title,
        "album": meta.album,
        "albumId": album_id,
        "artist": meta.artist,
        "artistId": meta.artist_id,
        "coverArt": id,
        "track": Value::Null,
        "year": Value::Null,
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
    // Declare only what is actually implemented. OpenSubsonic clients trust
    // this list, and `template` is a placeholder from the spec docs.
    ok(json!({
        "openSubsonicExtensions": [
            { "name": "topSongsByArtistId", "versions": [1] }
        ]
    }))
}

// ---------------------------------------------------------------------------
// Artists
// ---------------------------------------------------------------------------

async fn load_index(
    db: &sqlx::SqlitePool,
    config: &crate::config::Config,
    user: &str,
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

    let mut covers = HashMap::new();
    let mut groups: std::collections::BTreeMap<String, Vec<Value>> =
        std::collections::BTreeMap::new();

    let mut combined: HashMap<_, _> = rows
        .into_iter()
        .map(|r| (crate::ytm::normalize_key(&r.1), r))
        .collect();
    if config.ytm_enabled {
        let remote:Vec<(String,String,i64,bool)>=sqlx::query_as("WITH hits(id) AS (
          SELECT item_id FROM stars WHERE user_id=?1 UNION SELECT track_id FROM plays WHERE user_id=?1
          UNION SELECT item_id FROM ytm_opened WHERE user_id=?1 UNION SELECT 'ytm-'||video_id FROM ytm_liked WHERE user_id=?1
        ), touched(id) AS (
          SELECT id FROM hits UNION SELECT t.catalog_id FROM hits h JOIN ytm_tracks t
          ON t.video_id=CASE WHEN h.id LIKE 'ytm-%' THEN substr(h.id,5) WHEN h.id LIKE 'yt:%' THEN substr(h.id,4) END
        )
        SELECT r.artist_id,r.name,count(a.album_id),r.artist_id IN hits OR coalesce(max(a.album_id IN touched),0)
        FROM ytm_artists r LEFT JOIN ytm_albums a ON a.artist_id=r.artist_id AND a.track_count>0
        WHERE trim(r.name) NOT IN ('','YouTube Music') AND r.artist_id!='ytm' AND r.artist_id NOT LIKE 'ytm-group-%'
        GROUP BY r.artist_id ORDER BY count(a.album_id) DESC,r.artist_id")
        .bind(user).fetch_all(db).await.map_err(|e|{tracing::error!("index: {e}");fail(0,"Database error")})?;
        // Счётчик — тот же `artist_album_count`, что на странице артиста,
        // а не count(a.album_id) с условием track_count>0: иначе список
        // артистов расходится с выдачей getArtist.
        let ids: Vec<String> = remote.iter().map(|r| r.0.clone()).collect();
        let counts = crate::ytm::artist_album_counts(db, &ids)
            .await
            .map_err(|e| {
                tracing::error!("index: {e}");
                fail(0, "Database error")
            })?;
        for (id, name, _, visible) in remote {
            let count = counts.get(&id).copied().unwrap_or(0);
            let key = crate::ytm::normalize_key(&name);
            if let Some(row) = combined.get_mut(&key) {
                if !row.0.starts_with(crate::ytm::ARTIST_PREFIX) {
                    covers.entry(row.0.clone()).or_insert(id);
                }
                row.2 += count;
            } else if visible || config.ytm_visibility == crate::config::Visibility::All {
                combined.insert(key, (id, name, count));
            }
        }
    }
    let mut rows: Vec<_> = combined.into_values().collect();
    rows.sort_by_cached_key(|a| crate::ytm::normalize_key(&a.1));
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
        let mut entry = artist_json(&id, &name, album_count);
        if let Some(cover) = covers.get(&id) {
            entry["coverArt"] = json!(cover);
        }
        groups.entry(group).or_default().push(entry);
    }

    Ok(groups
        .into_iter()
        .map(|(name, artists)| json!({ "name": name, "artist": artists }))
        .collect())
}

async fn opened(db: &sqlx::SqlitePool, user: &str, id: &str) {
    if id.starts_with(crate::ytm::ALBUM_PREFIX) || id.starts_with(crate::ytm::ARTIST_PREFIX) {
        if let Err(e) = sqlx::query("INSERT OR REPLACE INTO ytm_opened VALUES(?,?,unixepoch())")
            .bind(user)
            .bind(id)
            .execute(db)
            .await
        {
            tracing::warn!("catalog interaction: {e}");
        }
    }
}
async fn releases(db: &sqlx::SqlitePool, albums: &mut [Value]) {
    let ids: Vec<_> = albums
        .iter()
        .filter_map(|a| a["id"].as_str())
        .filter(|id| id.starts_with(crate::ytm::ALBUM_PREFIX))
        .collect();
    if ids.is_empty() {
        return;
    }
    let hints:Vec<(String,String)>=sqlx::query_as("SELECT album_id,release_type FROM ytm_albums WHERE album_id IN (SELECT value FROM json_each(?)) AND release_type!=''")
        .bind(json!(ids).to_string()).fetch_all(db).await.unwrap_or_default();
    let hints: HashMap<_, _> = hints.into_iter().collect();
    for a in albums {
        if let Some(hint) = a["id"].as_str().and_then(|id| hints.get(id)) {
            a["releaseTypes"] = json!([crate::ytm::catalog::release(
                hint,
                a["songCount"].as_i64().unwrap_or_default()
            )]);
        }
    }
}

async fn get_indexes(
    Extension(user): Extension<AuthUser>,
    State(state): State<Arc<RwLock<AppState>>>,
    Query(_params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let db = pool(&state).await;
    let config = state.read().await.config.clone();
    match load_index(&db, &config, &user.user_id).await {
        Ok(index) => ok(json!({
            "indexes": { "ignoredArticles": "", "index": index }
        })),
        Err(error) => error,
    }
}

async fn get_artists(
    Extension(user): Extension<AuthUser>,
    State(state): State<Arc<RwLock<AppState>>>,
    Query(_params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let db = pool(&state).await;
    let config = state.read().await.config.clone();
    match load_index(&db, &config, &user.user_id).await {
        Ok(index) => ok(json!({
            "artists": { "ignoredArticles": "", "index": index }
        })),
        Err(error) => error,
    }
}

async fn get_artist(
    Extension(user): Extension<AuthUser>,
    State(state): State<Arc<RwLock<AppState>>>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(id) = str_param(&params, "id") else {
        return fail(10, "Required parameter id is missing");
    };

    let hub = {
        let s = state.read().await;
        s.hub.clone()
    };

    let artist = if id == crate::ytm::ARTIST_ID {
        hub.yt().recent_catalog(&user.user_id).await
    } else {
        hub.artist(&id).await
    };

    let mut artist = match artist {
        Ok(a) => a,
        Err(e) => return fail(70, &e.to_string()),
    };

    let db = &hub.local().db;
    opened(db, &user.user_id, &artist.id).await;
    if hub.yt().config.ytm_enabled
        && artist.id != crate::ytm::ARTIST_ID
        && !artist.id.starts_with(crate::ytm::GROUP_PREFIX)
    {
        let key = crate::ytm::normalize_key(&artist.name);
        if artist.id.starts_with(crate::ytm::ARTIST_PREFIX) {
            let locals: Vec<(String, String)> =
                sqlx::query_as("SELECT artist_id,name FROM artists")
                    .fetch_all(db)
                    .await
                    .unwrap_or_default();
            if let Some((local, _)) = locals
                .into_iter()
                .find(|r| crate::ytm::normalize_key(&r.1) == key)
            {
                if let Ok(other) = hub.artist(&local).await {
                    artist.albums.extend(other.albums);
                }
            }
        } else {
            let ids: Vec<String> =
                sqlx::query_scalar("SELECT artist_id FROM ytm_artists WHERE name_key=?")
                    .bind(key)
                    .fetch_all(db)
                    .await
                    .unwrap_or_default();
            for id in ids {
                if let Ok(other) = hub.artist(&id).await {
                    artist.albums.extend(other.albums);
                    artist.cover_art = other.cover_art;
                    artist.artist_image_url = other.artist_image_url;
                }
            }
        }
    }
    let mut albums: Vec<Value> = artist
        .albums
        .into_iter()
        .map(|a| {
            album_json(
                &a.id,
                &a.name,
                &a.artist,
                &a.artist_id,
                a.track_count,
                a.duration_secs,
                a.year,
                a.created_at,
            )
        })
        .collect();

    releases(db, &mut albums).await;
    if artist.id != crate::ytm::ARTIST_ID {
        albums.sort_by_key(|a| match a["releaseTypes"][0].as_str() {
            Some("album") => 0,
            Some("ep") => 1,
            _ => 2,
        });
    }
    // Одноимённые артисты могли добавить уже учтённые альбомы: каталог
    // догоняет их по имени, страница — повторным hub.artist(). Дедуп по id,
    // чтобы список и счётчик не разъезжались.
    let mut seen = std::collections::HashSet::new();
    albums.retain(|a| seen.insert(a["id"].clone()));
    artist.album_count = if artist.id.starts_with(crate::ytm::ARTIST_PREFIX) {
        // Единый счётчик: совпадает с search3, getArtists и списком выше.
        crate::ytm::artist_album_count(db, &artist.id)
            .await
            .unwrap_or(albums.len() as i64)
    } else {
        albums.len() as i64
    };
    ok(json!({
        "artist": {
            "id": artist.id,
            "name": artist.name,
            "albumCount": artist.album_count,
            "coverArt": artist.cover_art,
            "artistImageUrl": artist.artist_image_url,
            "album": albums
        }
    }))
}

async fn get_artist_info(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(id) = str_param(&params, "id") else {
        return fail(10, "Required parameter id is missing");
    };
    let db = pool(&state).await;
    // Принимаем и старый `ytm-…`, и промежуточный `yt:…`.
    let id = crate::ytm::canonical_id(&id).unwrap_or(id);

    // Виртуальные артисты YouTube Music: описание и аватар из sidecar.
    if id == crate::ytm::ARTIST_ID || id.starts_with(crate::ytm::ARTIST_PREFIX) {
        let ytm = state.read().await.ytm.clone();
        let artist = if id == crate::ytm::ARTIST_ID {
            None
        } else {
            crate::ytm::sync_artist(&ytm, &db, &id).await
        };
        if id != crate::ytm::ARTIST_ID && artist.is_none() {
            return fail(70, "Artist not found");
        }
        let name = artist
            .as_ref()
            .map(|artist| artist.name.clone())
            .unwrap_or_else(|| crate::ytm::ARTIST_NAME.to_string());
        let biography = artist
            .as_ref()
            .map(|artist| artist.description.clone())
            .filter(|description| !description.trim().is_empty())
            .unwrap_or_else(|| format!("{name} — виртуальная дискография YouTube Music."));
        return ok(json!({
            "artistInfo2": {
                "biography": biography,
                "musicBrainzId": "",
                "lastFmUrl": "",
                "smallImageUrl": format!("/rest/getCoverArt.view?id={}&size=300", id),
                "mediumImageUrl": format!("/rest/getCoverArt.view?id={}&size=600", id),
                "largeImageUrl": format!("/rest/getCoverArt.view?id={}", id),
                "similarArtist": []
            }
        }));
    }

    let artist: Option<(String, i64)> =
        sqlx::query_as("SELECT name, album_count FROM artists WHERE artist_id = ?")
            .bind(&id)
            .fetch_optional(&db)
            .await
            .unwrap_or(None);

    let Some((name, album_count)) = artist else {
        return fail(70, "Artist not found");
    };

    ok(json!({
        "artistInfo2": {
            "biography": format!("{} — {} альбом(ов) в локальной библиотеке.", name, album_count),
            "musicBrainzId": "",
            "lastFmUrl": "",
            "smallImageUrl": format!("/rest/getCoverArt.view?id={}", id),
            "mediumImageUrl": format!("/rest/getCoverArt.view?id={}", id),
            "largeImageUrl": format!("/rest/getCoverArt.view?id={}", id),
            "similarArtist": []
        }
    }))
}

async fn get_album_info(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(id) = str_param(&params, "id") else {
        return fail(10, "Required parameter id is missing");
    };
    let db = pool(&state).await;

    // Информация о виртуальном альбоме YouTube Music.
    if id.starts_with(crate::ytm::ALBUM_PREFIX) {
        let ytm = state.read().await.ytm.clone();
        let Some(album) = crate::ytm::sync_album(&ytm, &db, &id).await else {
            return fail(70, "Album not found");
        };
        return ok(json!({
            "albumInfo": {
                "notes": format!(
                    "{} — {} трек(ов) из YouTube Music, поток разрешается вживую.",
                    album.album, album.track_count
                ),
                "musicBrainzId": "",
                "lastFmUrl": "",
                "smallImageUrl": format!("/rest/getCoverArt.view?id={}&size=300", id),
                "mediumImageUrl": format!("/rest/getCoverArt.view?id={}&size=600", id),
                "largeImageUrl": format!("/rest/getCoverArt.view?id={}", id),
                "genre": album.genre,
                "year": album.year
            }
        }));
    }

    let album: Option<(String, Option<String>, Option<i64>, String)> = sqlx::query_as(
        "SELECT a.title, a.genre, a.year, ar.name FROM albums a
         JOIN artists ar ON ar.artist_id = a.artist_id WHERE a.album_id = ?",
    )
    .bind(&id)
    .fetch_optional(&db)
    .await
    .unwrap_or(None);

    let Some((title, genre, year, artist)) = album else {
        return fail(70, "Album not found");
    };

    ok(json!({
        "albumInfo": {
            "notes": format!("{} — {} в локальной библиотеке Rustream.", title, artist),
            "musicBrainzId": "",
            "lastFmUrl": "",
            "smallImageUrl": format!("/rest/getCoverArt.view?id={}&size=300", id),
            "mediumImageUrl": format!("/rest/getCoverArt.view?id={}&size=600", id),
            "largeImageUrl": format!("/rest/getCoverArt.view?id={}", id),
            "genre": genre,
            "year": year
        }
    }))
}

/// Songs by artist, most relevant first (simple local heuristic).
/// Supports both `artist` (name) and `artistId` (Subsonic ID) parameters per OpenSubsonic.
async fn get_top_songs(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let hub = {
        let s = state.read().await;
        s.hub.clone()
    };

    // OpenSubsonic `topSongsByArtistId`: `id` takes precedence over names.
    let artist_name = str_param(&params, "artist");
    let artist_id = str_param(&params, "id").or_else(|| str_param(&params, "artistId"));

    let (artist, _resolved_artist_id) = if let Some(aid) = artist_id {
        // Resolve artist name from ID via Hub
        match hub.artist(&aid).await {
            Ok(a) => (a.name, Some(aid)),
            Err(_) => {
                if let Some(an) = artist_name {
                    (an, None)
                } else {
                    return fail(10, "Required parameter artist or artistId is missing");
                }
            }
        }
    } else if let Some(an) = artist_name {
        (an, None)
    } else {
        return fail(10, "Required parameter artist or artistId is missing");
    };

    let db = pool(&state).await;
    let count = int_param(&params, "count", 50).clamp(1, 500);
    let star_map = starred_ids(&db, &user.user_id, "track").await;

    let rows: Vec<(
        String,
        String,
        i64,
        i64,
        i64,
        Option<i64>,
        Option<i64>,
        String,
        String,
        i64,
        String,
        String,
        String,
        Option<i64>,
        Option<i64>,
        String,
    )> = sqlx::query_as(
        "SELECT t.track_id, t.title, COALESCE(t.track_number,0), t.duration_ms, t.file_size,
                    t.bitrate, t.sample_rate, t.suffix, t.content_type, t.created_at,
                    a.album_id, a.title, ar.name, a.year, a.created_at, ar.artist_id
             FROM tracks t JOIN albums a ON a.album_id = t.album_id
             JOIN artists ar ON ar.artist_id = t.artist_id
             WHERE ar.name = ? COLLATE NOCASE
             ORDER BY a.year DESC, COALESCE(t.track_number,0) LIMIT ?",
    )
    .bind(&artist)
    .bind(count)
    .fetch_all(&db)
    .await
    .unwrap_or_default();

    let songs: Vec<Value> = rows
        .into_iter()
        .map(
            |(
                track_id,
                title,
                track,
                duration,
                size,
                bitrate,
                _sample,
                suffix,
                ctype,
                created,
                album_id,
                album_title,
                artist_name,
                year,
                _ac,
                artist_id,
            )| {
                song_json(
                    &track_id,
                    &title,
                    &album_title,
                    &album_id,
                    &artist_name,
                    &artist_id,
                    Some(track),
                    year,
                    duration / 1000,
                    bitrate,
                    size,
                    &suffix,
                    &ctype,
                    "",
                    created,
                    star_map.contains(&track_id),
                )
            },
        )
        .collect();

    ok(json!({ "topSongs": { "song": songs } }))
}

// ---------------------------------------------------------------------------
// Albums / songs
// ---------------------------------------------------------------------------

async fn get_album(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(id) = str_param(&params, "id") else {
        return fail(10, "Required parameter id is missing");
    };

    let hub = {
        let s = state.read().await;
        s.hub.clone()
    };

    let album = hub.album(&id).await;

    let album = match album {
        Ok(a) => a,
        Err(e) => return fail(70, &e.to_string()),
    };

    let db = &hub.local().db;
    opened(db, &user.user_id, &album.id).await;
    let hint: String = sqlx::query_scalar("SELECT release_type FROM ytm_albums WHERE album_id=?")
        .bind(&album.id)
        .fetch_optional(db)
        .await
        .unwrap_or_default()
        .unwrap_or_default();
    let star_map = {
        let db = hub.local().db.clone();
        starred_ids(&db, &user.user_id, "track").await
    };

    let songs: Vec<Value> = album
        .tracks
        .into_iter()
        .map(|t| {
            let starred = star_map.contains(&t.id);
            song_json(
                &t.id,
                &t.title,
                &t.album,
                &t.album_id,
                &t.artist,
                &t.artist_id,
                t.track_number,
                t.year,
                t.duration_secs,
                t.bitrate,
                t.size.unwrap_or(0),
                &t.suffix,
                &t.content_type,
                "",
                t.created_at,
                starred,
            )
        })
        .collect();

    ok(json!({
        "album": {
            "id": album.id,
            "name": album.name,
            "artist": album.artist,
            "artistId": album.artist_id,
            "coverArt": album.cover_art,
            "songCount": album.track_count,
            "releaseTypes":[crate::ytm::catalog::release(&hint,album.track_count)],
            "source":if album.id.starts_with(crate::ytm::ALBUM_PREFIX){"ytm"}else{"local"},
            "duration": album.duration_secs,
            "year": album.year,
            "created": chrono::DateTime::from_timestamp(album.created_at, 0)
                .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
            "playCount": 0,
            "genre": album.genre,
            "song": songs
        }
    }))
}

async fn get_song(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(id) = str_param(&params, "id") else {
        return fail(10, "Required parameter id is missing");
    };
    // На входе принимаем и старый `yt:<videoId>`, и канонический `ytm-…`;
    // наружу id всегда уходит каноническим.
    let id = crate::ytm::canonical_id(&id).unwrap_or(id);
    let db = pool(&state).await;

    // Трек YouTube Music: метаданные из теневой БД, при необходимости —
    // живой запрос к InnerTube.
    if let Some(video_id) = crate::ytm::video_id(&id) {
        let (config, ytm) = {
            let state = state.read().await;
            (state.config.clone(), state.ytm.clone())
        };
        if !config.ytm_enabled {
            return fail(70, "Song not found");
        }
        return match crate::ytm::ensure_meta(&ytm, &db, &user.user_id, video_id).await {
            Ok(meta) => {
                let starred = starred_ids(&db, &user.user_id, "track").await.contains(&id);
                ok(json!({ "song": ytm_song_json(&meta, starred) }))
            }
            Err(_) => fail(70, "Song not found"),
        };
    }

    let row: Option<(
        String,
        String,
        i64,
        i64,
        i64,
        Option<i64>,
        Option<i64>,
        String,
        String,
        i64,
        String,
        String,
        String,
        Option<i64>,
        Option<i64>,
        String,
    )> = sqlx::query_as(
        "SELECT t.track_id, t.title, COALESCE(t.track_number,0), t.duration_ms, t.file_size,
                    t.bitrate, t.sample_rate, t.suffix, t.content_type, t.created_at,
                    a.album_id, a.title, ar.name, a.year, a.created_at, ar.artist_id
             FROM tracks t JOIN albums a ON a.album_id = t.album_id
             JOIN artists ar ON ar.artist_id = t.artist_id WHERE t.track_id = ?",
    )
    .bind(&id)
    .fetch_optional(&db)
    .await
    .unwrap_or(None);

    let Some((
        track_id,
        title,
        track,
        duration,
        size,
        bitrate,
        _sample,
        suffix,
        ctype,
        created,
        album_id,
        album_title,
        artist,
        year,
        _album_created,
        artist_id,
    )) = row
    else {
        return fail(70, "Song not found");
    };

    let star_map = starred_ids(&db, &user.user_id, "track").await;
    ok(json!({
        "song": song_json(
            &track_id, &title, &album_title, &album_id, &artist, &artist_id,
            Some(track), year, duration / 1000, bitrate, size, &suffix, &ctype, "",
            created, star_map.contains(&track_id)
        )
    }))
}

async fn get_music_directory(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(id) = str_param(&params, "id") else {
        return fail(10, "Required parameter id is missing");
    };
    let db = pool(&state).await;
    // Принимаем и `ytm-…`, и промежуточный `yt:…`.
    let id = crate::ytm::canonical_id(&id).unwrap_or(id);

    // Виртуальный каталог YouTube Music: артист -> альбомы, альбом -> треки.
    if id == crate::ytm::ARTIST_ID {
        let albums = crate::ytm::albums(&db).await.unwrap_or_default();
        let children: Vec<Value> = albums
            .iter()
            .map(|album| {
                let artist_id = if album.artist_id.is_empty() {
                    crate::ytm::ARTIST_ID
                } else {
                    &album.artist_id
                };
                json!({
                    "id": album.id,
                    "parent": crate::ytm::ARTIST_ID,
                    "isDir": true,
                    "title": album.album,
                    "album": album.album,
                    "artist": album.artist,
                    "artistId": artist_id,
                    "track": null,
                    "year": album.year,
                    "duration": album.duration_ms / 1000,
                    "coverArt": album.id,
                    "albumCount": 1,
                    "userRating": 0
                })
            })
            .collect();
        return ok(json!({
            "directory": {
                "id": crate::ytm::ARTIST_ID,
                "parent": "1",
                "name": crate::ytm::ARTIST_NAME,
                "child": children
            }
        }));
    }

    // Страница артиста YouTube Music: его альбомы как обычные каталоги.
    if id.starts_with(crate::ytm::ARTIST_PREFIX) {
        let ytm = state.read().await.ytm.clone();
        let albums = crate::ytm::albums_by_artist(&db, &id)
            .await
            .unwrap_or_default();
        // Без сети артист всё равно открывается по данным теневой БД.
        let name = match crate::ytm::sync_artist(&ytm, &db, &id).await {
            Some(artist) => artist.name,
            None if !albums.is_empty() => albums
                .first()
                .map(|album| album.artist.clone())
                .unwrap_or_else(|| crate::ytm::ARTIST_NAME.to_string()),
            None => return fail(70, "Directory not found"),
        };
        let children: Vec<Value> = albums
            .iter()
            .map(|album| {
                json!({
                    "id": album.id,
                    "parent": id,
                    "isDir": true,
                    "title": album.album,
                    "album": album.album,
                    "artist": album.artist,
                    "artistId": id,
                    "track": null,
                    "year": album.year,
                    "duration": album.duration_ms / 1000,
                    "coverArt": album.id,
                    "albumCount": 1,
                    "userRating": 0
                })
            })
            .collect();
        return ok(json!({
            "directory": {
                "id": id,
                "parent": crate::ytm::ARTIST_ID,
                "name": name,
                "child": children
            }
        }));
    }

    if id.starts_with(crate::ytm::ALBUM_PREFIX) {
        let ytm = state.read().await.ytm.clone();
        // Сначала пробуем обновить из YT Music, затем читаем теневую БД.
        let album = match crate::ytm::sync_album(&ytm, &db, &id).await {
            Some(album) => album,
            None => match crate::ytm::album_by_id(&db, &id).await {
                Some(album) => album,
                None => return fail(70, "Directory not found"),
            },
        };
        let tracks = crate::ytm::album_tracks(&db, &user.user_id, &album)
            .await
            .unwrap_or_default();
        return ok(json!({
            "directory": {
                "id": album.id,
                "parent": crate::ytm::ARTIST_ID,
                "name": album.album,
                "child": tracks
            }
        }));
    }

    if id == "1" {
        let artists: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT artist_id, name, album_count FROM artists ORDER BY name COLLATE NOCASE",
        )
        .fetch_all(&db)
        .await
        .unwrap_or_default();
        let children: Vec<Value> = artists
            .into_iter()
            .map(|(aid, name, count)| {
                json!({
                    "id": aid, "parent": "1", "isDir": true, "title": name,
                    "album": "", "artist": "", "track": null, "year": null,
                    "duration": 0, "coverArt": aid, "albumCount": count, "userRating": 0
                })
            })
            .collect();
        return ok(json!({ "directory": { "id": "1", "name": "Music", "child": children } }));
    }

    let artist: Option<(String, String)> =
        sqlx::query_as("SELECT artist_id, name FROM artists WHERE artist_id = ?")
            .bind(&id)
            .fetch_optional(&db)
            .await
            .unwrap_or(None);
    if let Some((artist_id, name)) = artist {
        let albums: Vec<(String, String, i64, i64, Option<i64>, i64)> = sqlx::query_as(
            "SELECT album_id, title, track_count, duration_ms, year, created_at FROM albums
             WHERE artist_id = ? ORDER BY COALESCE(year,0), title COLLATE NOCASE",
        )
        .bind(&artist_id)
        .fetch_all(&db)
        .await
        .unwrap_or_default();
        let children: Vec<Value> = albums
            .into_iter()
            .map(|(album_id, title, count, duration_ms, year, created)| {
                album_json(
                    &album_id,
                    &title,
                    &name,
                    &artist_id,
                    count,
                    duration_ms / 1000,
                    year,
                    created,
                )
            })
            .collect();
        return ok(json!({
            "directory": { "id": artist_id, "parent": "1", "name": name, "child": children }
        }));
    }

    // Album id: return its songs as directory children.
    let album: Option<(String, String)> =
        sqlx::query_as("SELECT album_id, title FROM albums WHERE album_id = ?")
            .bind(&id)
            .fetch_optional(&db)
            .await
            .unwrap_or(None);

    if let Some((album_id, title)) = album {
        let rows: Vec<(
            String,
            String,
            i64,
            i64,
            i64,
            Option<i64>,
            Option<i64>,
            String,
            String,
            i64,
            String,
            String,
            String,
            Option<i64>,
            Option<i64>,
            String,
        )> = sqlx::query_as(
            "SELECT t.track_id, t.title, COALESCE(t.track_number,0), t.duration_ms, t.file_size,
                        t.bitrate, t.sample_rate, t.suffix, t.content_type, t.created_at,
                        a.album_id, a.title, ar.name, a.year, a.created_at, ar.artist_id
                 FROM tracks t JOIN albums a ON a.album_id = t.album_id
                 JOIN artists ar ON ar.artist_id = t.artist_id
                 WHERE t.album_id = ? ORDER BY COALESCE(t.track_number,0)",
        )
        .bind(&album_id)
        .fetch_all(&db)
        .await
        .unwrap_or_default();

        let star_map = starred_ids(&db, &user.user_id, "track").await;
        let children: Vec<Value> = rows
            .into_iter()
            .map(
                |(
                    track_id,
                    t_title,
                    track,
                    duration,
                    size,
                    bitrate,
                    _sample,
                    suffix,
                    ctype,
                    created,
                    album_id,
                    album_title,
                    artist,
                    year,
                    _ac,
                    artist_id,
                )| {
                    song_json(
                        &track_id,
                        &t_title,
                        &album_title,
                        &album_id,
                        &artist,
                        &artist_id,
                        Some(track),
                        year,
                        duration / 1000,
                        bitrate,
                        size,
                        &suffix,
                        &ctype,
                        "",
                        created,
                        star_map.contains(&track_id),
                    )
                },
            )
            .collect();

        return ok(json!({
            "directory": { "id": album_id, "parent": "1", "name": title, "child": children }
        }));
    }

    fail(70, "Directory not found")
}

async fn get_album_list(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    uri: axum::http::Uri,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let db = pool(&state).await;
    let kind = str_param(&params, "type").unwrap_or_else(|| "alphabeticalByName".to_string());
    let size = int_param(&params, "size", 50).clamp(1, 500);
    let offset = int_param(&params, "offset", 0);
    let genre = str_param(&params, "genre");
    let from_year = params.get("fromYear").and_then(|v| v.parse::<i64>().ok());
    let to_year = params.get("toYear").and_then(|v| v.parse::<i64>().ok());

    // Сопоставляем жанр со всеми вариантами написания: getGenres отдаёт
    // каноническое имя («dubstep»), а в тегах может лежать «Dub Step».
    let genre_variants = genre.as_deref().map(crate::genre::variants);
    let mut where_sql = String::from("1=1");
    if let Some(variants) = &genre_variants {
        where_sql.push_str(&format!(" AND {}", genre_in_clause("a.genre", variants)));
    }
    if let Some(from) = from_year {
        where_sql.push_str(&format!(" AND a.year >= {}", from));
    }
    if let Some(to) = to_year {
        where_sql.push_str(&format!(" AND a.year <= {}", to));
    }

    if kind == "starred" {
        where_sql.push_str(
            " AND a.album_id IN (SELECT item_id FROM stars WHERE item_type = 'album' AND user_id = ?)",
        );
    }

    let order = match kind.as_str() {
        "newest" => "a.created_at DESC",
        "recent" => "a.created_at DESC",
        "random" => "RANDOM()",
        "alphabeticalByArtist" => "ar.name COLLATE NOCASE, a.title COLLATE NOCASE",
        "byYear" => "a.year DESC, a.title COLLATE NOCASE",
        "starred" => "a.created_at DESC",
        _ => "a.title COLLATE NOCASE",
    };

    let sql = format!(
        "SELECT a.album_id, a.title, ar.name, a.artist_id, a.track_count, a.duration_ms,
                a.year, a.created_at
         FROM albums a JOIN artists ar ON ar.artist_id = a.artist_id
         WHERE {} ORDER BY {} LIMIT ? OFFSET ?",
        where_sql, order
    );

    let mut query = sqlx::query_as(&sql);
    if kind == "starred" {
        query = query.bind(&user.user_id);
    }
    let rows: Vec<(String, String, String, String, i64, i64, Option<i64>, i64)> = query
        .bind(size)
        .bind(offset)
        .fetch_all(&db)
        .await
        .unwrap_or_default();

    let mut albums: Vec<Value> = rows
        .into_iter()
        .map(
            |(album_id, title, artist, artist_id, count, duration_ms, year, created)| {
                album_json(
                    &album_id,
                    &title,
                    &artist,
                    &artist_id,
                    count,
                    duration_ms / 1000,
                    year,
                    created,
                )
            },
        )
        .collect();

    // Виртуальные альбомы YouTube Music дописываются на первую страницу
    // списка, чтобы «весь YouTube Music» был виден и в каталоге альбомов.
    // При фильтре по жанру берём только совпавшие альбомы: их жанры живут
    // в ytm_albums и тоже попадают в getGenres.
    let config = state.read().await.config.clone();
    if config.ytm_enabled
        && offset == 0
        && from_year.is_none()
        && to_year.is_none()
        && matches!(kind.as_str(), "alphabeticalByName" | "newest")
    {
        let ytm_albums: Vec<(String, String, String, String, i64, i64, Option<i64>, i64)> =
            match &genre_variants {
                Some(variants) => {
                    let sql = format!(
                        "SELECT album_id, title, artist, artist_id, track_count, duration_ms,
                                year, created_at
                         FROM ytm_albums
                         WHERE track_count > 0 AND trim(title) != '' AND {}
                         ORDER BY title COLLATE NOCASE LIMIT ?",
                        genre_in_clause("genre", variants)
                    );
                    sqlx::query_as(&sql)
                        .bind(size)
                        .fetch_all(&db)
                        .await
                        .unwrap_or_default()
                }
                None => crate::ytm::albums(&db)
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|album| album.track_count > 0 && !album.album.trim().is_empty())
                    .take(size as usize)
                    .map(|album| {
                        (
                            album.id,
                            album.album,
                            album.artist,
                            album.artist_id,
                            album.track_count,
                            album.duration_ms,
                            album.year,
                            album.created_at,
                        )
                    })
                    .collect(),
            };

        for (id, title, artist, artist_id, count, duration_ms, year, created) in ytm_albums {
            albums.push(album_json(
                &id,
                &title,
                &artist,
                &artist_id,
                count,
                duration_ms / 1000,
                year,
                created,
            ));
        }
    }

    releases(&db, &mut albums).await;
    if uri.path().contains("getAlbumList2") {
        ok(json!({ "albumList2": { "album": albums } }))
    } else {
        ok(json!({ "albumList": { "album": albums } }))
    }
}

async fn get_random_songs(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let db = pool(&state).await;
    let size = int_param(&params, "size", 50).clamp(1, 500);
    let star_map = starred_ids(&db, &user.user_id, "track").await;

    let offset = int_param(&params, "offset", 0);

    let rows: Vec<(
        String,
        String,
        i64,
        i64,
        i64,
        Option<i64>,
        Option<i64>,
        String,
        String,
        i64,
        String,
        String,
        String,
        Option<i64>,
        Option<i64>,
        String,
    )> = sqlx::query_as(
        "SELECT t.track_id, t.title, COALESCE(t.track_number,0), t.duration_ms, t.file_size,
                    t.bitrate, t.sample_rate, t.suffix, t.content_type, t.created_at,
                    a.album_id, a.title, ar.name, a.year, a.created_at, ar.artist_id
             FROM tracks t JOIN albums a ON a.album_id = t.album_id
             JOIN artists ar ON ar.artist_id = t.artist_id
             ORDER BY RANDOM() LIMIT ? OFFSET ?",
    )
    .bind(size)
    .bind(offset)
    .fetch_all(&db)
    .await
    .unwrap_or_default();

    let mut songs: Vec<Value> = rows
        .into_iter()
        .map(
            |(
                track_id,
                title,
                track,
                duration,
                size,
                bitrate,
                _sample,
                suffix,
                ctype,
                created,
                album_id,
                album_title,
                artist,
                year,
                _ac,
                artist_id,
            )| {
                song_json(
                    &track_id,
                    &title,
                    &album_title,
                    &album_id,
                    &artist,
                    &artist_id,
                    Some(track),
                    year,
                    duration / 1000,
                    bitrate,
                    size,
                    &suffix,
                    &ctype,
                    "",
                    created,
                    star_map.contains(&track_id),
                )
            },
        )
        .collect();

    // Подмес треков YouTube Music (до трети выборки), дизлайки исключаются.
    let config = state.read().await.config.clone();
    if config.ytm_enabled {
        let disliked: HashSet<String> = sqlx::query_scalar(
            "SELECT item_id FROM dislikes WHERE user_id = ? AND item_type = 'track'",
        )
        .bind(&user.user_id)
        .fetch_all(&db)
        .await
        .unwrap_or_default()
        .into_iter()
        .collect();

        let ytm_size = (size / 3)
            .max(3)
            .min(size.saturating_sub(songs.len() as i64));
        if ytm_size > 0 {
            let ytm: Vec<(String, String, String, String, i64, i64)> = sqlx::query_as(
                "SELECT video_id, title, artist, album, duration_ms, created_at
                 FROM ytm_tracks ORDER BY RANDOM() LIMIT ?",
            )
            .bind(ytm_size * 2)
            .fetch_all(&db)
            .await
            .unwrap_or_default();

            for (video_id, title, artist, album, duration_ms, created) in ytm {
                let id = format!("{}{video_id}", crate::ytm::ID_PREFIX);
                if disliked.contains(&id) || songs.len() >= size as usize {
                    continue;
                }
                songs.push(crate::ytm::track_json(
                    &video_id,
                    &title,
                    &artist,
                    &album,
                    duration_ms,
                    star_map.contains(&id),
                    created,
                    None,
                    None,
                    None,
                ));
            }
        }
    }

    ok(json!({ "randomSongs": { "song": songs } }))
}

/// Похожие песни: если сервер сконфигурирован с ListenBrainz (личный токен
/// пользователя или сервисный токен), сначала пробуем lb-radio по артисту
/// сида с фильтром уже заскроббленного. Нет результата — прежнее поведение:
/// для трека YouTube Music радио InnerTube (`next`, очередь RDAMVM), для
/// локального трека — случайные песни.
async fn get_similar_songs(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    uri: Uri,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(id) = str_param(&params, "id") else {
        return fail(10, "Required parameter id is missing");
    };
    let db = pool(&state).await;
    let (config, ytm) = {
        let state = state.read().await;
        (state.config.clone(), state.ytm.clone())
    };
    let count = int_param(&params, "count", 25).clamp(1, 100) as usize;

    // Один обработчик на оба метода: getSimilarSongs (v1) и getSimilarSongs2
    // ждут разные корневые элементы — определяется по пути запроса.
    let root = if uri.path().contains("getSimilarSongs2") {
        "similarSongs2"
    } else {
        "similarSongs"
    };
    let similar = |songs: Vec<Value>| ok(json!({ (root): { "song": songs } }));

    // Сначала персональная волна: библиотека того же артиста/жанра +
    // ListenBrainz + радио YouTube Music, с дедупом и кулдауном артиста.
    let mixed = crate::live::similar_to(&db, &user.user_id, &id, count, Some(&state)).await;
    if !mixed.is_empty() {
        return similar(mixed);
    }

    // Сид-артист: для трека YouTube — из теневой БД (с live-fallback),
    // для локального трека — из фонотеки.
    let seed_artist: Option<String> = if let Some(video_id) = crate::ytm::video_id(&id) {
        crate::ytm::ensure_meta(&ytm, &db, &user.user_id, video_id)
            .await
            .ok()
            .map(|meta| meta.artist)
    } else {
        sqlx::query_as::<_, (String,)>(
            "SELECT ar.name FROM tracks t JOIN artists ar ON ar.artist_id = t.artist_id
             WHERE t.track_id = ?",
        )
        .bind(&id)
        .fetch_optional(&db)
        .await
        .ok()
        .flatten()
        .map(|(name,)| name)
    };

    if let Some(seed_artist) = seed_artist {
        if let Some(track_ids) =
            crate::lb::similar_by_seed(&state, &db, &user.user_id, &seed_artist, count).await
        {
            let (entries, _duration) = render_track_entries(&db, &user.user_id, &track_ids).await;
            if !entries.is_empty() {
                return similar(entries);
            }
        }
    }

    if let Some(video_id) = crate::ytm::video_id(&id) {
        if config.ytm_enabled {
            let disliked: HashSet<String> = sqlx::query_scalar(
                "SELECT item_id FROM dislikes WHERE user_id = ? AND item_type = 'track'",
            )
            .bind(&user.user_id)
            .fetch_all(&db)
            .await
            .unwrap_or_default()
            .into_iter()
            .collect();

            match crate::ytm::radio(&ytm, &db, &user.user_id, video_id, count * 2).await {
                Ok(tracks) => {
                    let songs: Vec<Value> = tracks
                        .into_iter()
                        .filter(|track| !disliked.contains(track["id"].as_str().unwrap_or("")))
                        .take(count)
                        .collect();
                    return similar(songs);
                }
                Err(error) => {
                    tracing::warn!("YouTube Music radio failed for {video_id}: {error:#}");
                    return fail(70, "Song not found");
                }
            }
        }
        return fail(70, "Song not found");
    }

    // Локальный трек: как раньше — случайная выборка.
    get_random_songs(State(state), Extension(user), Query(params)).await
}

// ---------------------------------------------------------------------------
// Search
// ---------------------------------------------------------------------------

// New unified search using Provider Hub
async fn search3_new(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let query = params.get("query").cloned().unwrap_or_default();
    if query.trim().is_empty() {
        return ok(json!({
            "searchResult3": { "artist": [], "album": [], "song": [] },
            "searchResult2": { "artist": [], "album": [], "song": [] }
        }));
    }

    let song_count = int_param(&params, "songCount", 40).clamp(1, 200) as usize;
    let album_count = int_param(&params, "albumCount", 20).clamp(1, 100) as usize;
    let artist_count = int_param(&params, "artistCount", 20).clamp(1, 100) as usize;

    let hub = {
        let s = state.read().await;
        s.hub.clone()
    };

    // Один запрос к провайдерам на все три вида: лимиты применяются к
    // каждой коллекции отдельно, как просит клиент.
    let fetch_limit = song_count.max(album_count).max(artist_count);
    let search_result = hub.search(&query, fetch_limit).await;

    let search_result = match search_result {
        Ok(r) => r,
        Err(e) => return fail(70, &e.to_string()),
    };

    // Convert provider types to Subsonic JSON format
    let star_map = {
        let db = hub.local().db.clone();
        starred_ids(&db, &user.user_id, "track").await
    };

    let mut seen = HashSet::new();
    let artists: Vec<Value> = search_result
        .artists
        .into_iter()
        .filter(|a| {
            a.name != crate::ytm::ARTIST_NAME && seen.insert(crate::ytm::normalize_key(&a.name))
        })
        .take(artist_count)
        .map(|a| artist_json(&a.id, &a.name, a.album_count))
        .collect();

    let mut albums: Vec<Value> = search_result
        .albums
        .into_iter()
        .take(album_count)
        .map(|a| {
            album_json(
                &a.id,
                &a.name,
                &a.artist,
                &a.artist_id,
                a.track_count,
                a.duration_secs,
                a.year,
                a.created_at,
            )
        })
        .collect();

    releases(&hub.local().db, &mut albums).await;
    let tracks: Vec<Value> = search_result
        .tracks
        .into_iter()
        .take(song_count)
        .map(|t| {
            let starred = star_map.contains(&t.id);
            song_json(
                &t.id,
                &t.title,
                &t.album,
                &t.album_id,
                &t.artist,
                &t.artist_id,
                t.track_number,
                t.year,
                t.duration_secs,
                t.bitrate,
                t.size.unwrap_or(0),
                &t.suffix,
                &t.content_type,
                "",
                t.created_at,
                starred,
            )
        })
        .collect();

    let result = json!({
        "artist": artists,
        "album": albums,
        "song": tracks
    });

    ok(json!({ "searchResult3": result, "searchResult2": result }))
}

// ---------------------------------------------------------------------------
// Cover art / streaming
// ---------------------------------------------------------------------------

async fn get_cover_art(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(params): Query<HashMap<String, String>>,
    Extension(user): Extension<AuthUser>,
    headers: HeaderMap,
) -> Response {
    let Some(id) = str_param(&params, "id") else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let requested_size = int_param(&params, "size", 600).clamp(64, 1600) as u32;

    if let Some(video_id) = crate::ytm::video_id(&id) {
        let (db, ytm, config) = {
            let state = state.read().await;
            (state.db.clone(), state.ytm.clone(), state.config.clone())
        };
        return crate::ytm::serve_cover(
            &ytm,
            &config,
            &db,
            &user.user_id,
            video_id,
            requested_size,
        )
        .await;
    }
    // Виртуальный альбом YouTube Music: обложка любого его трека.
    if id.starts_with(crate::ytm::ALBUM_PREFIX) {
        let (db, ytm, config) = {
            let state = state.read().await;
            (state.db.clone(), state.ytm.clone(), state.config.clone())
        };
        return crate::ytm::serve_album_cover(
            &ytm,
            &config,
            &db,
            &user.user_id,
            &id,
            requested_size,
        )
        .await;
    }
    // Виртуальный артист YouTube Music: обложка его первого альбома.
    if id == crate::ytm::ARTIST_ID || id.starts_with(crate::ytm::ARTIST_PREFIX) {
        let (db, ytm, config) = {
            let state = state.read().await;
            (state.db.clone(), state.ytm.clone(), state.config.clone())
        };
        if let Some(a) = crate::ytm::artist_by_id(&db, &id).await {
            if !a.thumbnail.is_empty() {
                let response =
                    crate::ytm::serve_cover_url(&ytm, &config, &a.thumbnail, requested_size).await;
                if response.status().is_success() {
                    return response;
                }
            }
        }
        let albums = if id == crate::ytm::ARTIST_ID {
            crate::ytm::albums(&db).await.unwrap_or_default()
        } else {
            crate::ytm::albums_by_artist(&db, &id)
                .await
                .unwrap_or_default()
        };
        let Some(album) = albums.first() else {
            return StatusCode::NOT_FOUND.into_response();
        };
        return crate::ytm::serve_album_cover(
            &ytm,
            &config,
            &db,
            &user.user_id,
            &album.id,
            requested_size,
        )
        .await;
    }
    let db = pool(&state).await;

    let mut cover: Option<String> = None;

    // Album id?
    if let Ok(Some((Some(path),))) =
        sqlx::query_as::<_, (Option<String>,)>("SELECT cover_path FROM albums WHERE album_id = ?")
            .bind(&id)
            .fetch_optional(&db)
            .await
    {
        cover = Some(path);
    }

    // Track id?
    if cover.is_none() {
        if let Ok(Some((album_id,))) =
            sqlx::query_as::<_, (String,)>("SELECT album_id FROM tracks WHERE track_id = ?")
                .bind(&id)
                .fetch_optional(&db)
                .await
        {
            if let Ok(Some((Some(path),))) = sqlx::query_as::<_, (Option<String>,)>(
                "SELECT cover_path FROM albums WHERE album_id = ?",
            )
            .bind(album_id)
            .fetch_optional(&db)
            .await
            {
                cover = Some(path);
            }
        }
    }

    // Playlist id? Use the first track's cover.
    if cover.is_none() {
        if let Ok(Some((Some(path),))) = sqlx::query_as::<_, (Option<String>,)>(
            "SELECT a.cover_path FROM playlist_tracks pt
             JOIN tracks t ON t.track_id = pt.track_id
             JOIN albums a ON a.album_id = t.album_id
             WHERE pt.playlist_id = ? AND a.cover_path IS NOT NULL
             ORDER BY pt.position LIMIT 1",
        )
        .bind(&id)
        .fetch_optional(&db)
        .await
        {
            cover = Some(path);
        }
    }

    // Artist id?
    if cover.is_none() {
        if let Ok(Some((Some(path),))) = sqlx::query_as::<_, (Option<String>,)>(
            "SELECT cover_path FROM albums
             WHERE artist_id = ? AND cover_path IS NOT NULL
             ORDER BY COALESCE(year, 0) DESC LIMIT 1",
        )
        .bind(&id)
        .fetch_optional(&db)
        .await
        {
            cover = Some(path);
        }
    }

    let Some(path) = cover else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let key = cover_cache_key(&path, requested_size).await;
    if let Some((data, mime)) = cached_cover(&key) {
        return cover_response(data, &mime, &key, &headers);
    }

    let (data, mime) = if let Some(embedded_path) = path.strip_prefix("embed:") {
        match crate::scanner::tags::embedded_cover(std::path::Path::new(embedded_path)) {
            Some(pair) => pair,
            None => return StatusCode::NOT_FOUND.into_response(),
        }
    } else {
        match tokio::fs::read(&path).await {
            Ok(data) => (data, mime_for_path(&path).to_string()),
            Err(_) => return StatusCode::NOT_FOUND.into_response(),
        }
    };

    let (data, mime) = match resize_cover(data.clone(), &mime, requested_size) {
        Some(resized) => resized,
        None => (data, mime),
    };

    store_cover(key.clone(), data.clone(), mime.clone());
    cover_response(data, &mime, &key, &headers)
}

/// Готовые обложки в памяти: декодирование и ресайз — самая дорогая часть
/// getCoverArt, а клиенты просят один и тот же размер десятки раз подряд.
struct CoverCache {
    entries: HashMap<String, (Vec<u8>, String, Instant)>,
    bytes: usize,
}

const COVER_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;

static COVER_CACHE: std::sync::OnceLock<std::sync::Mutex<CoverCache>> = std::sync::OnceLock::new();

fn cover_cache() -> &'static std::sync::Mutex<CoverCache> {
    COVER_CACHE.get_or_init(|| {
        std::sync::Mutex::new(CoverCache {
            entries: HashMap::new(),
            bytes: 0,
        })
    })
}

async fn cover_cache_key(path: &str, size: u32) -> String {
    let meta = tokio::fs::metadata(path).await.ok();
    let mtime = meta
        .as_ref()
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let len = meta.as_ref().map(std::fs::Metadata::len).unwrap_or(0);
    format!("{path}|{size}|{mtime}|{len}")
}

fn cached_cover(key: &str) -> Option<(Vec<u8>, String)> {
    let cache = cover_cache().lock().ok()?;
    let (data, mime, _) = cache.entries.get(key)?;
    Some((data.clone(), mime.clone()))
}

fn store_cover(key: String, data: Vec<u8>, mime: String) {
    let Ok(mut cache) = cover_cache().lock() else {
        return;
    };
    if let Some((old, _, _)) = cache.entries.remove(&key) {
        cache.bytes = cache.bytes.saturating_sub(old.len());
    }
    while cache.bytes + data.len() > COVER_CACHE_MAX_BYTES && !cache.entries.is_empty() {
        let Some(oldest) = cache
            .entries
            .iter()
            .min_by_key(|(_, (_, _, at))| *at)
            .map(|(key, _)| key.clone())
        else {
            break;
        };
        if let Some((old, _, _)) = cache.entries.remove(&oldest) {
            cache.bytes = cache.bytes.saturating_sub(old.len());
        }
    }
    cache.bytes += data.len();
    cache.entries.insert(key, (data, mime, Instant::now()));
}

fn cover_response(data: Vec<u8>, mime: &str, key: &str, headers: &HeaderMap) -> Response {
    let mut hasher = Sha1::new();
    hasher.update(key.as_bytes());
    let etag = format!("\"{}\"", hex::encode(&hasher.finalize()[..12]));
    if headers
        .get(header::IF_NONE_MATCH)
        .and_then(|value| value.to_str().ok())
        == Some(etag.as_str())
    {
        return Response::builder()
            .status(StatusCode::NOT_MODIFIED)
            .header(header::ETAG, &etag)
            .header(header::CACHE_CONTROL, "public, max-age=86400")
            .body(Body::empty())
            .unwrap();
    }
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "public, max-age=86400")
        .header(header::ETAG, etag)
        .body(Body::from(data))
        .unwrap()
}

/// Downscale cover art so a library grid does not download full-size scans.
pub(crate) fn resize_cover(data: Vec<u8>, mime: &str, size: u32) -> Option<(Vec<u8>, String)> {
    let image = image::load_from_memory(&data).ok()?;
    if image.width() <= size && image.height() <= size {
        return None;
    }

    let thumb = image.thumbnail(size, size);
    let mut output = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut output);
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 84);
    encoder.encode_image(&thumb).ok()?;

    let _ = mime;
    Some((output, "image/jpeg".to_string()))
}

fn mime_for_path(path: &str) -> &'static str {
    match std::path::Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
        .as_str()
    {
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => "image/jpeg",
    }
}

async fn stream(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(params): Query<HashMap<String, String>>,
    Extension(user): Extension<AuthUser>,
    headers: HeaderMap,
) -> Response {
    let Some(id) = str_param(&params, "id") else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    let hub = {
        let s = state.read().await;
        s.hub.clone()
    };

    let response = hub.stream(&id, &user.user_id, &headers).await;

    match response {
        Ok(resp) => resp,
        Err(e) => e.into_response(),
    }
}

// ---------------------------------------------------------------------------
// Lyrics
// ---------------------------------------------------------------------------

async fn get_lyrics(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let db = pool(&state).await;
    let artist = params.get("artist").cloned().unwrap_or_default();
    let title = params.get("title").cloned().unwrap_or_default();

    let row: Option<(String, String, String, String, i64)> = sqlx::query_as(
        "SELECT t.track_id, t.file_path, t.title, ar.name, t.duration_ms
         FROM tracks t JOIN artists ar ON ar.artist_id = t.artist_id
         WHERE t.title = ? COLLATE NOCASE
           AND (? = '' OR ar.name = ? COLLATE NOCASE)
         LIMIT 1",
    )
    .bind(&title)
    .bind(&artist)
    .bind(&artist)
    .fetch_optional(&db)
    .await
    .unwrap_or(None);

    let Some((track_id, file_path, track_title, track_artist, duration_ms)) = row else {
        return fail(70, "Lyrics not found");
    };

    let online = state.read().await.config.online_lyrics;
    match crate::lyrics::resolve(
        &db,
        &track_id,
        std::path::Path::new(&file_path),
        &track_artist,
        &track_title,
        duration_ms / 1000,
        online,
    )
    .await
    {
        Some(lyrics) => ok(json!({
            "lyrics": { "artist": track_artist, "title": track_title, "value": lyrics.plain }
        })),
        None => fail(70, "Lyrics not found"),
    }
}

async fn get_genres(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(_params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let db = pool(&state).await;
    let rows: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT COALESCE(NULLIF(genre, ''), 'Unknown') AS g, COUNT(*), SUM(track_count)
         FROM albums GROUP BY g ORDER BY g COLLATE NOCASE",
    )
    .fetch_all(&db)
    .await
    .unwrap_or_default();

    // Жанры YouTube Music приходят из sidecar (MusicBrainz) и живут в
    // ytm_albums; клиенты видят один общий список жанров для обеих библиотек.
    let ytm_rows: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT COALESCE(NULLIF(genre, ''), 'Unknown') AS g, COUNT(*), SUM(track_count)
         FROM ytm_albums GROUP BY g",
    )
    .fetch_all(&db)
    .await
    .unwrap_or_default();

    let mut merged: HashMap<String, (i64, i64)> = HashMap::new();
    for (name, album_count, song_count) in rows.into_iter().chain(ytm_rows) {
        let normalized = crate::genre::normalize(&name);
        let entry = merged.entry(normalized).or_insert((0, 0));
        entry.0 += album_count;
        entry.1 += song_count;
    }
    let mut genres: Vec<(String, i64, i64)> = merged
        .into_iter()
        .map(|(name, (albums, songs))| (name, albums, songs))
        .collect();
    genres.sort_by_key(|genre| genre.0.to_lowercase());

    let genres: Vec<Value> = genres
        .into_iter()
        .map(|(name, album_count, song_count)| {
            json!({ "value": name, "songCount": song_count, "albumCount": album_count })
        })
        .collect();

    ok(json!({ "genres": { "genre": genres } }))
}

/// Standard Subsonic `getSongsByGenre`: tracks whose album genre matches.
/// Albums carry the genre (the `tracks` table has no genre column), and YT
/// Music tracks keep theirs in `ytm_tracks`.
async fn get_songs_by_genre(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(genre) = str_param(&params, "genre") else {
        return fail(10, "Required parameter genre is missing");
    };
    let db = pool(&state).await;
    let count = int_param(&params, "count", 50).clamp(1, 500);
    let offset = int_param(&params, "offset", 0);
    let variants = crate::genre::variants(&genre);
    let star_map = starred_ids(&db, &user.user_id, "track").await;

    let sql = format!(
        "SELECT t.track_id, t.title, COALESCE(t.track_number,0), t.duration_ms, t.file_size,
                t.bitrate, t.sample_rate, t.suffix, t.content_type, t.created_at,
                a.album_id, a.title, ar.name, a.year, a.created_at, ar.artist_id
         FROM tracks t JOIN albums a ON a.album_id = t.album_id
         JOIN artists ar ON ar.artist_id = t.artist_id
         WHERE {}
         ORDER BY ar.name COLLATE NOCASE, a.year, COALESCE(t.track_number,0)
         LIMIT ? OFFSET ?",
        genre_in_clause("a.genre", &variants)
    );

    let rows: Vec<(
        String,
        String,
        i64,
        i64,
        i64,
        Option<i64>,
        Option<i64>,
        String,
        String,
        i64,
        String,
        String,
        String,
        Option<i64>,
        Option<i64>,
        String,
    )> = sqlx::query_as(&sql)
        .bind(count)
        .bind(offset)
        .fetch_all(&db)
        .await
        .unwrap_or_default();

    let mut songs: Vec<Value> = rows
        .into_iter()
        .map(
            |(
                track_id,
                title,
                track,
                duration,
                size,
                bitrate,
                _sample,
                suffix,
                ctype,
                created,
                album_id,
                album_title,
                artist,
                year,
                _album_created,
                artist_id,
            )| {
                song_json(
                    &track_id,
                    &title,
                    &album_title,
                    &album_id,
                    &artist,
                    &artist_id,
                    Some(track),
                    year,
                    duration / 1000,
                    bitrate,
                    size,
                    &suffix,
                    &ctype,
                    "",
                    created,
                    star_map.contains(&track_id),
                )
            },
        )
        .collect();

    let config = state.read().await.config.clone();
    if config.ytm_enabled {
        let ytm_sql = format!(
            "SELECT video_id, title, artist, album, duration_ms, created_at
             FROM ytm_tracks WHERE {}
             ORDER BY artist COLLATE NOCASE, title COLLATE NOCASE LIMIT ?",
            genre_in_clause("genre", &variants)
        );
        let ytm_rows: Vec<(String, String, String, String, i64, i64)> = sqlx::query_as(&ytm_sql)
            .bind(count)
            .fetch_all(&db)
            .await
            .unwrap_or_default();

        for (video_id, title, artist, album, duration_ms, created) in ytm_rows {
            let id = format!("{}{video_id}", crate::ytm::ID_PREFIX);
            songs.push(crate::ytm::track_json(
                &video_id,
                &title,
                &artist,
                &album,
                duration_ms,
                star_map.contains(&id),
                created,
                None,
                None,
                None,
            ));
        }
    }

    ok(json!({ "songsByGenre": { "song": songs } }))
}

// ---------------------------------------------------------------------------
// Playlists
// ---------------------------------------------------------------------------

async fn get_playlists(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(_params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let db = pool(&state).await;
    let rows: Vec<(String, String, String, Option<String>, i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT p.playlist_id, p.name, p.owner, p.comment, p.created_at, p.changed_at,
                COUNT(pt.track_id),
                COALESCE(SUM(t.duration_ms), 0)
         FROM playlists p
         LEFT JOIN playlist_tracks pt ON pt.playlist_id = p.playlist_id
         LEFT JOIN tracks t ON t.track_id = pt.track_id
         WHERE p.user_id = ?
         GROUP BY p.playlist_id ORDER BY p.created_at DESC",
    )
    .bind(&user.user_id)
    .fetch_all(&db)
    .await
    .unwrap_or_default();

    // Треки YouTube в плейлисте не имеют строки в `tracks`, поэтому их
    // длительность добираем из теневой БД отдельным запросом.
    let ytm_durations: HashMap<String, i64> = sqlx::query_as(
        "SELECT pt.playlist_id, COALESCE(SUM(t.duration_ms), 0)
         FROM playlist_tracks pt
         JOIN ytm_tracks t ON 'ytm-' || t.video_id = pt.track_id
         GROUP BY pt.playlist_id",
    )
    .fetch_all(&db)
    .await
    .unwrap_or_default()
    .into_iter()
    .collect();

    let playlists: Vec<Value> = rows
        .into_iter()
        .map(
            |(id, name, owner, comment, created, changed, count, duration_ms)| {
                json!({
                    "id": id,
                    "name": name,
                    "owner": owner,
                    "comment": comment,
                    "public": true,
                    "songCount": count,
                    "duration": (duration_ms + ytm_durations.get(&id).copied().unwrap_or(0)) / 1000,
                    "created": iso(created),
                    "changed": iso(changed),
                    "coverArt": id
                })
            },
        )
        .collect();

    let mut playlists = playlists;

    // Виртуальные плейлисты рекомендаций ListenBrainz: каждый пользователь
    // видит только свои (Daily Jams / Weekly Jams / Weekly Exploration /
    // Непрослушанный микс / локальное радио по вкусу).
    let lb_rows: Vec<(String, String, Option<String>, i64)> = sqlx::query_as(
        "SELECT id, name, comment, updated_at FROM lb_playlists
         WHERE user_id = ? ORDER BY updated_at DESC",
    )
    .bind(&user.user_id)
    .fetch_all(&db)
    .await
    .unwrap_or_default();
    if !lb_rows.is_empty() {
        let stats: HashMap<String, (i64, i64)> = sqlx::query_as::<_, (String, i64, i64)>(
            "SELECT pt.playlist_id, COUNT(*),
                    COALESCE(SUM(COALESCE(t.duration_ms, y.duration_ms, 0)), 0)
             FROM lb_playlist_tracks pt
             LEFT JOIN tracks t ON t.track_id = pt.track_id
             LEFT JOIN ytm_tracks y ON 'ytm-' || y.video_id = pt.track_id
             GROUP BY pt.playlist_id",
        )
        .fetch_all(&db)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|(id, count, duration_ms)| (id, (count, duration_ms)))
        .collect();
        let covers: HashMap<String, String> = sqlx::query_as(
            "SELECT playlist_id, track_id FROM lb_playlist_tracks WHERE position = 0",
        )
        .fetch_all(&db)
        .await
        .unwrap_or_default()
        .into_iter()
        .collect();
        for (id, name, comment, updated) in lb_rows {
            let Some((count, duration_ms)) = stats.get(&id).copied() else {
                continue;
            };
            if count == 0 {
                // Пустая подборка — LB ещё не сгенерировал/не зарезолвился.
                continue;
            }
            playlists.push(json!({
                "id": id,
                "name": name,
                "owner": user.username,
                "comment": comment,
                "public": false,
                "songCount": count,
                "duration": duration_ms / 1000,
                "created": iso(updated),
                "changed": iso(updated),
                "coverArt": covers.get(&id).cloned().unwrap_or(id.clone())
            }));
        }
    }

    // Подборки протухли — обновляем тихо в фоне, getPlaylists не ждёт.
    crate::lb::refresh_in_background(state.clone(), &user.user_id, 30 * 60).await;

    ok(json!({ "playlists": { "playlist": playlists } }))
}

async fn get_playlist(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(id) = str_param(&params, "id").or_else(|| str_param(&params, "playlistId")) else {
        return fail(10, "Required parameter id is missing");
    };
    let db = pool(&state).await;

    // Виртуальные плейлисты рекомендаций ListenBrainz — только для чтения.
    if id.starts_with("lb-") {
        return lb_playlist_response(&db, &user, &id).await;
    }

    let playlist: Option<(String, String, String, Option<String>, Option<String>, i64, i64)> = sqlx::query_as(
        "SELECT playlist_id, name, owner, comment, user_id, created_at, changed_at FROM playlists WHERE playlist_id = ?",
    )
    .bind(&id)
    .fetch_optional(&db)
    .await
    .unwrap_or(None);

    let Some((playlist_id, name, owner, comment, playlist_user_id, created, changed)) = playlist
    else {
        return fail(70, "Playlist not found");
    };
    if playlist_user_id.as_deref() != Some(user.user_id.as_str()) && !user.is_admin {
        return fail(50, "Playlist belongs to another user");
    }

    // Плоский список позиций: одна запись может быть локальным треком или
    // треком YouTube Music — оба рендерим в общей очереди плейлиста.
    let ids: Vec<String> = sqlx::query_as(
        "SELECT track_id FROM playlist_tracks WHERE playlist_id = ? ORDER BY position",
    )
    .bind(&playlist_id)
    .fetch_all(&db)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|(id,)| id)
    .collect();

    let (entries, duration) = render_track_entries(&db, &user.user_id, &ids).await;

    ok(json!({
        "playlist": {
            "id": playlist_id,
            "name": name,
            "owner": owner,
            "comment": comment,
            "public": true,
            "songCount": entries.len(),
            "duration": duration / 1000,
            "created": iso(created),
            "changed": iso(changed),
            "coverArt": playlist_id,
            "entry": entries
        }
    }))
}

// ---------------------------------------------------------------------------
// Плейлисты ListenBrainz (виртуальные, только для чтения)
// ---------------------------------------------------------------------------

/// Один трек плейлиста в субсоник-форме (локальный или YouTube Music).
/// Возвращает (json, длительность в мс).
async fn track_entry(db: &sqlx::SqlitePool, track_id: &str, starred: bool) -> Option<(Value, i64)> {
    if let Some(video_id) = crate::ytm::video_id(track_id) {
        let meta = crate::ytm::track_meta(db, video_id).await?;
        return Some((ytm_song_json(&meta, starred), meta.duration_ms));
    }
    let row: Option<(
        String,
        String,
        i64,
        i64,
        i64,
        Option<i64>,
        Option<i64>,
        String,
        String,
        i64,
        String,
        String,
        String,
        Option<i64>,
        Option<i64>,
        String,
    )> = sqlx::query_as(
        "SELECT t.track_id, t.title, COALESCE(t.track_number,0), t.duration_ms, t.file_size,
                t.bitrate, t.sample_rate, t.suffix, t.content_type, t.created_at,
                a.album_id, a.title, ar.name, a.year, a.created_at, ar.artist_id
         FROM tracks t JOIN albums a ON a.album_id = t.album_id
         JOIN artists ar ON ar.artist_id = t.artist_id WHERE t.track_id = ?",
    )
    .bind(track_id)
    .fetch_optional(db)
    .await
    .unwrap_or(None);
    let (
        track_id,
        title,
        track,
        track_duration,
        size,
        bitrate,
        _sample,
        suffix,
        ctype,
        created,
        album_id,
        album_title,
        artist,
        year,
        _ac,
        artist_id,
    ) = row?;
    Some((
        song_json(
            &track_id,
            &title,
            &album_title,
            &album_id,
            &artist,
            &artist_id,
            Some(track),
            year,
            track_duration / 1000,
            bitrate,
            size,
            &suffix,
            &ctype,
            "",
            created,
            starred,
        ),
        track_duration,
    ))
}

/// Список треков в субсоник-форме: используется плейлистами и радио.
async fn render_track_entries(
    db: &sqlx::SqlitePool,
    user_id: &str,
    track_ids: &[String],
) -> (Vec<Value>, i64) {
    let star_map = starred_ids(db, user_id, "track").await;
    let mut entries: Vec<Value> = Vec::with_capacity(track_ids.len());
    let mut duration: i64 = 0;
    for track_id in track_ids {
        if let Some((entry, track_duration)) =
            track_entry(db, track_id, star_map.contains(track_id)).await
        {
            duration += track_duration;
            entries.push(entry);
        }
    }
    (entries, duration)
}

/// Плейлист рекомендации ListenBrainz для конкретного пользователя.
async fn lb_playlist_response(db: &sqlx::SqlitePool, user: &AuthUser, id: &str) -> Json<Value> {
    let row: Option<(String, String, Option<String>, String, i64)> = sqlx::query_as(
        "SELECT user_id, name, comment, source, updated_at FROM lb_playlists WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await
    .unwrap_or(None);
    let Some((owner_id, name, comment, source, updated)) = row else {
        return fail(70, "Playlist not found");
    };
    if owner_id != user.user_id {
        return fail(50, "Playlist belongs to another user");
    }

    let track_ids: Vec<String> = sqlx::query_as(
        "SELECT track_id FROM lb_playlist_tracks WHERE playlist_id = ? ORDER BY position",
    )
    .bind(id)
    .fetch_all(db)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|(track_id,)| track_id)
    .collect();

    let (entries, duration) = render_track_entries(db, &user.user_id, &track_ids).await;

    ok(json!({
        "playlist": {
            "id": id,
            "name": name,
            "owner": user.username,
            "comment": comment,
            "public": false,
            "songCount": entries.len(),
            "duration": duration / 1000,
            "created": iso(updated),
            "changed": iso(updated),
            "source": source,
            "coverArt": entries
                .first()
                .and_then(|entry| entry.get("coverArt").and_then(Value::as_str))
                .unwrap_or(id)
                .to_string(),
            "entry": entries
        }
    }))
}

async fn create_playlist(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    RawQuery(raw): RawQuery,
) -> Json<Value> {
    let params = parse_raw_params(raw.as_deref());
    let db = pool(&state).await;
    let now = chrono::Utc::now().timestamp();

    let name = params
        .iter()
        .find(|(k, _)| k == "name")
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| "Плейлист".to_string());

    let existing_id = params
        .iter()
        .find(|(k, _)| k == "playlistId")
        .map(|(_, v)| v.clone());

    let playlist_id = existing_id.unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string());

    if let Some(old) = params
        .iter()
        .find(|(k, _)| k == "playlistId")
        .map(|(_, v)| v.clone())
    {
        let owner: Option<(Option<String>,)> =
            sqlx::query_as("SELECT user_id FROM playlists WHERE playlist_id = ?")
                .bind(&old)
                .fetch_optional(&db)
                .await
                .unwrap_or(None);
        match owner {
            Some((owner,)) if owner.as_deref() == Some(user.user_id.as_str()) || user.is_admin => {}
            Some(_) => return fail(50, "Playlist belongs to another user"),
            None => return fail(70, "Playlist not found"),
        }
        sqlx::query("UPDATE playlists SET name = ?, changed_at = ? WHERE playlist_id = ?")
            .bind(&name)
            .bind(now)
            .bind(&old)
            .execute(&db)
            .await
            .ok();
        sqlx::query("DELETE FROM playlist_tracks WHERE playlist_id = ?")
            .bind(&old)
            .execute(&db)
            .await
            .ok();
    } else {
        sqlx::query(
            "INSERT INTO playlists (playlist_id, name, owner, user_id, created_at, changed_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&playlist_id)
        .bind(&name)
        .bind(&user.username)
        .bind(&user.user_id)
        .bind(now)
        .bind(now)
        .execute(&db)
        .await
        .ok();
    }

    let ids: Vec<String> = params
        .iter()
        .filter(|(k, _)| k == "songId" || k == "songIdToAdd")
        .map(|(_, v)| v.clone())
        .collect();

    for (idx, track_id) in ids.iter().enumerate() {
        sqlx::query(
            "INSERT OR REPLACE INTO playlist_tracks (playlist_id, track_id, position) VALUES (?, ?, ?)",
        )
        .bind(&playlist_id)
        .bind(track_id)
        .bind(idx as i64)
        .execute(&db)
        .await
        .ok();
    }

    // Треки YouTube прогреваем в теневой БД в фоне, чтобы стрим потом не
    // тормозил на живом запросе метаданных.
    warm_ytm_playlist(&state, &db, &user.user_id, &ids).await;

    ok(json!({ "playlist": { "id": playlist_id, "name": name } }))
}

async fn update_playlist(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    RawQuery(raw): RawQuery,
) -> Json<Value> {
    let params = parse_raw_params(raw.as_deref());
    let db = pool(&state).await;
    let Some(playlist_id) = params
        .iter()
        .find(|(k, _)| k == "playlistId")
        .map(|(_, v)| v.clone())
    else {
        return fail(10, "Required parameter playlistId is missing");
    };
    if playlist_id.starts_with(crate::ytm::PLAYLIST_PREFIX) {
        return fail(
            50,
            "Playlist is a read-only mirror of the YouTube Music library",
        );
    }

    let owner: Option<(Option<String>,)> =
        sqlx::query_as("SELECT user_id FROM playlists WHERE playlist_id = ?")
            .bind(&playlist_id)
            .fetch_optional(&db)
            .await
            .unwrap_or(None);
    match owner {
        Some((owner,)) if owner.as_deref() == Some(user.user_id.as_str()) || user.is_admin => {}
        Some(_) => return fail(50, "Playlist belongs to another user"),
        None => return fail(70, "Playlist not found"),
    }

    let add_ids: Vec<String> = params
        .iter()
        .filter(|(k, _)| k == "songIdToAdd")
        .map(|(_, v)| v.clone())
        .collect();

    let remove_indexes: Vec<i64> = params
        .iter()
        .filter(|(k, _)| k == "songIndexToRemove")
        .filter_map(|(_, v)| v.parse().ok())
        .collect();

    let mut position: i64 = sqlx::query_scalar::<_, i64>(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?",
    )
    .bind(&playlist_id)
    .fetch_one(&db)
    .await
    .unwrap_or(0);

    for track_id in &add_ids {
        sqlx::query(
            "INSERT OR REPLACE INTO playlist_tracks (playlist_id, track_id, position) VALUES (?, ?, ?)",
        )
        .bind(&playlist_id)
        .bind(track_id)
        .bind(position)
        .execute(&db)
        .await
        .ok();
        position += 1;
    }

    // Треки YouTube прогреваем в теневой БД в фоне.
    warm_ytm_playlist(&state, &db, &user.user_id, &add_ids).await;

    for index in remove_indexes {
        // `songIndexToRemove` is the ordinal in the playlist, not the stored
        // position: positions are renumbered below, so both stay in sync.
        sqlx::query(
            "DELETE FROM playlist_tracks WHERE rowid = (
                 SELECT rowid FROM playlist_tracks
                 WHERE playlist_id = ? ORDER BY position LIMIT 1 OFFSET ?
             )",
        )
        .bind(&playlist_id)
        .bind(index.max(0))
        .execute(&db)
        .await
        .ok();
    }

    // Close the gaps so the next removal by index still means the same thing.
    sqlx::query(
        "WITH ordered AS (
             SELECT rowid AS rid, ROW_NUMBER() OVER (ORDER BY position) - 1 AS pos
             FROM playlist_tracks WHERE playlist_id = ?
         )
         UPDATE playlist_tracks
         SET position = (SELECT pos FROM ordered WHERE ordered.rid = playlist_tracks.rowid)
         WHERE playlist_id = ?",
    )
    .bind(&playlist_id)
    .bind(&playlist_id)
    .execute(&db)
    .await
    .ok();

    sqlx::query("UPDATE playlists SET changed_at = ? WHERE playlist_id = ?")
        .bind(chrono::Utc::now().timestamp())
        .bind(&playlist_id)
        .execute(&db)
        .await
        .ok();

    ok(json!({}))
}

async fn delete_playlist(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let Some(id) = str_param(&params, "id") else {
        return fail(10, "Required parameter id is missing");
    };
    if id.starts_with(crate::ytm::PLAYLIST_PREFIX) {
        return fail(
            50,
            "Playlist is a read-only mirror of the YouTube Music library",
        );
    }
    let db = pool(&state).await;
    let owner: Option<(Option<String>,)> =
        sqlx::query_as("SELECT user_id FROM playlists WHERE playlist_id = ?")
            .bind(&id)
            .fetch_optional(&db)
            .await
            .unwrap_or(None);
    match owner {
        Some((owner,)) if owner.as_deref() == Some(user.user_id.as_str()) || user.is_admin => {}
        Some(_) => return fail(50, "Playlist belongs to another user"),
        None => return fail(70, "Playlist not found"),
    }
    sqlx::query("DELETE FROM playlist_tracks WHERE playlist_id = ?")
        .bind(&id)
        .execute(&db)
        .await
        .ok();
    sqlx::query("DELETE FROM playlists WHERE playlist_id = ?")
        .bind(&id)
        .execute(&db)
        .await
        .ok();
    ok(json!({}))
}

// ---------------------------------------------------------------------------
// Stars / scrobble
// ---------------------------------------------------------------------------

async fn starred_track_ids(db: &sqlx::SqlitePool, user_id: &str) -> Vec<String> {
    // Треки YouTube идут в порядке liked-плейлиста аккаунта, остальные —
    // по времени добавления (новые выше).
    sqlx::query_scalar(
        "SELECT s.item_id FROM stars s
         LEFT JOIN ytm_liked y ON y.user_id = s.user_id AND s.item_id = ? || y.video_id
         WHERE s.user_id = ? AND s.item_type = 'track'
         ORDER BY y.position IS NULL, y.position, s.created_at DESC, s.item_id",
    )
    .bind(crate::ytm::ID_PREFIX)
    .bind(user_id)
    .fetch_all(db)
    .await
    .unwrap_or_default()
}

async fn starred_ids(
    db: &sqlx::SqlitePool,
    user_id: &str,
    item_type: &str,
) -> std::collections::HashSet<String> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT item_id FROM stars WHERE user_id = ? AND item_type = ?")
            .bind(user_id)
            .bind(item_type)
            .fetch_all(db)
            .await
            .unwrap_or_default();
    rows.into_iter().map(|(id,)| id).collect()
}

async fn set_star(
    state: Arc<RwLock<AppState>>,
    user_id: &str,
    items: &[(String, String)],
    star: bool,
) -> Json<Value> {
    let hub = {
        let s = state.read().await;
        s.hub.clone()
    };

    for (id, item_type) in items {
        if item_type == "track" {
            if let Err(e) = hub.like(id, user_id, star).await {
                tracing::warn!("Failed to like/unlike track {}: {}", id, e);
            }
        } else {
            let db = hub.local().db.clone();
            let canonical = crate::ytm::canonical_id(id).unwrap_or_else(|| id.clone());
            let id = if item_type == "album" {
                sqlx::query_scalar::<_, String>(
                    "SELECT album_id FROM ytm_album_aliases WHERE old_id=?",
                )
                .bind(&canonical)
                .fetch_optional(&db)
                .await
                .unwrap_or_default()
                .unwrap_or(canonical)
            } else {
                canonical
            };
            let id = &id;
            if star {
                sqlx::query(
                    "DELETE FROM dislikes WHERE user_id = ? AND item_id = ? AND item_type = ?",
                )
                .bind(user_id)
                .bind(id)
                .bind(item_type)
                .execute(&db)
                .await
                .ok();
                sqlx::query(
                    "INSERT OR REPLACE INTO stars (user_id, item_id, item_type, created_at) VALUES (?, ?, ?, ?)",
                )
                .bind(user_id)
                .bind(id)
                .bind(item_type)
                .bind(chrono::Utc::now().timestamp())
                .execute(&db)
                .await
                .ok();
            } else {
                sqlx::query(
                    "DELETE FROM stars WHERE user_id = ? AND item_id = ? AND item_type = ?",
                )
                .bind(user_id)
                .bind(id)
                .bind(item_type)
                .execute(&db)
                .await
                .ok();
            }
        }
    }
    ok(json!({}))
}

fn star_items(raw: Option<&str>) -> Vec<(String, String)> {
    parse_raw_params(raw)
        .into_iter()
        .filter_map(|(key, value)| match key.as_str() {
            "id" => Some((value, "track".to_string())),
            "albumId" => Some((value, "album".to_string())),
            "artistId" => Some((value, "artist".to_string())),
            _ => None,
        })
        .collect()
}

async fn star(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    RawQuery(raw): RawQuery,
) -> Json<Value> {
    set_star(state, &user.user_id, &star_items(raw.as_deref()), true).await
}

async fn unstar(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    RawQuery(raw): RawQuery,
) -> Json<Value> {
    set_star(state, &user.user_id, &star_items(raw.as_deref()), false).await
}

async fn set_rating(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    RawQuery(raw): RawQuery,
) -> Json<Value> {
    let params: HashMap<String, String> = parse_raw_params(raw.as_deref()).into_iter().collect();
    let Some(id) = str_param(&params, "id") else {
        return fail(10, "Required parameter id is missing");
    };
    let rating = params
        .get("rating")
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0);
    let db = pool(&state).await;
    if rating <= 0 {
        sqlx::query("DELETE FROM stars WHERE user_id = ? AND item_id = ? AND item_type = 'track'")
            .bind(&user.user_id)
            .bind(&id)
            .execute(&db)
            .await
            .ok();
        sqlx::query(
            "DELETE FROM dislikes WHERE user_id = ? AND item_id = ? AND item_type = 'track'",
        )
        .bind(&user.user_id)
        .bind(&id)
        .execute(&db)
        .await
        .ok();
    } else {
        sqlx::query(
            "DELETE FROM dislikes WHERE user_id = ? AND item_id = ? AND item_type = 'track'",
        )
        .bind(&user.user_id)
        .bind(&id)
        .execute(&db)
        .await
        .ok();
        sqlx::query(
            "INSERT OR REPLACE INTO stars (user_id, item_id, item_type, created_at) VALUES (?, ?, 'track', ?)",
        )
        .bind(&user.user_id)
        .bind(&id)
        .bind(chrono::Utc::now().timestamp())
        .execute(&db)
        .await
        .ok();
    }
    // Оценка 0 — это явное снятие лайка: для YouTube-трека сверка отправит
    // снятие в аккаунт, отсутствие звезды она снятием не считает.
    let _ = crate::ytm::note_star_change(&db, &user.user_id, &id, rating > 0).await;
    ok(json!({}))
}

/// Прогрев теневой БД для треков YouTube, добавленных в плейлист: если
/// метаданных ещё нет, они достаются вживую в фоне — стрим потом не ждёт.
async fn warm_ytm_playlist(
    state: &Arc<RwLock<AppState>>,
    db: &sqlx::SqlitePool,
    user_id: &str,
    ids: &[String],
) {
    let pending: Vec<String> = ids
        .iter()
        .filter(|id| crate::ytm::video_id(id).is_some())
        .cloned()
        .collect();
    if pending.is_empty() {
        return;
    }
    let (config, ytm) = {
        let state = state.read().await;
        (state.config.clone(), state.ytm.clone())
    };
    if !config.ytm_enabled {
        return;
    }
    let user_id = user_id.to_string();
    let db = db.clone();
    tokio::spawn(async move {
        for id in pending {
            let Some(video_id) = crate::ytm::video_id(&id) else {
                continue;
            };
            if crate::ytm::track_meta(&db, video_id).await.is_some() {
                continue;
            }
            if let Err(error) = crate::ytm::ensure_meta(&ytm, &db, &user_id, video_id).await {
                tracing::debug!("YTM playlist warmup skipped {}: {error:#}", id);
            }
        }
    });
}

/// Скробблинг целиком на стороне сервера: клиенты шлют стандартный
/// OpenSubsonic /rest/scrobble, а сервер сам разводит данные по пользователям.
///
/// - submission=false (Now Playing): в БД истории не пишем (клиенты
///   предзагружают следующий трек в буфер и это забило бы статистику);
///   при подключённом ListenBrainz асинхронно уходит playing_now.
/// - submission=true (факт прослушивания): дедуп ±60 секунд, запись в
///   локальную очередь `scrobbles`, которую воркер доставляет в ListenBrainz
///   от имени конкретного пользователя (ретраи, 429-бэкофф, история не
///   теряется). Last.fm уходит из той же очереди outbox.
///
/// Метаданные резолвятся на сервере (с live-догрузкой для «холодных» треков
/// YouTube Music), поэтому в ListenBrainz не уходят пустые artist/title.
async fn scrobble(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    RawQuery(raw): RawQuery,
) -> Json<Value> {
    let params = parse_raw_params(raw.as_deref());
    // Спецификация допускает несколько id (и столько же time) в одном запросе.
    let ids: Vec<String> = params
        .iter()
        .filter(|(key, _)| key == "id")
        .map(|(_, value)| value.clone())
        .collect();
    if ids.is_empty() {
        return fail(10, "Required parameter id is missing");
    }
    let times: Vec<i64> = params
        .iter()
        .filter(|(key, _)| key == "time")
        .filter_map(|(_, value)| value.parse::<i64>().ok())
        .collect();
    // OpenSubsonic: position — сколько миллисекунд трека реально проиграно.
    let positions: Vec<i64> = params
        .iter()
        .filter(|(key, _)| key == "position")
        .filter_map(|(_, value)| value.parse::<i64>().ok())
        .collect();
    // По спецификации submission по умолчанию true.
    let submission = params
        .iter()
        .find(|(key, _)| key == "submission")
        .map(|(_, value)| value == "true" || value == "1")
        .unwrap_or(true);

    let (db, config, ytm) = {
        let app = state.read().await;
        (app.db.clone(), app.config.clone(), app.ytm.clone())
    };
    let settings: Option<(i64, i64)> =
        sqlx::query_as("SELECT scrobble_enabled, scrobble_ytm FROM users WHERE user_id = ?")
            .bind(&user.user_id)
            .fetch_optional(&db)
            .await
            .ok()
            .flatten();
    let (enabled, ytm_enabled) = settings.unwrap_or((1, 1));
    let now = chrono::Utc::now().timestamp();

    for (index, id) in ids.iter().enumerate() {
        let raw_time = times
            .get(index)
            .or_else(|| times.first())
            .copied()
            .unwrap_or(0);
        let played_at = crate::scrobble::normalize_played_at(raw_time, now);
        // API отдаёт локальные треки как `l:<track_id>`, библиотека хранит bare id.
        let track_id = crate::scrobble::normalize_track_id(id);

        let Some(info) =
            crate::scrobble::track_info_resolved(&ytm, &db, &user.user_id, track_id).await
        else {
            tracing::debug!("scrobble: track {} not found", id);
            continue;
        };

        if !submission {
            // Now Playing: только playing_now в ListenBrainz, без истории.
            crate::scrobble::now_playing(&db, &config, &user.user_id, track_id, &info).await;
            continue;
        }

        // Факт прослушивания: дедуп ±60с и очередь доставки LB/Last.fm.
        let queued = match crate::scrobble::queue_submission(
            &db,
            &user.user_id,
            track_id,
            &info,
            played_at,
            info.mbid.as_deref(),
        )
        .await
        {
            Ok(queued) => queued,
            Err(error) => {
                tracing::warn!("scrobble queue failed for {}: {error:#}", id);
                true
            }
        };
        if !queued {
            continue;
        }

        // Локальная история: завершённое прослушивание с реальной длительностью.
        // position (OpenSubsonic) уточняет, сколько трека реально проиграно.
        let listened_ms = positions
            .get(index)
            .or_else(|| positions.first())
            .copied()
            .unwrap_or(info.duration_ms)
            .clamp(0, info.duration_ms.max(0));
        let history = sqlx::query(
            "INSERT INTO plays
                 (user_id, track_id, started_at, ended_at, position_ms, duration_ms, completed, scrobbled, source)
             VALUES (?, ?, ?, ?, ?, ?, 1, 1, 'subsonic')",
        )
        .bind(&user.user_id)
        .bind(track_id)
        .bind(played_at)
        .bind(played_at + listened_ms / 1000)
        .bind(listened_ms)
        .bind(info.duration_ms)
        .execute(&db)
        .await;
        if let Err(error) = history {
            tracing::warn!("play history write failed for {}: {error:#}", id);
        }

        // История YouTube Music — тоже внешний сервис, уважаем настройки.
        let external_allowed =
            crate::scrobble::scrobbling_allowed(enabled != 0, ytm_enabled != 0, track_id);
        if external_allowed {
            if let Some(video_id) = crate::ytm::video_id(track_id) {
                if let Err(error) =
                    crate::scrobble::queue_ytm_history(&db, &user.user_id, video_id, played_at)
                        .await
                {
                    tracing::debug!("ytm history queue failed for {}: {error:#}", id);
                }
            }
        }
    }

    ok(json!({}))
}

async fn get_starred(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Query(_params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let db = pool(&state).await;
    // Звёзды, поставленные старым клиентом (`yt:<videoId>`), хранятся в
    // таблице как есть; отдаём их под каноническим id.
    let song_ids: Vec<String> = starred_track_ids(&db, &user.user_id)
        .await
        .into_iter()
        .map(|id| crate::ytm::canonical_id(&id).unwrap_or(id))
        .collect();
    let album_ids = starred_ids(&db, &user.user_id, "album").await;

    let mut songs = Vec::new();
    for id in &song_ids {
        // Звёзды YouTube-треков: метаданные из теневой БД.
        if let Some(video_id) = crate::ytm::video_id(id) {
            match crate::ytm::track_meta(&db, video_id).await {
                Some(meta) => songs.push(ytm_song_json(&meta, true)),
                // Строки в теневой БД может не быть (переиндексация, чистка
                // каталога). Трек всё равно показываем: иначе одно и то же
                // избранное приходит в клиенты короче, чем оно есть.
                None => songs.push(ytm_song_json(&crate::ytm::placeholder_meta(video_id), true)),
            }
            continue;
        }
        let row: Option<(
            String,
            String,
            i64,
            i64,
            i64,
            Option<i64>,
            Option<i64>,
            String,
            String,
            i64,
            String,
            String,
            String,
            Option<i64>,
            Option<i64>,
            String,
        )> = sqlx::query_as(
            "SELECT t.track_id, t.title, COALESCE(t.track_number,0), t.duration_ms, t.file_size,
                        t.bitrate, t.sample_rate, t.suffix, t.content_type, t.created_at,
                        a.album_id, a.title, ar.name, a.year, a.created_at, ar.artist_id
                 FROM tracks t JOIN albums a ON a.album_id = t.album_id
                 JOIN artists ar ON ar.artist_id = t.artist_id WHERE t.track_id = ?",
        )
        .bind(id)
        .fetch_optional(&db)
        .await
        .unwrap_or(None);
        if let Some((
            track_id,
            title,
            track,
            duration,
            size,
            bitrate,
            _sample,
            suffix,
            ctype,
            created,
            album_id,
            album_title,
            artist,
            year,
            _ac,
            artist_id,
        )) = row
        {
            songs.push(song_json(
                &track_id,
                &title,
                &album_title,
                &album_id,
                &artist,
                &artist_id,
                Some(track),
                year,
                duration / 1000,
                bitrate,
                size,
                &suffix,
                &ctype,
                "",
                created,
                true,
            ));
        }
    }

    let mut albums = Vec::new();
    for id in &album_ids {
        // Звёзды альбомов YouTube Music лежат в каталоге теневой БД.
        if id.starts_with(crate::ytm::ALBUM_PREFIX) {
            let row: Option<(String, String, String, String, i64, i64, Option<i64>, i64)> =
                sqlx::query_as(
                    "SELECT a.album_id, a.title, a.artist, a.artist_id,
                            CASE WHEN a.track_count = 0 THEN (
                                SELECT COUNT(*) FROM ytm_tracks t
                                WHERE lower(trim(t.artist)) = lower(trim(a.artist))
                                  AND lower(trim(t.album)) = lower(trim(a.title))
                            ) ELSE a.track_count END,
                            CASE WHEN a.duration_ms = 0 THEN (
                                SELECT COALESCE(SUM(t.duration_ms), 0) FROM ytm_tracks t
                                WHERE lower(trim(t.artist)) = lower(trim(a.artist))
                                  AND lower(trim(t.album)) = lower(trim(a.title))
                            ) ELSE a.duration_ms END,
                            a.year, a.created_at
                     FROM ytm_albums a WHERE a.album_id = ?",
                )
                .bind(id)
                .fetch_optional(&db)
                .await
                .unwrap_or(None);
            if let Some((album_id, title, artist, artist_id, count, duration_ms, year, created)) =
                row
            {
                albums.push(album_json(
                    &album_id,
                    &title,
                    &artist,
                    &artist_id,
                    count,
                    duration_ms / 1000,
                    year,
                    created,
                ));
            }
            continue;
        }
        let row: Option<(String, String, String, String, i64, i64, Option<i64>, i64)> =
            sqlx::query_as(
                "SELECT a.album_id, a.title, ar.name, a.artist_id, a.track_count, a.duration_ms,
                        a.year, a.created_at
                 FROM albums a JOIN artists ar ON ar.artist_id = a.artist_id WHERE a.album_id = ?",
            )
            .bind(id)
            .fetch_optional(&db)
            .await
            .unwrap_or(None);
        if let Some((album_id, title, artist, artist_id, count, duration_ms, year, created)) = row {
            albums.push(album_json(
                &album_id,
                &title,
                &artist,
                &artist_id,
                count,
                duration_ms / 1000,
                year,
                created,
            ));
        }
    }

    releases(&db, &mut albums).await;
    ok(json!({
        "starred2": { "artist": [], "album": albums, "song": songs },
        "starred": { "artist": [], "album": albums, "song": songs }
    }))
}

// ---------------------------------------------------------------------------
// Scan status
// ---------------------------------------------------------------------------

async fn get_scan_status(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(_params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let (scanning, last_scan, count) = {
        let s = state.read().await;
        (
            s.scan_state.scanning.load(Ordering::SeqCst),
            s.scan_state.last_scan.load(Ordering::SeqCst),
            s.scan_state.last_scan_count.load(Ordering::SeqCst),
        )
    };
    let db = pool(&state).await;
    let current_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tracks")
        .fetch_one(&db)
        .await
        .unwrap_or(0);
    let display_count = if count > 0 { count } else { current_count };
    ok(json!({
        "scanStatus": {
            "scanning": scanning,
            "count": display_count,
            "folderCount": 1,
            "lastScan": iso(last_scan)
        }
    }))
}

async fn start_scan(
    State(state): State<Arc<RwLock<AppState>>>,
    Query(_params): Query<HashMap<String, String>>,
) -> Json<Value> {
    let scan_state = state.clone();
    tokio::spawn(async move {
        if let Err(e) = crate::scanner::scan_all(scan_state).await {
            tracing::error!("Manual scan failed: {}", e);
        }
    });
    // Return immediately with current status - the scan will update state in background
    let (_scanning, last_scan, count) = {
        let s = state.read().await;
        (
            s.scan_state.scanning.load(Ordering::SeqCst),
            s.scan_state.last_scan.load(Ordering::SeqCst),
            s.scan_state.last_scan_count.load(Ordering::SeqCst),
        )
    };
    ok(json!({
        "scanStatus": {
            "scanning": true,
            "count": count,
            "folderCount": 1,
            "lastScan": iso(last_scan)
        }
    }))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn iso(timestamp: i64) -> String {
    chrono::DateTime::from_timestamp(timestamp, 0)
        .map(|d| d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

fn parse_raw_params(raw: Option<&str>) -> Vec<(String, String)> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    raw.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(key), percent_decode(value))
        })
        .collect()
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = &value[i + 1..i + 3];
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    i += 2;
                } else {
                    out.push(bytes[i]);
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// SQL fragment matching every stored spelling of one genre. Values come from
/// `genre::variants` (fixed lowercase spellings) and are escaped anyway.
fn genre_in_clause(column: &str, variants: &[String]) -> String {
    let list = variants
        .iter()
        .map(|value| format!("'{}'", value.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(", ");
    format!("trim(lower({column})) IN ({list})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn genre_filter_matches_legacy_spellings() {
        let db = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE albums (album_id TEXT, genre TEXT)")
            .execute(&db)
            .await
            .unwrap();
        for (id, genre) in [
            ("a", "Dubstep"),
            ("b", "dub step"),
            ("c", "Dub Step"),
            ("d", "House"),
            ("e", ""),
            ("f", "drum & bass"),
        ] {
            sqlx::query("INSERT INTO albums (album_id, genre) VALUES (?, ?)")
                .bind(id)
                .bind(genre)
                .execute(&db)
                .await
                .unwrap();
        }

        // Every spelling of "dubstep" is found, and nothing else.
        let sql = format!(
            "SELECT album_id FROM albums WHERE {} ORDER BY album_id",
            genre_in_clause("genre", &crate::genre::variants("dubstep"))
        );
        let found: Vec<(String,)> = sqlx::query_as(&sql).fetch_all(&db).await.unwrap();
        assert_eq!(
            found.into_iter().map(|(id,)| id).collect::<Vec<_>>(),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );

        // Regression: the previous exact match (canonical name against the raw
        // tag) returned zero rows for every one of these albums.
        let old: Vec<(String,)> =
            sqlx::query_as("SELECT album_id FROM albums WHERE genre = 'dubstep'")
                .fetch_all(&db)
                .await
                .unwrap();
        assert!(old.is_empty());

        // Asking with an alias behaves the same.
        let sql = format!(
            "SELECT album_id FROM albums WHERE {}",
            genre_in_clause("genre", &crate::genre::variants("DnB"))
        );
        let found: Vec<(String,)> = sqlx::query_as(&sql).fetch_all(&db).await.unwrap();
        assert_eq!(found, vec![("f".to_string(),)]);
    }

    // --- getAlbumList/getAlbumList2: size/offset/type scoping ------------------

    use crate::providers::Hub;

    type SharedState = Arc<RwLock<AppState>>;

    async fn test_app() -> (SharedState, sqlx::SqlitePool) {
        let pool = crate::db::test_pool().await;
        let config = crate::config::Config::default();
        let ytm = Arc::new(crate::ytm::YtmState::new(None, None).unwrap());
        let hub = Hub::new(pool.clone(), ytm.clone(), config.clone());
        let state = Arc::new(RwLock::new(AppState {
            db: pool.clone(),
            config,
            ytm,
            lb_refreshing: Arc::new(tokio::sync::Mutex::new(HashSet::new())),
            scan_state: Arc::new(crate::ScanState::default()),
            hub: Arc::new(hub),
        }));
        (state, pool)
    }

    async fn seed_local_album(db: &sqlx::SqlitePool, idx: usize) {
        sqlx::query(
            "INSERT OR IGNORE INTO artists (artist_id, name, created_at)
             VALUES ('loc-artist', 'Local Artist', 0)",
        )
        .execute(db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO albums
                (album_id, artist_id, title, year, genre, track_count, duration_ms, created_at)
             VALUES (?, 'loc-artist', ?, 2020, 'Rock', 10, 300000, ?)",
        )
        .bind(format!("loc-{idx:03}"))
        .bind(format!("Local Album {idx:03}"))
        .bind(1000 + idx as i64)
        .execute(db)
        .await
        .unwrap();
    }

    async fn seed_ytm_album(
        db: &sqlx::SqlitePool,
        id: &str,
        title: &str,
        track_count: i64,
        genre: &str,
        created_at: i64,
    ) {
        sqlx::query(
            "INSERT INTO ytm_albums
                (album_id, browse_id, title, artist, artist_id, year, genre, track_count,
                 duration_ms, thumbnail, created_at, synced_at)
             VALUES (?, '', ?, 'YTM Artist', 'ytm', 2021, ?, ?, 200000, '', ?, ?)",
        )
        .bind(id)
        .bind(title)
        .bind(genre)
        .bind(track_count)
        .bind(created_at)
        .bind(created_at)
        .execute(db)
        .await
        .unwrap();
    }

    async fn list_albums(state: &SharedState, path: &str, params: &[(&str, &str)]) -> Value {
        let uri: Uri = format!("http://test{path}").parse().unwrap();
        let query: HashMap<String, String> = params
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let user = AuthUser {
            user_id: "u1".to_string(),
            username: "tester".to_string(),
            display_name: None,
            is_admin: true,
        };
        get_album_list(State(state.clone()), Extension(user), uri, Query(query))
            .await
            .0
    }

    fn albums_of(body: &Value, key: &str) -> Vec<(String, i64, String)> {
        body.get(key)
            .and_then(|list| list.get("album"))
            .and_then(|albums| albums.as_array())
            .map(|albums| {
                albums
                    .iter()
                    .map(|a| {
                        (
                            a["id"].as_str().unwrap_or_default().to_string(),
                            a["songCount"].as_i64().unwrap_or_default(),
                            a["name"].as_str().unwrap_or_default().to_string(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn ids_starting_with(entries: &[(String, i64, String)], prefix: &str) -> Vec<String> {
        entries
            .iter()
            .filter(|(id, _, _)| id.starts_with(prefix))
            .map(|(id, _, _)| id.clone())
            .collect()
    }

    /// The reported bug: `type=random` on page 0 used to append the whole YTM
    /// virtual catalog (~14k albums, multi-MB response), and the body carried
    /// both `albumList` and `albumList2` keys.
    #[tokio::test]
    async fn album_list2_random_returns_only_the_local_page() {
        let (state, pool) = test_app().await;
        for i in 0..30 {
            seed_local_album(&pool, i).await;
        }
        for i in 0..40 {
            seed_ytm_album(
                &pool,
                &format!("ytm-{i:03}"),
                &format!("YTM Album {i:03}"),
                5,
                "rock",
                5000 + i as i64,
            )
            .await;
        }

        let resp = list_albums(
            &state,
            "/rest/getAlbumList2.view",
            &[("type", "random"), ("size", "20")],
        )
        .await;
        let body = &resp["subsonic-response"];
        assert_eq!(body["status"].as_str(), Some("ok"));

        let entries = albums_of(body, "albumList2");
        assert!(entries.len() <= 20, "random page exceeded size");
        assert!(
            ids_starting_with(&entries, "ytm-").is_empty(),
            "random must not mix YTM albums"
        );
        assert_eq!(entries.len(), 20);

        assert!(body.get("albumList2").is_some());
        assert!(body.get("albumList").is_none());
    }

    #[tokio::test]
    async fn album_list2_first_page_mixes_at_most_size_valid_ytm_albums() {
        let (state, pool) = test_app().await;
        for i in 0..30 {
            seed_local_album(&pool, i).await;
        }
        // Broken rows go first: without the track-count/title filter the
        // handler would have picked them into the first `size` YTM slots.
        seed_ytm_album(&pool, "ytm-broken-0", "!Broken Trackless", 0, "rock", 4000).await;
        seed_ytm_album(&pool, "ytm-broken-1", "", 3, "rock", 4001).await;
        for i in 0..35 {
            seed_ytm_album(
                &pool,
                &format!("ytm-{i:03}"),
                &format!("YTM Album {i:03}"),
                5,
                "rock",
                5000 + i as i64,
            )
            .await;
        }

        let resp = list_albums(
            &state,
            "/rest/getAlbumList2.view",
            &[("type", "alphabeticalByName"), ("size", "20")],
        )
        .await;
        let entries = albums_of(&resp["subsonic-response"], "albumList2");
        // A merged page holds at most `size` local + `size` YTM albums.
        assert!(entries.len() <= 40);
        assert_eq!(entries.len(), 40);

        let ytm = ids_starting_with(&entries, "ytm-");
        assert_eq!(ytm.len(), 20);
        for (id, song_count, name) in &entries {
            assert!(*song_count > 0, "trackless album leaked: {id}");
            assert!(!name.trim().is_empty(), "unnamed album leaked: {id}");
        }
        assert!(!ytm.contains(&"ytm-broken-0".to_string()));
        assert!(!ytm.contains(&"ytm-broken-1".to_string()));
        assert_eq!(&ytm[0], "ytm-000");
        assert_eq!(&ytm[19], "ytm-019");
    }

    #[tokio::test]
    async fn album_list2_newest_mixes_ytm_within_two_sizes() {
        let (state, pool) = test_app().await;
        for i in 0..30 {
            seed_local_album(&pool, i).await;
        }
        seed_ytm_album(&pool, "ytm-broken-0", "!Broken Trackless", 0, "rock", 4000).await;
        for i in 0..35 {
            seed_ytm_album(
                &pool,
                &format!("ytm-{i:03}"),
                &format!("YTM Album {i:03}"),
                5,
                "rock",
                5000 + i as i64,
            )
            .await;
        }

        let resp = list_albums(
            &state,
            "/rest/getAlbumList2.view",
            &[("type", "newest"), ("size", "10")],
        )
        .await;
        let entries = albums_of(&resp["subsonic-response"], "albumList2");
        assert!(entries.len() <= 20);
        assert_eq!(entries.len(), 20);
        let ytm = ids_starting_with(&entries, "ytm-");
        assert_eq!(ytm.len(), 10);
        for (i, id) in ytm.iter().enumerate() {
            assert_eq!(id, &format!("ytm-{i:03}"));
        }
    }

    #[tokio::test]
    async fn album_list2_offset_pages_do_not_mix_ytm() {
        let (state, pool) = test_app().await;
        for i in 0..30 {
            seed_local_album(&pool, i).await;
        }
        for i in 0..40 {
            seed_ytm_album(
                &pool,
                &format!("ytm-{i:03}"),
                &format!("YTM Album {i:03}"),
                5,
                "rock",
                5000 + i as i64,
            )
            .await;
        }

        let resp = list_albums(
            &state,
            "/rest/getAlbumList2.view",
            &[
                ("type", "alphabeticalByName"),
                ("size", "20"),
                ("offset", "10"),
            ],
        )
        .await;
        let entries = albums_of(&resp["subsonic-response"], "albumList2");
        assert!(entries.len() <= 40);
        assert!(
            ids_starting_with(&entries, "ytm-").is_empty(),
            "YTM albums must not repeat on offset pages"
        );
        assert_eq!(entries.len(), 20);
    }

    #[tokio::test]
    async fn album_list2_by_year_does_not_mix_ytm() {
        let (state, pool) = test_app().await;
        for i in 0..30 {
            seed_local_album(&pool, i).await;
        }
        for i in 0..40 {
            seed_ytm_album(
                &pool,
                &format!("ytm-{i:03}"),
                &format!("YTM Album {i:03}"),
                5,
                "rock",
                5000 + i as i64,
            )
            .await;
        }

        let resp = list_albums(
            &state,
            "/rest/getAlbumList2.view",
            &[
                ("type", "byYear"),
                ("size", "20"),
                ("fromYear", "1900"),
                ("toYear", "2030"),
            ],
        )
        .await;
        let entries = albums_of(&resp["subsonic-response"], "albumList2");
        assert!(entries.len() <= 20);
        assert!(
            ids_starting_with(&entries, "ytm-").is_empty(),
            "byYear must not mix YTM albums"
        );
        assert_eq!(entries.len(), 20);
    }

    #[tokio::test]
    async fn album_list_response_key_follows_the_method() {
        let (state, pool) = test_app().await;
        for i in 0..6 {
            seed_local_album(&pool, i).await;
        }
        let params: &[(&str, &str)] = &[("type", "random"), ("size", "5")];

        let v2 = list_albums(&state, "/rest/getAlbumList2.view", params).await["subsonic-response"]
            .clone();
        assert!(v2.get("albumList2").is_some());
        assert!(v2.get("albumList").is_none());

        let v1 = list_albums(&state, "/rest/getAlbumList.view", params).await["subsonic-response"]
            .clone();
        assert!(v1.get("albumList").is_some());
        assert!(v1.get("albumList2").is_none());
    }

    #[tokio::test]
    async fn album_list_stays_within_two_sizes_for_every_type() {
        let (state, pool) = test_app().await;
        for i in 0..30 {
            seed_local_album(&pool, i).await;
        }
        for i in 0..40 {
            seed_ytm_album(
                &pool,
                &format!("ytm-{i:03}"),
                &format!("YTM Album {i:03}"),
                5,
                "rock",
                5000 + i as i64,
            )
            .await;
        }

        for kind in [
            "alphabeticalByName",
            "newest",
            "random",
            "byYear",
            "recent",
            "alphabeticalByArtist",
        ] {
            let resp = list_albums(
                &state,
                "/rest/getAlbumList2.view",
                &[("type", kind), ("size", "5")],
            )
            .await;
            let entries = albums_of(&resp["subsonic-response"], "albumList2");
            assert!(
                entries.len() <= 10,
                "{kind}: {} entries exceed 2 * size",
                entries.len()
            );
        }
    }

    #[tokio::test]
    async fn album_list2_genre_merge_excludes_trackless_and_unnamed_ytm() {
        let (state, pool) = test_app().await;
        for i in 0..30 {
            seed_local_album(&pool, i).await;
        }
        seed_ytm_album(&pool, "ytm-gbroken-0", "!Genre Trackless", 0, "rock", 4100).await;
        seed_ytm_album(&pool, "ytm-gbroken-1", "", 2, "rock", 4101).await;
        for (i, id) in ["ytm-g100", "ytm-g101", "ytm-g102"].iter().enumerate() {
            seed_ytm_album(
                &pool,
                id,
                &format!("YTM Rock {i}"),
                7,
                "rock",
                5200 + i as i64,
            )
            .await;
        }
        seed_ytm_album(&pool, "ytm-g200", "YTM Jazz", 7, "jazz", 5300).await;

        let resp = list_albums(
            &state,
            "/rest/getAlbumList2.view",
            &[
                ("type", "alphabeticalByName"),
                ("genre", "rock"),
                ("size", "20"),
            ],
        )
        .await;
        let entries = albums_of(&resp["subsonic-response"], "albumList2");
        assert!(entries.len() <= 40);
        let ytm = ids_starting_with(&entries, "ytm-");
        assert_eq!(ytm, vec!["ytm-g100", "ytm-g101", "ytm-g102"]);
        assert_eq!(entries.len(), 23);
    }

    #[tokio::test]
    async fn album_list_has_unique_ids_and_no_empty_or_trackless_ytm_albums() {
        let (state, db) = test_app().await;
        // Один и тот же альбом пришёл с разным регистром и хвостовым пробелом.
        for (index, (artist, album)) in [("Psy", "Psy 6"), ("PSY", "PSY 6"), ("Psy ", "Psy 6 ")]
            .iter()
            .enumerate()
        {
            sqlx::query(
                "INSERT INTO ytm_tracks
                     (video_id, title, artist, album, duration_ms, created_at, last_used_at)
                 VALUES (?, 'Gangnam Style', ?, ?, 253000, 1, 1)",
            )
            .bind(format!("psy-{index}"))
            .bind(artist)
            .bind(album)
            .execute(&db)
            .await
            .unwrap();
        }
        seed_ytm_album(&db, "ytm-empty", "   ", 0, "pop", 1).await;
        seed_ytm_album(&db, "ytm-zero", "Zero", 0, "pop", 1).await;

        let resp = list_albums(
            &state,
            "/rest/getAlbumList2.view",
            &[("type", "alphabeticalByName"), ("size", "100")],
        )
        .await;
        let entries = albums_of(&resp["subsonic-response"], "albumList2");
        let mut ids = HashSet::new();
        for (id, song_count, name) in &entries {
            assert!(ids.insert(id.clone()), "дубль id {id}");
            assert!(!name.trim().is_empty());
            assert!(*song_count > 0, "{id}: {song_count}");
        }
        let psy = entries.iter().filter(|a| a.2 == "Psy 6").count();
        assert_eq!(psy, 1, "{entries:#?}");
        assert!(entries.iter().all(|a| a.0 != "ytm-empty"));
        assert!(entries.iter().all(|a| a.0 != "ytm-zero"));
    }

    // --- canonical YTM ids at every entry point -------------------------------

    fn test_user() -> AuthUser {
        AuthUser {
            user_id: "u1".to_string(),
            username: "u1".to_string(),
            display_name: None,
            is_admin: false,
        }
    }

    async fn seed_shadow_track(db: &sqlx::SqlitePool) {
        sqlx::query(
            "INSERT INTO ytm_tracks
                 (video_id, title, artist, album, duration_ms, year, created_at, last_used_at)
             VALUES ('9bZkp7q19f0', 'Gangnam Style', 'PSY', 'Psy 6', 253000, 2012, 1, 1)",
        )
        .execute(db)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn get_song_accepts_legacy_and_canonical_ytm_ids() {
        let (state, db) = test_app().await;
        seed_shadow_track(&db).await;

        for id in ["ytm-9bZkp7q19f0", "yt:9bZkp7q19f0"] {
            let mut params = HashMap::new();
            params.insert("id".to_string(), id.to_string());
            let body = get_song(State(state.clone()), Extension(test_user()), Query(params)).await;
            let song = &body.0["subsonic-response"]["song"];
            assert_eq!(song["id"], "ytm-9bZkp7q19f0", "вход {id}");
            assert_eq!(song["title"], "Gangnam Style");
            assert_eq!(song["artist"], "PSY");
            assert_eq!(song["albumId"], crate::ytm::album_id_for("PSY", "Psy 6"));
        }
    }

    #[tokio::test]
    async fn get_starred_resolves_old_ytm_ids_and_album_stars() {
        let (state, db) = test_app().await;
        seed_shadow_track(&db).await;
        let album_id = crate::ytm::album_id_for("PSY", "Psy 6");
        sqlx::query(
            "INSERT INTO ytm_albums (album_id, title, artist, created_at, synced_at)
             VALUES (?, 'Psy 6', 'PSY', 1, 1)",
        )
        .bind(&album_id)
        .execute(&db)
        .await
        .unwrap();
        // Старый клиент поставил звезду под промежуточным id `yt:…`.
        for (item, kind) in [("yt:9bZkp7q19f0", "track"), (album_id.as_str(), "album")] {
            sqlx::query(
                "INSERT INTO stars (user_id, item_id, item_type, created_at)
                 VALUES ('u1', ?, ?, 0)",
            )
            .bind(item)
            .bind(kind)
            .execute(&db)
            .await
            .unwrap();
        }

        let body = get_starred(State(state), Extension(test_user()), Query(HashMap::new())).await;
        let starred = &body.0["subsonic-response"]["starred2"];
        assert_eq!(starred["song"][0]["id"], "ytm-9bZkp7q19f0");
        assert_eq!(starred["album"][0]["id"], album_id);
        // Год неизвестен — ключа быть не должно, а не `null`.
        assert!(starred["album"][0].get("year").is_none());
        assert_eq!(starred["album"][0]["songCount"], 1);
        assert_eq!(starred["album"][0]["duration"], 253);
    }

    #[test]
    fn album_json_omits_unknown_year() {
        let rounded = album_json("a", "A", "Artist", "ar", 3, 120, None, 0);
        assert!(rounded.get("year").is_none());
        let known = album_json("a", "A", "Artist", "ar", 3, 120, Some(1999), 0);
        assert_eq!(known["year"], 1999);
    }

    async fn seed_shadow_catalog(db: &sqlx::SqlitePool) {
        sqlx::query(
            "INSERT INTO ytm_tracks
                 (video_id, title, artist, album, duration_ms, created_at, last_used_at)
             VALUES ('psy-1', 'Gangnam Style', 'PSY', 'Psy 6', 253000, 1, 1)",
        )
        .execute(db)
        .await
        .unwrap();
        seed_ytm_album(db, "ytm-album-psy", "Psy 6", 4, "pop", 1).await;
        sqlx::query(
            "INSERT INTO ytm_artists (artist_id, name, created_at, synced_at)
             VALUES (?, 'PSY', 1, 1)",
        )
        .bind(crate::ytm::artist_id_for("PSY"))
        .execute(db)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn index_is_personal_and_has_no_virtual_artists() {
        let (state, db) = test_app().await;
        seed_shadow_catalog(&db).await;
        let config = crate::config::Config::default();
        assert!(load_index(&db, &config, "u1").await.unwrap().is_empty());
        opened(&db, "u1", &crate::ytm::artist_id_for("PSY")).await;
        let body = get_artists(Extension(test_user()), State(state), Query(HashMap::new())).await;
        let index = &body.0["subsonic-response"]["artists"]["index"];
        assert_eq!(index.as_array().unwrap().len(), 1);
        assert_eq!(index[0]["artist"][0]["name"], "PSY");
        assert!(load_index(&db, &config, "u2").await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn local_and_ytm_share_a_sorted_discography() {
        let (state, db) = test_app().await;
        sqlx::raw_sql("INSERT INTO artists VALUES('bau','Б.А.У.',1,1);
          INSERT INTO albums(album_id,artist_id,title,track_count,created_at) VALUES('local','bau','Local',7,1);
          INSERT INTO ytm_albums(album_id,artist,title,track_count,created_at,synced_at,release_type) VALUES
          ('ytm-album-one','б.а.у.','Single',1,1,1,''),
          ('ytm-album-two','б.а.у.','Short',1,1,1,'EP')").execute(&db).await.unwrap();
        crate::ytm::catalog::migrate(&db).await.unwrap();
        let body = get_indexes(
            Extension(test_user()),
            State(state.clone()),
            Query(HashMap::new()),
        )
        .await;
        let entries = &body.0["subsonic-response"]["indexes"]["index"][0]["artist"];
        assert_eq!(entries.as_array().unwrap().len(), 1);
        assert_eq!(entries[0]["albumCount"], 3);
        let body = get_artist(
            Extension(test_user()),
            State(state),
            Query(HashMap::from([("id".into(), "bau".into())])),
        )
        .await;
        let albums = &body.0["subsonic-response"]["artist"]["album"];
        for (i, kind) in ["album", "ep", "single"].iter().enumerate() {
            assert_eq!(albums[i]["releaseTypes"][0], *kind);
        }
        assert_eq!(albums[0]["source"], "local");
        assert_eq!(albums[2]["source"], "ytm");
        assert!(body.0.to_string().len() < 200 * 1024);
    }

    #[tokio::test]
    async fn search3_returns_ytm_albums_and_artists() {
        let (state, db) = test_app().await;
        seed_shadow_catalog(&db).await;

        let mut params = HashMap::new();
        params.insert("query".to_string(), "psy".to_string());
        params.insert("songCount".to_string(), "5".to_string());
        params.insert("albumCount".to_string(), "3".to_string());
        params.insert("artistCount".to_string(), "3".to_string());
        let body = search3_new(State(state), Extension(test_user()), Query(params)).await;

        let result = &body.0["subsonic-response"]["searchResult3"];
        let albums = result["album"].as_array().unwrap();
        let artists = result["artist"].as_array().unwrap();
        // Лимиты соблюдены, теневой альбом и артист присутствуют; свежие
        // результаты InnerTube могут добавиться сверх фикстуры.
        assert!(!albums.is_empty(), "{result}");
        assert!(albums.len() <= 3, "{result}");
        assert!(artists.len() <= 3, "{result}");
        assert!(albums.iter().all(|a| a["id"]
            .as_str()
            .unwrap()
            .starts_with(crate::ytm::ALBUM_PREFIX)
            && a["songCount"].as_i64().unwrap() > 0
            && !a["name"].as_str().unwrap().trim().is_empty()));
        assert!(artists[0]["id"]
            .as_str()
            .unwrap()
            .starts_with(crate::ytm::ARTIST_PREFIX));
        assert!(albums
            .iter()
            .any(|a| a["name"] == "Psy 6" && a["songCount"] == 4));
        let psy_id = crate::ytm::artist_id_for("PSY");
        assert!(artists.iter().any(|a| a["id"] == psy_id), "{result}");
        assert!(result["song"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["id"] == "ytm-psy-1"));
    }
}
