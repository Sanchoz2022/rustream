#![allow(dead_code)]

use anyhow::{anyhow, Result};
use md5::{Digest, Md5};
use serde::Deserialize;
use sqlx::SqlitePool;
use std::collections::BTreeMap;
use std::time::Duration;

use crate::Config;

/// Окно дедупликации скробблов: повторная отправка того же трека тем же
/// пользователем в пределах ±60 секунд игнорируется (оффлайн-кэш Tempus и
/// других клиентов может переотправлять историю при переподключении).
pub const DEDUP_WINDOW_SECS: i64 = 60;

#[derive(Debug, Clone)]
pub struct TrackInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: i64,
    pub mbid: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct PlayRow {
    user_id: String,
    track_id: String,
    started_at: i64,
    scrobbled: i64,
    duration_ms: i64,
    source: String,
}

/// Per-user switches that decide whether a play leaves the server.
#[derive(Debug, sqlx::FromRow)]
struct ScrobbleSettings {
    lastfm_session_key: Option<String>,
    #[allow(dead_code)]
    lastfm_username: Option<String>,
    scrobble_enabled: i64,
    scrobble_ytm: i64,
}

/// API отдаёт локальные треки как `l:<track_id>`, библиотека хранит bare id.
/// Нормализует id из запросов клиентов перед запросами к `tracks`/`plays`.
pub fn normalize_track_id(track_id: &str) -> &str {
    track_id
        .strip_prefix(crate::providers::LOCAL_PREFIX)
        .unwrap_or(track_id)
}

/// Metadata for scrobbling. `ytm-` ids are looked up in the shared YouTube
/// Music shadow DB, because they have no row in the local library.
pub async fn track_info(db: &SqlitePool, _user_id: &str, track_id: &str) -> Option<TrackInfo> {
    let track_id = normalize_track_id(track_id);
    let row: Option<(String, String, String, i64)> = sqlx::query_as(
        "SELECT t.title, ar.name, a.title, t.duration_ms
         FROM tracks t
         JOIN artists ar ON ar.artist_id = t.artist_id
         JOIN albums a ON a.album_id = t.album_id
         WHERE t.track_id = ?",
    )
    .bind(track_id)
    .fetch_optional(db)
    .await
    .ok()?;

    if let Some((title, artist, album, duration_ms)) = row {
        return Some(TrackInfo {
            title,
            artist,
            album,
            duration_ms,
            mbid: None,
        });
    }

    let video_id = crate::ytm::video_id(track_id)?;
    let meta = crate::ytm::track_meta(db, video_id).await?;
    Some(TrackInfo {
        title: meta.title,
        artist: meta.artist,
        album: meta.album,
        duration_ms: meta.duration_ms,
        mbid: None,
    })
}

/// То же, но с live-fallback: для трека YouTube, которого нет в теневой БД,
/// метаданные достаются вживую через InnerTube. Нужно /rest/scrobble, чтобы
/// скробблинг не ломался на «холодных» треках.
pub async fn track_info_resolved(
    ytm: &crate::ytm::YtmState,
    db: &SqlitePool,
    user_id: &str,
    track_id: &str,
) -> Option<TrackInfo> {
    if let Some(info) = track_info(db, user_id, track_id).await {
        return Some(info);
    }
    let video_id = crate::ytm::video_id(track_id)?;
    let meta = crate::ytm::ensure_meta(ytm, db, user_id, video_id)
        .await
        .ok()?;
    Some(TrackInfo {
        title: meta.title,
        artist: meta.artist,
        album: meta.album,
        duration_ms: meta.duration_ms,
        mbid: None,
    })
}

/// Параметр `time` из /rest/scrobble в unix-секундах. По спецификации он в
/// миллисекундах, но некоторые клиенты шлют секунды; мусор и время из будущего
/// заменяем на «сейчас» (скосы часов не должны уводить историю вперёд).
pub fn normalize_played_at(raw_time: i64, now: i64) -> i64 {
    let seconds = if raw_time > 100_000_000_000 {
        raw_time / 1000
    } else if raw_time > 1_000_000_000 {
        raw_time
    } else {
        now
    };
    seconds.min(now + 300)
}

/// submission=true: дедуп ±60с и запись в outbox для ListenBrainz/Last.fm.
/// Возвращает true, если запись легла в очередь (false — дубликат в пределах
/// окна дедупа). Настройки скробблинга проверяются при доставке из outbox.
pub async fn queue_submission(
    db: &SqlitePool,
    user_id: &str,
    track_id: &str,
    info: &TrackInfo,
    played_at: i64,
    mbid: Option<&str>,
) -> Result<bool> {
    let window: Option<(i64,)> = sqlx::query_as(
        "SELECT 1 FROM scrobbles
         WHERE user_id = ? AND track_id = ?
           AND played_at BETWEEN ? - ? AND ? + ?",
    )
    .bind(user_id)
    .bind(track_id)
    .bind(played_at)
    .bind(DEDUP_WINDOW_SECS)
    .bind(played_at)
    .bind(DEDUP_WINDOW_SECS)
    .fetch_optional(db)
    .await?;
    if window.is_some() {
        return Ok(false);
    }

    let result = sqlx::query(
        "INSERT OR IGNORE INTO scrobbles
             (user_id, track_id, artist, title, album, mbid, duration_ms, played_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(track_id)
    .bind(&info.artist)
    .bind(&info.title)
    .bind(&info.album)
    .bind(mbid)
    .bind(info.duration_ms)
    .bind(played_at)
    .execute(db)
    .await?;

    if result.rows_affected() > 0 {
        // Also queue in outbox for reliable delivery
        crate::outbox::queue_scrobble(
            db,
            user_id,
            track_id,
            &info.artist,
            &info.title,
            &info.album,
            info.duration_ms,
            mbid.map(|s| s.to_string()),
            played_at,
            true,
        )
        .await?;
    }
    Ok(result.rows_affected() > 0)
}

/// Queue a Now Playing (playing_now) event to outbox for ListenBrainz
pub async fn queue_now_playing(
    db: &SqlitePool,
    user_id: &str,
    track_id: &str,
    info: &TrackInfo,
    played_at: i64,
) -> Result<()> {
    crate::outbox::queue_scrobble(
        db,
        user_id,
        track_id,
        &info.artist,
        &info.title,
        &info.album,
        info.duration_ms,
        None,
        played_at,
        false,
    )
    .await
}

/// Queue a YT Music like/dislike to outbox
pub async fn queue_ytm_like(
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
    liked: bool,
) -> Result<()> {
    crate::outbox::queue_ytm_like(db, user_id, video_id, liked).await
}

/// Queue a YT Music history entry to outbox
pub async fn queue_ytm_history(
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
    played_at: i64,
) -> Result<()> {
    crate::outbox::queue_ytm_history(db, user_id, video_id, played_at).await
}

/// submission=false (Now Playing): в историю не пишем — клиентский предзагруз
/// буфера не должен засорять статистику. Если у пользователя подключён
/// ListenBrainz и скробблинг включён, асинхронно отправляем playing_now.
/// `track_id` нужен, чтобы переключатель «не скробблить YouTube» действовал
/// и на Now Playing, а не только на сабмишены.
pub async fn now_playing(
    db: &SqlitePool,
    config: &Config,
    user_id: &str,
    track_id: &str,
    info: &TrackInfo,
) {
    let Some(token) = lb_token_if_allowed(db, user_id, track_id).await else {
        return;
    };
    let listen = crate::lb::LbListen {
        artist: info.artist.clone(),
        title: info.title.clone(),
        album: info.album.clone(),
        mbid: None,
        duration_ms: info.duration_ms,
        listened_at: 0,
    };
    let url = config.listenbrainz_url.clone();
    tokio::spawn(async move {
        match crate::lb::LbClient::new(&url) {
            Ok(client) => {
                if let Err(error) = client.playing_now(&token, &listen).await {
                    tracing::debug!("ListenBrainz playing_now: {error}");
                }
            }
            Err(error) => tracing::debug!("ListenBrainz client: {error:#}"),
        }
    });
}

/// Токен ListenBrainz пользователя, если скробблинг включён. `track_id`
/// нужен для переключателя «не скробблить YouTube».
async fn lb_token_if_allowed(db: &SqlitePool, user_id: &str, track_id: &str) -> Option<String> {
    let (token, enabled, ytm) = sqlx::query_as::<_, (Option<String>, i64, i64)>(
        "SELECT listenbrainz_token, scrobble_enabled, scrobble_ytm FROM users WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()?;
    if !scrobbling_allowed(enabled != 0, ytm != 0, track_id) {
        return None;
    }
    token.filter(|token| !token.is_empty())
}

pub async fn record_start(
    db: &SqlitePool,
    user_id: &str,
    track_id: &str,
    source: &str,
) -> Result<i64> {
    let info = track_info(db, user_id, track_id)
        .await
        .ok_or_else(|| anyhow!("track not found"))?;
    let now = chrono::Utc::now().timestamp();
    let result = sqlx::query(
        "INSERT INTO plays (user_id, track_id, started_at, position_ms, duration_ms, completed, scrobbled, source)
         VALUES (?, ?, ?, 0, ?, 0, 0, ?)",
    )
    .bind(user_id)
    .bind(normalize_track_id(track_id))
    .bind(now)
    .bind(info.duration_ms)
    .bind(source)
    .execute(db)
    .await?;
    Ok(result.last_insert_rowid())
}

/// Update an existing play and send external scrobbles once the track crosses
/// the usual threshold (half the track or four minutes).
pub async fn update_play(
    db: &SqlitePool,
    _config: &Config,
    user_id: &str,
    play_id: i64,
    position_ms: i64,
    completed: bool,
) -> Result<()> {
    let row: Option<PlayRow> = sqlx::query_as(
        "SELECT user_id, track_id, started_at, scrobbled, duration_ms, source FROM plays WHERE play_id = ?",
    )
    .bind(play_id)
    .fetch_optional(db)
    .await?;

    let Some(play) = row else {
        return Ok(());
    };
    if play.user_id != user_id {
        return Ok(());
    }

    let position_ms = position_ms.max(0);
    sqlx::query("UPDATE plays SET position_ms = ?, completed = ?, ended_at = ? WHERE play_id = ?")
        .bind(position_ms)
        .bind(if completed { 1 } else { 0 })
        .bind(chrono::Utc::now().timestamp())
        .bind(play_id)
        .execute(db)
        .await?;

    let duration = play.duration_ms.max(1);
    let threshold = duration >= 30_000 && (position_ms >= duration / 2 || position_ms >= 240_000);
    if !completed && !threshold {
        return Ok(());
    }
    if play.scrobbled != 0 {
        return Ok(());
    }

    sqlx::query("UPDATE plays SET scrobbled = 1 WHERE play_id = ?")
        .bind(play_id)
        .execute(db)
        .await?;

    let Some(track) = track_info(db, user_id, &play.track_id).await else {
        return Ok(());
    };

    let row: Option<ScrobbleSettings> = sqlx::query_as(
        "SELECT lastfm_session_key, lastfm_username, scrobble_enabled, scrobble_ytm \
         FROM users WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;

    if let Some(settings) = row {
        if !scrobbling_allowed(
            settings.scrobble_enabled != 0,
            settings.scrobble_ytm != 0,
            &play.track_id,
        ) {
            return Ok(());
        }
        // ListenBrainz отправляется только через очередь scrobbles
        // (воркер crate::lb::run_sync_worker): с ретраями и без дублей.
        // Путь /rest/scrobble (source=subsonic) уже поставил скроббл в
        // очередь сам; сюда попадают прослушивания веб-плеера и прочих
        // источников, у которых до LB иначе не дошло бы.
        if play.source != "subsonic" {
            match queue_submission(db, user_id, &play.track_id, &track, play.started_at, None).await
            {
                Ok(queued) => {
                    if queued {
                        tracing::debug!("web play of {} queued for ListenBrainz", play.track_id);
                    }
                }
                Err(error) => tracing::warn!("scrobble queue failed: {error:#}"),
            }
        }
    }

    Ok(())
}

fn lastfm_signature(params: &BTreeMap<String, String>, secret: &str) -> String {
    let mut payload = String::new();
    for (key, value) in params {
        // `format` and `callback` describe the response, not the request, and
        // Last.fm excludes them from the signed payload.
        if key == "format" || key == "callback" || key == "api_sig" {
            continue;
        }
        payload.push_str(key);
        payload.push_str(value);
    }
    payload.push_str(secret);
    let mut hasher = Md5::new();
    hasher.update(payload.as_bytes());
    hex::encode(hasher.finalize())
}

fn http_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("rustream/0.1 (https://github.com/rustream)")
        .build()?)
}

pub async fn scrobble_lastfm(
    config: &Config,
    session_key: &str,
    track: &TrackInfo,
    played_at: i64,
) -> Result<()> {
    let Some(api_key) = config.lastfm_api_key.as_deref() else {
        return Ok(());
    };
    let Some(secret) = config.lastfm_api_secret.as_deref() else {
        return Ok(());
    };

    let mut params = BTreeMap::new();
    params.insert("method".into(), "track.scrobble".into());
    params.insert("api_key".into(), api_key.to_string());
    params.insert("sk".into(), session_key.to_string());
    params.insert("track".into(), track.title.clone());
    params.insert("artist".into(), track.artist.clone());
    params.insert("album".into(), track.album.clone());
    params.insert("timestamp".into(), played_at.to_string());
    params.insert("format".into(), "json".into());
    params.insert("api_sig".into(), lastfm_signature(&params, secret));

    let response = http_client()?
        .post("https://ws.audioscrobbler.com/2.0/")
        .form(&params)
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(anyhow!("HTTP {}", response.status()));
    }
    Ok(())
}

#[derive(Deserialize)]
struct LastfmSessionResponse {
    session: Option<LastfmSession>,
}

#[derive(Deserialize)]
struct LastfmSession {
    name: Option<String>,
    key: String,
}

#[derive(Deserialize)]
struct LastfmTokenResponse {
    token: Option<String>,
}

pub async fn lastfm_get_token(config: &Config) -> Result<String> {
    let api_key = config
        .lastfm_api_key
        .as_deref()
        .ok_or_else(|| anyhow!("Last.fm API key is not configured on the server"))?;
    let secret = config
        .lastfm_api_secret
        .as_deref()
        .ok_or_else(|| anyhow!("Last.fm API secret is not configured on the server"))?;

    let mut params = BTreeMap::new();
    params.insert("method".into(), "auth.getToken".into());
    params.insert("api_key".into(), api_key.to_string());
    params.insert("format".into(), "json".into());
    params.insert("api_sig".into(), lastfm_signature(&params, secret));

    let response: LastfmTokenResponse = http_client()?
        .post("https://ws.audioscrobbler.com/2.0/")
        .form(&params)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    response
        .token
        .ok_or_else(|| anyhow!("Last.fm did not return a token"))
}

pub fn lastfm_auth_url(config: &Config, token: &str) -> Option<String> {
    let api_key = config.lastfm_api_key.as_deref()?;
    Some(format!(
        "https://www.last.fm/api/auth/?api_key={}&token={}",
        urlencode(api_key),
        urlencode(token)
    ))
}

pub async fn lastfm_get_session(config: &Config, token: &str) -> Result<(String, Option<String>)> {
    let api_key = config
        .lastfm_api_key
        .as_deref()
        .ok_or_else(|| anyhow!("Last.fm API key is not configured on the server"))?;
    let secret = config
        .lastfm_api_secret
        .as_deref()
        .ok_or_else(|| anyhow!("Last.fm API secret is not configured on the server"))?;

    let mut params = BTreeMap::new();
    params.insert("method".into(), "auth.getSession".into());
    params.insert("api_key".into(), api_key.to_string());
    params.insert("token".into(), token.to_string());
    params.insert("format".into(), "json".into());
    params.insert("api_sig".into(), lastfm_signature(&params, secret));

    let response: LastfmSessionResponse = http_client()?
        .post("https://ws.audioscrobbler.com/2.0/")
        .form(&params)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    let session = response
        .session
        .ok_or_else(|| anyhow!("Last.fm did not return a session"))?;
    Ok((session.key, session.name))
}

fn urlencode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}

/// Whether a finished play should be sent to Last.fm / ListenBrainz. Play
/// history is recorded either way; this only gates the external services.
pub fn scrobbling_allowed(enabled: bool, ytm_enabled: bool, track_id: &str) -> bool {
    enabled && (ytm_enabled || !track_id.starts_with(crate::ytm::ID_PREFIX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrobbling_respects_per_user_options() {
        assert!(scrobbling_allowed(true, true, "track-1"));
        assert!(scrobbling_allowed(true, true, "ytm-9RfVp-GhKfs"));
        assert!(scrobbling_allowed(true, false, "track-1"));
        assert!(!scrobbling_allowed(true, false, "ytm-9RfVp-GhKfs"));
        assert!(!scrobbling_allowed(false, true, "track-1"));
        assert!(!scrobbling_allowed(false, true, "ytm-9RfVp-GhKfs"));
    }

    #[test]
    fn normalize_accepts_milliseconds_seconds_and_garbage() {
        let now: i64 = 1_764_800_000; // 2025-12-04
                                      // Миллисекунды по спецификации Subsonic.
        assert_eq!(normalize_played_at(1_764_800_000_123, now), now);
        assert_eq!(normalize_played_at(1_764_800_200_000, now), now + 200);
        // Секунды — как их шлёт часть клиентов.
        assert_eq!(normalize_played_at(1_764_800_200, now), now + 200);
        // Мусор (0, относительное время) — «сейчас».
        assert_eq!(normalize_played_at(0, now), now);
        assert_eq!(normalize_played_at(42, now), now);
        // Часы клиента убежали вперёд — не уводим историю в будущее.
        assert_eq!(normalize_played_at(1_764_800_500_000, now), now + 300);
    }

    #[tokio::test]
    async fn queue_dedupes_within_sixty_seconds() {
        let pool = crate::db::test_pool().await;
        let info = TrackInfo {
            title: "Diamond Veins".into(),
            artist: "French 79".into(),
            album: "Olympic".into(),
            duration_ms: 240_000,
            mbid: None,
        };

        assert!(queue_submission(&pool, "u1", "ytm-abc", &info, 1_000, None)
            .await
            .unwrap());
        // Тот же трек в пределах ±60 секунд — дубликат.
        assert!(
            !queue_submission(&pool, "u1", "ytm-abc", &info, 1_030, None)
                .await
                .unwrap()
        );
        assert!(!queue_submission(&pool, "u1", "ytm-abc", &info, 950, None)
            .await
            .unwrap());
        // Другой пользователь в том же окне — отдельный скроббл.
        assert!(queue_submission(&pool, "u2", "ytm-abc", &info, 1_000, None)
            .await
            .unwrap());
        // Тот же пользователь, но за окном — тоже отдельный.
        assert!(queue_submission(&pool, "u1", "ytm-abc", &info, 1_500, None)
            .await
            .unwrap());

        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM scrobbles")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(total, 3);
    }

    /// Минимальная фонотека из одного трека и пользователя u1.
    async fn one_track_library(pool: &SqlitePool) {
        sqlx::query("INSERT INTO users (user_id, username, created_at) VALUES ('u1', 'u1', 1)")
            .execute(pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO artists (artist_id, name, created_at) VALUES ('a1', 'French 79', 1)",
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO albums (album_id, artist_id, title, created_at) VALUES ('al1', 'a1', 'Olympic', 1)",
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO tracks (track_id, album_id, artist_id, title, duration_ms, file_path, file_size, created_at)
             VALUES ('t1', 'al1', 'a1', 'Diamond Veins', 240000, '/music/t.flac', 1, 1)",
        )
        .execute(pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn web_plays_are_queued_for_listenbrainz() {
        let pool = crate::db::test_pool().await;
        one_track_library(&pool).await;
        let config = Config::default();

        let play_id = record_start(&pool, "u1", "t1", "web").await.unwrap();
        update_play(&pool, &config, "u1", play_id, 120_000, true)
            .await
            .unwrap();

        let queued: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM scrobbles")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(queued, 1);
        let played_at: i64 =
            sqlx::query_scalar("SELECT played_at FROM scrobbles WHERE user_id = 'u1'")
                .fetch_one(&pool)
                .await
                .unwrap();
        // Время прослушивания — момент старта play-ряда, не «сейчас».
        let started_at: i64 = sqlx::query_scalar("SELECT started_at FROM plays WHERE play_id = ?")
            .bind(play_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(played_at, started_at);

        // Повторный вызов (клиент обновляет позицию) не дублирует:
        // скроббл уже отмечен и очередь не трогается.
        update_play(&pool, &config, "u1", play_id, 200_000, true)
            .await
            .unwrap();
        let queued: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM scrobbles")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(queued, 1);
    }

    #[tokio::test]
    async fn subsonic_plays_are_not_queued_twice() {
        let pool = crate::db::test_pool().await;
        one_track_library(&pool).await;
        let config = Config::default();

        // /rest/scrobble ставит скроббл в очередь сам (см. subsonic::scrobble),
        // update_play для source=subsonic второй раз ставить не должен.
        let play_id = record_start(&pool, "u1", "t1", "subsonic").await.unwrap();
        update_play(&pool, &config, "u1", play_id, 120_000, true)
            .await
            .unwrap();

        let queued: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM scrobbles")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(queued, 0);
        // Но play-ряд отмечен как заскроббленный — история ведётся.
        let scrobbled: i64 = sqlx::query_scalar("SELECT scrobbled FROM plays WHERE play_id = ?")
            .bind(play_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(scrobbled, 1);
    }
}
