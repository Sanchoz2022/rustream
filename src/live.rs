use anyhow::Result;
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet, VecDeque};

use crate::subsonic::song_json;
use crate::ytm::track_json as ytm_track_json;

type SongRow = (
    String,
    String,
    i64,
    i64,
    i64,
    Option<i64>,
    String,
    String,
    i64,
    String,
    String,
    String,
    Option<i64>,
    String,
);

const SONG_SELECT: &str = "SELECT t.track_id, t.title, COALESCE(t.track_number,0), t.duration_ms,
        t.file_size, t.bitrate, t.suffix, t.content_type, t.created_at,
        a.album_id, a.title, ar.name, a.year, ar.artist_id
 FROM tracks t
 JOIN albums a ON a.album_id = t.album_id
 JOIN artists ar ON ar.artist_id = t.artist_id";

fn row_to_json(row: SongRow, starred: bool) -> Value {
    let (
        track_id,
        title,
        track,
        duration,
        size,
        bitrate,
        suffix,
        ctype,
        created,
        album_id,
        album_title,
        artist,
        year,
        artist_id,
    ) = row;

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
        starred,
    )
}

async fn starred_set(db: &SqlitePool, user_id: &str) -> HashSet<String> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT item_id FROM stars WHERE user_id = ? AND item_type = 'track'")
            .bind(user_id)
            .fetch_all(db)
            .await
            .unwrap_or_default();
    rows.into_iter().map(|(id,)| id).collect()
}

async fn disliked_set(db: &SqlitePool, user_id: &str) -> HashSet<String> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT item_id FROM dislikes WHERE user_id = ? AND item_type = 'track'")
            .bind(user_id)
            .fetch_all(db)
            .await
            .unwrap_or_default();
    rows.into_iter().map(|(id,)| id).collect()
}

/// Сколько последних треков держим в кулдауне артиста.
const ARTIST_COOLDOWN: usize = 8;
/// Сколько треков подряд может идти от одного артиста.
const MAX_IN_A_ROW: usize = 2;
/// Вес любимого артиста — в тех же единицах, что и избранное.
const FAVORITE_ARTIST_WEIGHT: f64 = 2.5;
/// Доля YouTube Music в общей ротации.
const YTM_SHARE: f64 = 1.0 / 3.0;
/// Прослушивание короче этого считается скипом.
const SKIP_POSITION_MS: i64 = 30_000;

/// Нормализованный ключ артиста: без регистра, лишних пробелов и хвоста
/// «feat. …». По нему совпадают записи локальной библиотеки и YouTube Music.
pub fn artist_key(artist: &str) -> String {
    let mut value = artist.to_lowercase();
    let mut cut = value.len();
    for needle in ["(", "[", " feat.", " feat ", " ft.", " ft ", " featuring "] {
        if let Some(at) = value.find(needle) {
            cut = cut.min(at);
        }
    }
    value.truncate(cut);
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Ключ дедупликации «артист + название»: один и тот же трек из библиотеки и
/// из YouTube Music схлопывается в одну запись.
pub fn track_key(artist: &str, title: &str) -> String {
    let mut value = title.to_lowercase();
    let mut cut = value.len();
    for needle in ["(", "[", " feat.", " feat ", " ft.", " ft "] {
        if let Some(at) = value.find(needle) {
            cut = cut.min(at);
        }
    }
    value.truncate(cut);
    format!(
        "{}|{}",
        artist_key(artist),
        value.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

#[derive(Debug, Default, Clone)]
pub struct ArtistSignal {
    pub plays: i64,
    pub completions: i64,
    pub skips: i64,
    pub last_played: i64,
}

#[derive(Debug, Default, Clone)]
pub struct TrackSignal {
    pub plays: i64,
    pub completions: i64,
    pub skips: i64,
    pub last_played: i64,
}

#[derive(Debug, Clone)]
pub struct RecentTrack {
    pub artist_key: String,
    pub track_key: String,
    pub at: i64,
}

/// Профиль по всем прослушиваниям: локальная библиотека и YouTube Music
/// сводятся в один набор артистов по нормализованному имени.
#[derive(Debug, Default, Clone)]
pub struct Profile {
    pub artists: HashMap<String, ArtistSignal>,
    pub tracks: HashMap<String, TrackSignal>,
    pub recent: Vec<RecentTrack>,
}

impl Profile {
    fn remember(
        &mut self,
        id: &str,
        artist: &str,
        title: &str,
        completed: i64,
        position_ms: i64,
        started_at: i64,
    ) {
        let skipped = completed == 0 && position_ms < SKIP_POSITION_MS;
        let counted = completed == 1 || position_ms > 0;
        let key = artist_key(artist);

        let track = self.tracks.entry(id.to_string()).or_default();
        if counted {
            track.plays += 1;
        }
        if completed == 1 {
            track.completions += 1;
        }
        if skipped {
            track.skips += 1;
        }
        track.last_played = track.last_played.max(started_at);

        let signal = self.artists.entry(key.clone()).or_default();
        if counted {
            signal.plays += 1;
        }
        if completed == 1 {
            signal.completions += 1;
        }
        if skipped {
            signal.skips += 1;
        }
        signal.last_played = signal.last_played.max(started_at);

        self.recent.push(RecentTrack {
            artist_key: key,
            track_key: track_key(artist, title),
            at: started_at,
        });
    }

    /// Вес артиста в `[0, FAVORITE_ARTIST_WEIGHT]` с экспоненциальным
    /// забыванием: недавние дослушивания весят больше старых и скипов.
    pub fn artist_weight(&self, key: &str, now: i64) -> f64 {
        let top = self
            .artists
            .values()
            .map(|signal| raw_artist_weight(signal, now))
            .fold(0.0, f64::max);
        if top <= 0.0 {
            return 0.0;
        }
        self.artists
            .get(key)
            .map(|signal| raw_artist_weight(signal, now) / top * FAVORITE_ARTIST_WEIGHT)
            .unwrap_or(0.0)
    }

    /// Насколько трек уже знаком: дослушивания поднимают, скипы опускают,
    /// незнакомое получает небольшой бонус на открытие.
    pub fn track_bonus(&self, id: &str, now: i64) -> f64 {
        match self.tracks.get(id) {
            Some(signal) => {
                let age_days = (now - signal.last_played).max(0) as f64 / 86_400.0;
                (signal.completions.min(5) as f64) * 0.5
                    - (signal.skips.min(5) as f64) * 0.8
                    - 12.0 * (-age_days / 10.0).exp()
            }
            None => 0.8,
        }
    }
}

fn raw_artist_weight(signal: &ArtistSignal, now: i64) -> f64 {
    let age_days = (now - signal.last_played).max(0) as f64 / 86_400.0;
    let listens =
        signal.completions as f64 + (signal.plays - signal.completions).max(0) as f64 * 0.35;
    (listens - signal.skips as f64 * 0.6).max(0.0) * (-age_days / 45.0).exp()
}

pub async fn load_profile(db: &SqlitePool, user_id: &str) -> Profile {
    let mut profile = Profile::default();

    let local: Vec<(String, String, String, i64, i64, i64)> = sqlx::query_as(
        "SELECT p.track_id, ar.name, t.title, p.completed, p.position_ms, p.started_at
         FROM plays p
         JOIN tracks t ON t.track_id = p.track_id
         JOIN artists ar ON ar.artist_id = t.artist_id
         WHERE p.user_id = ?",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let ytm: Vec<(String, String, String, i64, i64, i64)> = sqlx::query_as(&format!(
        "SELECT p.track_id, y.artist, y.title, p.completed, p.position_ms, p.started_at
         FROM plays p
         JOIN ytm_tracks y ON p.track_id = '{}' || y.video_id
         WHERE p.user_id = ?",
        crate::ytm::ID_PREFIX
    ))
    .bind(user_id)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    for (id, artist, title, completed, position_ms, started_at) in local.into_iter().chain(ytm) {
        profile.remember(&id, &artist, &title, completed, position_ms, started_at);
    }

    profile
        .recent
        .sort_by_key(|track| std::cmp::Reverse(track.at));
    profile.recent.truncate(30);
    profile
}

/// Кандидат в очередь: локальный трек или трек из теневой БД YouTube Music.
enum Payload {
    Local(Box<SongRow>),
    Ytm(Value),
}

pub struct Candidate {
    pub artist_key: String,
    pub track_key: String,
    pub score: f64,
    payload: Payload,
}

impl Candidate {
    fn into_json(self, starred: &HashSet<String>) -> Value {
        match self.payload {
            Payload::Local(row) => {
                let row = *row;
                let starred = starred.contains(&row.0);
                row_to_json(row, starred)
            }
            Payload::Ytm(track) => track,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Selection {
    pub cooldown: usize,
    pub max_in_a_row: usize,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            cooldown: ARTIST_COOLDOWN,
            max_in_a_row: MAX_IN_A_ROW,
        }
    }
}

fn accept(
    candidate: &Candidate,
    window: &VecDeque<String>,
    picked: &[Candidate],
    opts: &Selection,
) -> bool {
    if window.contains(&candidate.artist_key) {
        return false;
    }
    let tail_same = picked
        .iter()
        .rev()
        .take(opts.max_in_a_row)
        .take_while(|other| other.artist_key == candidate.artist_key)
        .count();
    tail_same < opts.max_in_a_row
}

fn accept_candidate(
    picked: &mut Vec<Candidate>,
    window: &mut VecDeque<String>,
    seen: &mut HashSet<String>,
    candidate: Candidate,
    opts: &Selection,
) {
    window.push_back(candidate.artist_key.clone());
    while window.len() > opts.cooldown {
        window.pop_front();
    }
    seen.insert(candidate.track_key.clone());
    picked.push(candidate);
}

/// Отбор из уже упорядоченного списка: кулдаун артиста, дедупликация по
/// «артист+название» и не больше двух треков подряд от одного исполнителя.
/// Если материала не хватает, жёсткие ограничения уступают место выдаче.
pub fn select_tracks(
    ordered: Vec<Candidate>,
    count: usize,
    opts: &Selection,
    recent: &[RecentTrack],
) -> Vec<Candidate> {
    let mut window: VecDeque<String> = recent
        .iter()
        .take(opts.cooldown)
        .map(|track| track.artist_key.clone())
        .collect();
    let mut seen: HashSet<String> = recent
        .iter()
        .take(opts.cooldown)
        .map(|track| track.track_key.clone())
        .collect();

    let mut picked = Vec::with_capacity(count);
    let mut deferred = Vec::new();
    for candidate in ordered {
        if picked.len() >= count {
            break;
        }
        if seen.contains(&candidate.track_key) {
            continue;
        }
        if !accept(&candidate, &window, &picked, opts) {
            deferred.push(candidate);
            continue;
        }
        accept_candidate(&mut picked, &mut window, &mut seen, candidate, opts);
    }
    for candidate in deferred {
        if picked.len() >= count {
            break;
        }
        if seen.contains(&candidate.track_key) {
            continue;
        }
        accept_candidate(&mut picked, &mut window, &mut seen, candidate, opts);
    }
    picked
}

async fn local_candidates(
    db: &SqlitePool,
    profile: &Profile,
    starred: &HashSet<String>,
    disliked: &HashSet<String>,
    now: i64,
) -> Vec<Candidate> {
    let rows: Vec<SongRow> = sqlx::query_as(SONG_SELECT)
        .fetch_all(db)
        .await
        .unwrap_or_default();

    let mut out: Vec<Candidate> = rows
        .into_iter()
        .filter(|row| !disliked.contains(&row.0))
        .map(|row| {
            let mut score: f64 = rand::random::<f64>() * 2.0;
            if starred.contains(&row.0) {
                score += 5.0;
            }
            score += profile.artist_weight(&artist_key(&row.11), now);
            score += profile.track_bonus(&row.0, now);
            Candidate {
                artist_key: artist_key(&row.11),
                track_key: track_key(&row.11, &row.1),
                score,
                payload: Payload::Local(Box::new(row)),
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// Сырые написания артистов, которые профиль считает любимыми: ключ считается
/// в Rust, поэтому «Feat.» и регистр не мешают совпадению.
async fn profile_artist_names(
    db: &SqlitePool,
    profile: &Profile,
    now: i64,
    limit: usize,
) -> Vec<String> {
    let mut ranked: Vec<(String, f64)> = profile
        .artists
        .iter()
        .map(|(key, signal)| (key.clone(), raw_artist_weight(signal, now)))
        .filter(|(_, weight)| *weight > 0.0)
        .collect();
    if ranked.is_empty() {
        return Vec::new();
    }
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let wanted: HashSet<String> = ranked.into_iter().take(limit).map(|(key, _)| key).collect();

    let names: Vec<(String,)> = sqlx::query_as("SELECT DISTINCT artist FROM ytm_tracks")
        .fetch_all(db)
        .await
        .unwrap_or_default();
    names
        .into_iter()
        .map(|(name,)| name)
        .filter(|name| wanted.contains(&artist_key(name)))
        .collect()
}

/// Случайная выборка по первичному ключу от случайной точки: без сортировки
/// всей таблицы.
async fn random_ytm_sample(
    db: &SqlitePool,
    limit: i64,
) -> Vec<(String, String, String, String, i64)> {
    if limit <= 0 {
        return Vec::new();
    }
    let anchor = format!("{:08x}", rand::random::<u32>());
    let mut rows: Vec<(String, String, String, String, i64)> = sqlx::query_as(
        "SELECT video_id, title, artist, album, duration_ms
         FROM ytm_tracks
         WHERE video_id >= ? ORDER BY video_id LIMIT ?",
    )
    .bind(&anchor)
    .bind(limit)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    if (rows.len() as i64) < limit {
        let tail: Vec<(String, String, String, String, i64)> = sqlx::query_as(
            "SELECT video_id, title, artist, album, duration_ms
             FROM ytm_tracks ORDER BY video_id LIMIT ?",
        )
        .bind(limit - rows.len() as i64)
        .fetch_all(db)
        .await
        .unwrap_or_default();
        rows.extend(tail);
    }
    rows
}

/// Кандидаты YouTube Music: то, что профиль уже знает, плюс случайная
/// выборка для открытий. Вся таблица никогда не сортируется.
async fn ytm_candidates(
    db: &SqlitePool,
    profile: &Profile,
    starred: &HashSet<String>,
    disliked: &HashSet<String>,
    now: i64,
) -> Vec<Candidate> {
    let mut out = Vec::new();
    let mut keys: HashSet<String> = HashSet::new();
    let mut push = |row: (String, String, String, String, i64)| {
        let (video_id, title, artist, album, duration_ms) = row;
        let id = format!("{}{video_id}", crate::ytm::ID_PREFIX);
        if disliked.contains(&id) {
            return;
        }
        let key = track_key(&artist, &title);
        if !keys.insert(key.clone()) {
            return;
        }
        let mut score: f64 = rand::random::<f64>() * 2.6 + 0.6;
        if starred.contains(&id) {
            score += 5.0;
        }
        score += profile.artist_weight(&artist_key(&artist), now);
        score += profile.track_bonus(&id, now);
        out.push(Candidate {
            artist_key: artist_key(&artist),
            track_key: key,
            score,
            payload: Payload::Ytm(ytm_track_json(
                &video_id,
                &title,
                &artist,
                &album,
                duration_ms,
                starred.contains(&id),
                now,
                None,
                None,
                None,
            )),
        });
    };

    for name in profile_artist_names(db, profile, now, 8).await {
        let rows: Vec<(String, String, String, String, i64)> = sqlx::query_as(
            "SELECT video_id, title, artist, album, duration_ms
             FROM ytm_tracks WHERE artist = ?
             ORDER BY last_used_at DESC LIMIT 40",
        )
        .bind(&name)
        .fetch_all(db)
        .await
        .unwrap_or_default();
        for row in rows {
            push(row);
        }
    }

    for row in random_ytm_sample(db, 120).await {
        push(row);
    }
    drop(push);

    out.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// Вероятностная ротация: каждый слот — независимый бросок, а не жёсткое
/// «каждый третий»; пустой источник молча отдаёт свою долю другому.
fn rotate_sources(local: Vec<Candidate>, ytm: Vec<Candidate>, share: f64) -> Vec<Candidate> {
    let mut local = local.into_iter().peekable();
    let mut ytm = ytm.into_iter().peekable();
    let mut ordered = Vec::new();
    loop {
        let has_local = local.peek().is_some();
        let has_ytm = ytm.peek().is_some();
        if !has_local && !has_ytm {
            break;
        }
        let take_ytm = if !has_ytm {
            false
        } else if !has_local {
            true
        } else {
            rand::random::<f64>() < share
        };
        match if take_ytm { ytm.next() } else { local.next() } {
            Some(candidate) => ordered.push(candidate),
            None => break,
        }
    }
    ordered
}

/// Персональная волна: профиль по всем прослушиваниям, кулдаун артиста и
/// дедупликация по «артист+название», вероятностная ротация локальной
/// библиотеки и YouTube Music.
pub async fn live_queue(db: &SqlitePool, user_id: &str, count: i64) -> Result<Vec<Value>> {
    let count = count.clamp(1, 100) as usize;
    let now = chrono::Utc::now().timestamp();
    let star_map = starred_set(db, user_id).await;
    let disliked = disliked_set(db, user_id).await;
    let profile = load_profile(db, user_id).await;

    let mut local = local_candidates(db, &profile, &star_map, &disliked, now).await;
    let mut ytm = ytm_candidates(db, &profile, &star_map, &disliked, now).await;
    let surplus = (count * 4).max(count);
    local.truncate(surplus);
    ytm.truncate(surplus);

    let ordered = rotate_sources(local, ytm, YTM_SHARE);
    let picked = select_tracks(ordered, count, &Selection::default(), &profile.recent);
    Ok(picked
        .into_iter()
        .map(|candidate| candidate.into_json(&star_map))
        .collect())
}

pub async fn mixes(db: &SqlitePool, user_id: &str) -> Result<Value> {
    let star_map = starred_set(db, user_id).await;
    let disliked = disliked_set(db, user_id).await;

    let favorites: Vec<SongRow> = sqlx::query_as(&format!(
        "{} WHERE t.track_id IN (SELECT item_id FROM stars WHERE user_id = ? AND item_type = 'track')
         ORDER BY RANDOM() LIMIT 40",
        SONG_SELECT
    ))
    .bind(user_id)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let recent: Vec<SongRow> = sqlx::query_as(&format!(
        "{} WHERE t.album_id IN (
             SELECT t2.album_id FROM tracks t2
             JOIN albums a2 ON a2.album_id = t2.album_id
             WHERE a2.created_at >= ?
             GROUP BY t2.album_id
             ORDER BY a2.created_at DESC LIMIT 8
         )
         ORDER BY RANDOM() LIMIT 40",
        SONG_SELECT
    ))
    .bind(chrono::Utc::now().timestamp() - 60 * 60 * 24 * 180)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let top_rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT t.track_id, COUNT(*) AS plays
         FROM plays p JOIN tracks t ON t.track_id = p.track_id
         WHERE p.user_id = ? AND (p.position_ms > 0 OR p.completed = 1)
         GROUP BY t.track_id ORDER BY plays DESC LIMIT 40",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let mut top = Vec::new();
    for (track_id, _) in top_rows {
        if let Ok(Some(row)) =
            sqlx::query_as::<_, SongRow>(&format!("{} WHERE t.track_id = ?", SONG_SELECT))
                .bind(&track_id)
                .fetch_optional(db)
                .await
        {
            top.push(row);
        }
    }

    let build = |rows: Vec<SongRow>| -> Vec<Value> {
        rows.into_iter()
            .filter(|row| !disliked.contains(&row.0))
            .map(|row| {
                let starred = star_map.contains(&row.0);
                row_to_json(row, starred)
            })
            .collect()
    };

    Ok(json!({
        "mixes": [
            {
                "id": "favorites",
                "title": "Избранное",
                "subtitle": "Треки, которые вы отметили сердечком",
                "tracks": build(favorites)
            },
            {
                "id": "recent",
                "title": "Новинки",
                "subtitle": "Свежие альбомы библиотеки",
                "tracks": build(recent)
            },
            {
                "id": "top",
                "title": "Часто играет",
                "subtitle": "Основано на вашей истории",
                "tracks": build(top)
            }
        ]
    }))
}

/// Basic listening statistics for the current user.
pub async fn user_stats(db: &SqlitePool, user_id: &str) -> Result<Value> {
    let total_plays: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM plays
         WHERE user_id = ? AND (position_ms > 0 OR completed = 1)",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
    .unwrap_or(0);

    let listened_ms: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(
             CASE WHEN completed = 1 THEN duration_ms
                  WHEN position_ms > 0 THEN position_ms
                  ELSE 0 END
         ), 0)
         FROM plays WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
    .unwrap_or(0);

    let top_artists: Vec<(String, i64)> = sqlx::query_as(
        "SELECT ar.name, COUNT(*) AS plays
         FROM plays p
         JOIN tracks t ON t.track_id = p.track_id
         JOIN artists ar ON ar.artist_id = t.artist_id
         WHERE p.user_id = ? AND (p.position_ms > 0 OR p.completed = 1)
         GROUP BY ar.artist_id ORDER BY plays DESC LIMIT 5",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let top_tracks: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT t.track_id, t.title, ar.name, COUNT(*) AS plays
         FROM plays p
         JOIN tracks t ON t.track_id = p.track_id
         JOIN artists ar ON ar.artist_id = t.artist_id
         WHERE p.user_id = ? AND (p.position_ms > 0 OR p.completed = 1)
         GROUP BY t.track_id ORDER BY plays DESC LIMIT 10",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let recent: Vec<SongRow> = sqlx::query_as(&format!(
        "{} JOIN (
             SELECT track_id, MAX(started_at) AS last_played
             FROM plays WHERE user_id = ? GROUP BY track_id
             ORDER BY last_played DESC LIMIT 12
         ) r ON r.track_id = t.track_id ORDER BY r.last_played DESC",
        SONG_SELECT
    ))
    .bind(user_id)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let star_map = starred_set(db, user_id).await;
    let likes: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM stars WHERE user_id = ? AND item_type = 'track'")
            .bind(user_id)
            .fetch_one(db)
            .await
            .unwrap_or(0);
    let dislikes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM dislikes WHERE user_id = ? AND item_type = 'track'",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
    .unwrap_or(0);

    let by_day: Vec<(String, i64)> = sqlx::query_as(
        "SELECT date(started_at, 'unixepoch', 'localtime') AS day,
                COALESCE(SUM(CASE WHEN completed = 1 THEN duration_ms ELSE position_ms END), 0)
         FROM plays
         WHERE user_id = ? AND started_at >= ?
         GROUP BY day ORDER BY day",
    )
    .bind(user_id)
    .bind(chrono::Utc::now().timestamp() - 60 * 60 * 24 * 14)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    let top_genres: Vec<(String, i64)> = sqlx::query_as(
        "SELECT COALESCE(NULLIF(a.genre, ''), 'Без жанра') AS genre, COUNT(*) AS plays
         FROM plays p
         JOIN tracks t ON t.track_id = p.track_id
         JOIN albums a ON a.album_id = t.album_id
         WHERE p.user_id = ? AND (p.position_ms > 0 OR p.completed = 1)
         GROUP BY genre ORDER BY plays DESC LIMIT 6",
    )
    .bind(user_id)
    .fetch_all(db)
    .await
    .unwrap_or_default();

    Ok(json!({
        "plays": total_plays,
        "listenedMs": listened_ms,
        "likes": likes,
        "dislikes": dislikes,
        "byDay": by_day
            .into_iter()
            .map(|(day, ms)| json!({ "day": day, "ms": ms }))
            .collect::<Vec<_>>(),
        "topGenres": top_genres
            .into_iter()
            .map(|(genre, plays)| json!({ "name": genre, "plays": plays }))
            .collect::<Vec<_>>(),
        "topArtists": top_artists
            .into_iter()
            .map(|(name, plays)| json!({ "name": name, "plays": plays }))
            .collect::<Vec<_>>(),
        "topTracks": top_tracks
            .into_iter()
            .map(|(id, title, artist, plays)| json!({
                "id": id, "title": title, "artist": artist, "plays": plays
            }))
            .collect::<Vec<_>>(),
        "recent": recent
            .into_iter()
            .map(|row| {
                let starred = star_map.contains(&row.0);
                row_to_json(row, starred)
            })
            .collect::<Vec<_>>()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn seed_local(db: &SqlitePool, count: i64) {
        sqlx::query("INSERT INTO artists (artist_id, name, created_at) VALUES ('a1', 'Local', 0)")
            .execute(db)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO albums (album_id, artist_id, title, track_count, duration_ms, created_at)
             VALUES ('al1', 'a1', 'Album', ?1, 600000, 0)",
        )
        .bind(count)
        .execute(db)
        .await
        .unwrap();
        for index in 0..count {
            sqlx::query(
                "INSERT INTO tracks
                     (track_id, album_id, artist_id, title, track_number, duration_ms,
                      file_path, file_size, created_at)
                 VALUES (?1, 'al1', 'a1', ?2, ?3, 180000, ?4, 1000, 0)",
            )
            .bind(format!("t{index}"))
            .bind(format!("Local {index}"))
            .bind(index)
            .bind(format!("/music/{index}.flac"))
            .execute(db)
            .await
            .unwrap();
        }
    }

    async fn seed_ytm(db: &SqlitePool, count: i64) {
        // Теневая БД метаданных общая — пользователь передаётся только в
        // вызов live_queue.
        for index in 0..count {
            sqlx::query(
                "INSERT INTO ytm_tracks
                     (video_id, title, artist, album, duration_ms,
                      thumbnail, created_at, last_used_at)
                 VALUES (?1, ?2, 'YT artist', 'YT album', 200000, '', 0, ?3)",
            )
            .bind(format!("vid{index}"))
            .bind(format!("YT {index}"))
            .bind(index)
            .execute(db)
            .await
            .unwrap();
        }
    }

    #[tokio::test]
    async fn live_queue_mixes_youtube_tracks_with_the_library() {
        let db = crate::db::test_pool().await;
        seed_local(&db, 6).await;
        seed_ytm(&db, 4).await;

        let queue = live_queue(&db, "u1", 9).await.unwrap();
        let ids: Vec<&str> = queue
            .iter()
            .filter_map(|track| track.get("id").and_then(Value::as_str))
            .collect();

        assert_eq!(ids.len(), 9);
        assert!(
            ids.iter().any(|id| id.starts_with(crate::ytm::ID_PREFIX)),
            "YouTube tracks missing from Live: {ids:?}"
        );
        assert!(ids.iter().any(|id| id.starts_with('t')), "local: {ids:?}");

        let mut unique = ids.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), ids.len(), "duplicates: {ids:?}");
    }

    async fn seed_artist(db: &SqlitePool, artist_id: &str, name: &str, count: i64) {
        sqlx::query("INSERT INTO artists (artist_id, name, created_at) VALUES (?1, ?2, 0)")
            .bind(artist_id)
            .bind(name)
            .execute(db)
            .await
            .unwrap();
        let album_id = format!("{artist_id}-album");
        sqlx::query(
            "INSERT INTO albums (album_id, artist_id, title, track_count, duration_ms, created_at)
             VALUES (?1, ?2, ?3, ?4, 600000, 0)",
        )
        .bind(&album_id)
        .bind(artist_id)
        .bind(format!("{name} album"))
        .bind(count)
        .execute(db)
        .await
        .unwrap();
        for index in 0..count {
            sqlx::query(
                "INSERT INTO tracks
                     (track_id, album_id, artist_id, title, track_number, duration_ms,
                      file_path, file_size, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 180000, ?6, 1000, 0)",
            )
            .bind(format!("{artist_id}{index}"))
            .bind(&album_id)
            .bind(artist_id)
            .bind(format!("{name} {index}"))
            .bind(index)
            .bind(format!("/music/{artist_id}{index}.flac"))
            .execute(db)
            .await
            .unwrap();
        }
    }

    async fn seed_play(
        db: &SqlitePool,
        user_id: &str,
        track_id: &str,
        completed: i64,
        position_ms: i64,
        started_at: i64,
    ) {
        sqlx::query(
            "INSERT INTO plays
                 (user_id, track_id, started_at, position_ms, duration_ms, completed, scrobbled, source)
             VALUES (?1, ?2, ?3, ?4, 200000, ?5, 0, 'test')",
        )
        .bind(user_id)
        .bind(track_id)
        .bind(started_at)
        .bind(position_ms)
        .bind(completed)
        .execute(db)
        .await
        .unwrap();
    }

    #[test]
    fn artist_key_normalises_feat_and_case() {
        assert_eq!(artist_key("The Weeknd feat. Daft Punk"), "the weeknd");
        assert_eq!(artist_key("  ПСИХЕЯ  "), "психея");
        assert_eq!(artist_key("AC/DC"), "ac/dc");
        assert_eq!(artist_key("Earth, Wind & Fire"), "earth, wind & fire");
    }

    #[test]
    fn track_key_deduplicates_remasters_and_sources() {
        assert_eq!(
            track_key("Artist", "Song (Remastered 2011)"),
            track_key("ARTIST ", "song")
        );
        assert_ne!(track_key("Artist", "Song"), track_key("Artist", "Other"));
    }

    #[tokio::test]
    async fn profile_counts_youtube_plays_and_merges_artists() {
        let db = crate::db::test_pool().await;
        seed_local(&db, 2).await;
        seed_ytm(&db, 2).await;
        seed_play(&db, "u", "t0", 1, 180000, 1_000).await;
        seed_play(&db, "u", "ytm-vid0", 1, 200000, 2_000).await;
        seed_play(&db, "u", "ytm-vid1", 0, 5_000, 3_000).await;

        let profile = load_profile(&db, "u").await;
        assert_eq!(profile.tracks["t0"].completions, 1);
        assert_eq!(profile.tracks["ytm-vid0"].completions, 1);
        assert_eq!(profile.tracks["ytm-vid1"].skips, 1);
        assert_eq!(profile.tracks["ytm-vid1"].plays, 1);
        assert_eq!(profile.artists["yt artist"].plays, 2);
        assert_eq!(profile.artists["yt artist"].completions, 1);
        assert_eq!(profile.recent.len(), 3);
        assert_eq!(profile.recent[0].track_key, track_key("YT artist", "YT 1"));
    }

    #[tokio::test]
    async fn favourites_cap_the_artist_weight() {
        let db = crate::db::test_pool().await;
        seed_local(&db, 1).await;
        for index in 0..20 {
            seed_play(&db, "u", "t0", 1, 180000, 10_000 + index).await;
        }
        let mut profile = load_profile(&db, "u").await;
        profile.artists.entry("other".into()).or_default().plays = 1;
        let other = profile.artists.get_mut("other").unwrap();
        other.completions = 1;
        other.last_played = 10_000;

        let now = 20_000;
        assert!((profile.artist_weight("local", now) - FAVORITE_ARTIST_WEIGHT).abs() < 1e-9);
        assert!(profile.artist_weight("other", now) < FAVORITE_ARTIST_WEIGHT);
        assert_eq!(profile.artist_weight("missing", now), 0.0);
    }

    #[tokio::test]
    async fn live_queue_keeps_artists_apart() {
        let db = crate::db::test_pool().await;
        for index in 0..10 {
            seed_artist(&db, &format!("ar{index}"), &format!("Artist {index}"), 5).await;
        }

        let queue = live_queue(&db, "u", 12).await.unwrap();
        assert_eq!(queue.len(), 12);
        let artists: Vec<String> = queue
            .iter()
            .map(|track| artist_key(track["artist"].as_str().unwrap_or_default()))
            .collect();
        for window in artists.windows(ARTIST_COOLDOWN + 1) {
            let mut unique = window.to_vec();
            unique.sort();
            unique.dedup();
            assert_eq!(
                unique.len(),
                window.len(),
                "артист повторился в кулдауне: {artists:?}"
            );
        }
    }

    #[tokio::test]
    async fn live_queue_deduplicates_same_song_from_both_sources() {
        let db = crate::db::test_pool().await;
        seed_artist(&db, "a1", "Same artist", 1).await;
        seed_artist(&db, "a2", "Other", 3).await;
        sqlx::query(
            "INSERT INTO ytm_tracks
                 (video_id, title, artist, album, duration_ms, thumbnail, created_at, last_used_at)
             VALUES ('vid0', 'Same artist 0', 'Same artist', 'YT', 200000, '', 0, 0)",
        )
        .execute(&db)
        .await
        .unwrap();

        let queue = live_queue(&db, "u", 4).await.unwrap();
        let wanted = track_key("Same artist", "Same artist 0");
        let copies = queue
            .iter()
            .filter(|track| {
                track_key(
                    track["artist"].as_str().unwrap_or_default(),
                    track["title"].as_str().unwrap_or_default(),
                ) == wanted
            })
            .count();
        assert_eq!(copies, 1, "дубликат из двух источников: {queue:#?}");
    }

    #[tokio::test]
    async fn live_queue_works_with_youtube_tracks_only() {
        let db = crate::db::test_pool().await;
        seed_ytm(&db, 3).await;

        let queue = live_queue(&db, "u2", 5).await.unwrap();
        assert_eq!(queue.len(), 3);
        for track in &queue {
            assert!(track["id"]
                .as_str()
                .unwrap()
                .starts_with(crate::ytm::ID_PREFIX));
            assert_eq!(track["source"], "ytm");
        }
    }
}
