use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::RwLock;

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
    pub id: String,
    pub artist_key: String,
    pub track_key: String,
    pub genre: Option<String>,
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
    genres: &HashMap<String, String>,
    ranking: &Ranking,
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
            let mut score: f64 = rand::random::<f64>() * ranking.jitter;
            if starred.contains(&row.0) {
                score += ranking.star;
            }
            score += profile.artist_weight(&artist_key(&row.11), now);
            score += profile.track_bonus(&row.0, now);
            Candidate {
                id: row.0.clone(),
                artist_key: artist_key(&row.11),
                track_key: track_key(&row.11, &row.1),
                genre: genres.get(&row.0).cloned(),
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

/// Жанр альбома по треку — для жанровых весов сессии.
async fn local_genres(db: &SqlitePool) -> HashMap<String, String> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT t.track_id, al.genre
         FROM tracks t JOIN albums al ON al.album_id = t.album_id
         WHERE al.genre IS NOT NULL AND TRIM(al.genre) != ''",
    )
    .fetch_all(db)
    .await
    .unwrap_or_default();
    rows.into_iter().collect()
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
    ranking: &Ranking,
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
        let mut score: f64 = rand::random::<f64>() * (ranking.jitter + 0.6) + 0.6;
        if starred.contains(&id) {
            score += ranking.star;
        }
        score += profile.artist_weight(&artist_key(&artist), now);
        score += profile.track_bonus(&id, now);
        out.push(Candidate {
            id: id.clone(),
            artist_key: artist_key(&artist),
            track_key: key,
            genre: None,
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

/// Доли источников в волне. Недоступный источник не ломает выдачу: его доля
/// при каждом броске уходит тем, у кого есть материал.
#[derive(Debug, Clone)]
pub struct SourcePlan {
    pub library: f64,
    pub forgotten: f64,
    pub ytm_radio: f64,
    pub listenbrainz: f64,
    pub explore: f64,
}

impl SourcePlan {
    fn for_mode(mode: Mode) -> Self {
        match mode {
            Mode::Familiar => Self {
                library: 0.5,
                forgotten: 0.2,
                ytm_radio: 0.1,
                listenbrainz: 0.1,
                explore: 0.1,
            },
            Mode::Mixed => Self {
                library: 0.35,
                forgotten: 0.15,
                ytm_radio: 0.2,
                listenbrainz: 0.15,
                explore: 0.15,
            },
            Mode::Discover => Self {
                library: 0.1,
                forgotten: 0.05,
                ytm_radio: 0.3,
                listenbrainz: 0.25,
                explore: 0.3,
            },
            Mode::Popular => Self {
                library: 0.3,
                forgotten: 0.1,
                ytm_radio: 0.3,
                listenbrainz: 0.2,
                explore: 0.1,
            },
        }
    }
}

/// Доли режима с переопределением из `[live.<mode>]`: незаданное поле
/// остаётся дефолтным.
fn plan_for(mode: Mode, live: Option<&crate::config::LiveConfig>) -> SourcePlan {
    let mut plan = SourcePlan::for_mode(mode);
    if let Some(shares) = live.and_then(|live| live.shares(mode.as_str())) {
        if let Some(value) = shares.library {
            plan.library = value.max(0.0);
        }
        if let Some(value) = shares.forgotten {
            plan.forgotten = value.max(0.0);
        }
        if let Some(value) = shares.ytm_radio {
            plan.ytm_radio = value.max(0.0);
        }
        if let Some(value) = shares.listenbrainz {
            plan.listenbrainz = value.max(0.0);
        }
        if let Some(value) = shares.explore {
            plan.explore = value.max(0.0);
        }
    }
    plan
}

/// Терпимость режима к скипам: familiar расстаётся с артистом быстро,
/// discover — только если скипают настойчиво.
fn ranking_for(mode: Mode) -> Ranking {
    let mut ranking = Ranking::default();
    match mode {
        Mode::Familiar => {
            ranking.skip_streak_limit = 2;
            ranking.exclude_emissions = 30;
        }
        Mode::Discover => {
            ranking.skip_streak_limit = 4;
            ranking.exclude_emissions = 10;
        }
        Mode::Mixed | Mode::Popular => {}
    }
    ranking
}

#[derive(Default)]
struct SourcePool {
    library: Vec<Candidate>,
    forgotten: Vec<Candidate>,
    ytm_radio: Vec<Candidate>,
    listenbrainz: Vec<Candidate>,
    explore: Vec<Candidate>,
}

impl SourcePool {
    /// Источники с долями и семьями для chain_tracks.
    fn chained(self, plan: &SourcePlan) -> Vec<(Vec<Candidate>, f64, Family)> {
        vec![
            (self.ytm_radio, plan.ytm_radio, Family::Radio),
            (self.listenbrainz, plan.listenbrainz, Family::Similar),
            (self.library, plan.library, Family::Library),
            (self.forgotten, plan.forgotten, Family::Forgotten),
            (self.explore, plan.explore, Family::Explore),
        ]
    }

    fn lists(&mut self) -> [&mut Vec<Candidate>; 5] {
        [
            &mut self.library,
            &mut self.forgotten,
            &mut self.ytm_radio,
            &mut self.listenbrainz,
            &mut self.explore,
        ]
    }

    fn truncate(&mut self, limit: usize) {
        for list in self.lists() {
            list.truncate(limit);
        }
    }

    fn dedupe(&mut self) {
        let mut seen: HashSet<String> = HashSet::new();
        for list in self.lists() {
            list.retain(|candidate| seen.insert(candidate.track_key.clone()));
        }
    }
}

/// Взвешенная ротация по долям: пустой источник просто выпадает из броска.
fn rotate_weighted(sources: Vec<(Vec<Candidate>, f64)>) -> Vec<Candidate> {
    let mut queues: Vec<(VecDeque<Candidate>, f64)> = sources
        .into_iter()
        .map(|(list, share)| (VecDeque::from(list), share.max(0.0)))
        .collect();
    let mut ordered = Vec::new();
    loop {
        let total: f64 = queues
            .iter()
            .filter(|(queue, _)| !queue.is_empty())
            .map(|(_, share)| *share)
            .sum();
        if total <= 0.0 {
            let Some((queue, _)) = queues.iter_mut().find(|(queue, _)| !queue.is_empty()) else {
                break;
            };
            if let Some(candidate) = queue.pop_front() {
                ordered.push(candidate);
            }
            continue;
        }
        let mut roll = rand::random::<f64>() * total;
        let mut chosen = None;
        for (index, (queue, share)) in queues.iter().enumerate() {
            if queue.is_empty() {
                continue;
            }
            chosen = Some(index);
            if roll <= *share {
                break;
            }
            roll -= *share;
        }
        let Some(index) = chosen else {
            break;
        };
        if let Some(candidate) = queues[index].0.pop_front() {
            ordered.push(candidate);
        }
    }
    ordered
}

/// Семья источника: кандидаты одной семьи собраны вокруг одного сида или
/// одного круга артистов, поэтому поток предпочитает не выпрыгивать из неё.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Family {
    Radio,
    Similar,
    Library,
    Forgotten,
    Explore,
}

/// Бонусы непрерывности — в тех же единицах, что и score кандидата.
const SAME_ARTIST_BONUS: f64 = 3.0;
const SAME_GENRE_BONUS: f64 = 2.0;
const SAME_FAMILY_BONUS: f64 = 1.2;
/// Вес обычного score рядом с близостью: любимое перевешивает экзотику того же
/// жанра, но не разрывает поток ради случайного трека.
const CHAIN_SCORE: f64 = 0.12;
/// Источник сверх своей квоты уступает любому, кто ещё в квоте, но не выпадает
/// совсем — иначе короткая порция не набиралась бы.
const QUOTA_PENALTY: f64 = 10.0;
/// Сколько подряд выбранных треков держат один жанр: после трёх бонус гаснет,
/// и поток уходит в соседний жанр — микс без однообразия.
const MAX_GENRE_RUN: usize = 3;
/// Толчок в сторону после затянувшегося жанра: перевешивает гаснущий бонус
/// соседнего жанра, чтобы поток не залипал.
const DIFFERENT_GENRE_BONUS: f64 = 0.6;

struct Lane {
    queue: VecDeque<Candidate>,
    family: Family,
    share: f64,
    quota: usize,
}

/// Место в потоке: артист, жанр и семья последнего выданного трека.
#[derive(Default, Clone)]
struct StreamPos {
    artist: Option<String>,
    genre: Option<String>,
    family: Option<Family>,
    /// Сколько подряд треков уже держат `genre`.
    genre_run: usize,
}

impl StreamPos {
    /// Насколько трек продолжает предыдущий. Ноль — поток прыгает.
    fn proximity(&self, candidate: &Candidate, family: Family) -> f64 {
        let mut bonus = 0.0;
        if let Some(artist) = self.artist.as_deref() {
            if candidate.artist_key == artist {
                bonus += SAME_ARTIST_BONUS;
            }
        }
        if let (Some(genre), Some(other)) = (self.genre.as_deref(), candidate.genre.as_deref()) {
            if genre == other {
                if self.genre_run < MAX_GENRE_RUN {
                    let decay = 1.0 - self.genre_run as f64 / MAX_GENRE_RUN as f64;
                    bonus += SAME_GENRE_BONUS * decay;
                }
            } else if self.genre_run >= MAX_GENRE_RUN {
                bonus += DIFFERENT_GENRE_BONUS;
            }
        }
        if self.family == Some(family) {
            bonus += SAME_FAMILY_BONUS;
        }
        bonus
    }

    fn advance(&mut self, candidate: &Candidate, family: Family) {
        self.genre_run = match (&self.genre, &candidate.genre) {
            (Some(previous), Some(next)) if previous == next => self.genre_run + 1,
            _ => 0,
        };
        self.artist = Some(candidate.artist_key.clone());
        self.genre = candidate.genre.clone();
        self.family = Some(family);
    }
}

/// Квоты порции: доля источника × count, остаток от округления — по большей
/// дробной части, но не больше, чем у источника есть треков.
fn assign_quotas(lanes: &mut [Lane], count: usize) {
    let total: f64 = lanes.iter().map(|lane| lane.share).sum();
    if total <= 0.0 || count == 0 {
        return;
    }
    let mut assigned = 0usize;
    let mut fractions: Vec<(usize, f64)> = Vec::with_capacity(lanes.len());
    for (index, lane) in lanes.iter_mut().enumerate() {
        let exact = lane.share / total * count as f64;
        let base = exact.floor() as usize;
        lane.quota = base.min(lane.queue.len());
        assigned += lane.quota;
        fractions.push((index, exact - base as f64));
    }
    fractions.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (index, _) in fractions {
        if assigned >= count {
            break;
        }
        if lanes[index].quota < lanes[index].queue.len() {
            lanes[index].quota += 1;
            assigned += 1;
        }
    }
}

/// Поток вместо круга источников: доли режима задают, сколько треков даёт
/// каждый источник за порцию, а порядок выбирается жадно — каждый следующий
/// трек ближе к предыдущему по артисту, жанру и семье.
fn chain_tracks(
    sources: Vec<(Vec<Candidate>, f64, Family)>,
    count: usize,
    opts: &Selection,
    recent: &[RecentTrack],
    anchor: &StreamPos,
) -> Vec<Candidate> {
    let mut lanes: Vec<Lane> = sources
        .into_iter()
        .filter(|(list, share, _)| !list.is_empty() && *share > 0.0)
        .map(|(list, share, family)| Lane {
            queue: VecDeque::from(list),
            family,
            share,
            quota: 0,
        })
        .collect();
    assign_quotas(&mut lanes, count);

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

    let mut pos = anchor.clone();
    let mut picked: Vec<Candidate> = Vec::with_capacity(count);
    while picked.len() < count {
        let mut best: Option<(usize, usize, f64)> = None;
        for (lane_index, lane) in lanes.iter().enumerate() {
            let in_quota = lane.quota > 0;
            for (offset, candidate) in lane.queue.iter().enumerate() {
                if seen.contains(&candidate.track_key) {
                    continue;
                }
                if !accept(candidate, &window, &picked, opts) {
                    continue;
                }
                let mut priority =
                    pos.proximity(candidate, lane.family) + candidate.score * CHAIN_SCORE;
                if !in_quota {
                    priority -= QUOTA_PENALTY;
                }
                if best
                    .map(|(_, _, current)| priority > current)
                    .unwrap_or(true)
                {
                    best = Some((lane_index, offset, priority));
                }
            }
        }
        let Some((lane_index, offset, _)) = best else {
            break;
        };
        let lane = &mut lanes[lane_index];
        let Some(candidate) = lane.queue.remove(offset) else {
            break;
        };
        if lane.quota > 0 {
            lane.quota -= 1;
        }
        let family = lane.family;
        pos.advance(&candidate, family);
        accept_candidate(&mut picked, &mut window, &mut seen, candidate, opts);
    }

    if picked.len() < count {
        // Квоты кончились или материал держит кулдаун: добираем лучшим из
        // оставшегося, не оставляя порцию короткой.
        let mut rest: Vec<(Candidate, Family)> = lanes
            .into_iter()
            .flat_map(|lane| {
                let family = lane.family;
                lane.queue
                    .into_iter()
                    .map(move |candidate| (candidate, family))
            })
            .collect();
        rest.sort_by(|a, b| {
            let left = pos.proximity(&a.0, a.1) + a.0.score * CHAIN_SCORE;
            let right = pos.proximity(&b.0, b.1) + b.0.score * CHAIN_SCORE;
            right
                .partial_cmp(&left)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (candidate, family) in rest {
            if picked.len() >= count {
                break;
            }
            if seen.contains(&candidate.track_key) {
                continue;
            }
            pos.advance(&candidate, family);
            accept_candidate(&mut picked, &mut window, &mut seen, candidate, opts);
        }
    }
    picked
}

/// «Забытое любимое»: часто слушали или отметили, но не включали ≥60 дней.
fn is_forgotten(
    candidate: &Candidate,
    profile: &Profile,
    starred: &HashSet<String>,
    now: i64,
) -> bool {
    let signal = profile.tracks.get(&candidate.id);
    let often = signal.map(|signal| signal.plays >= 3).unwrap_or(false);
    let quiet = signal
        .map(|signal| now - signal.last_played >= 60 * 86_400)
        .unwrap_or(true);
    (often || starred.contains(&candidate.id)) && quiet
}

fn split_sources(
    local: Vec<Candidate>,
    ytm: Vec<Candidate>,
    profile: &Profile,
    starred: &HashSet<String>,
    now: i64,
) -> SourcePool {
    let mut ranked: Vec<(String, f64)> = profile
        .artists
        .iter()
        .map(|(key, signal)| (key.clone(), raw_artist_weight(signal, now)))
        .collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let familiar: HashSet<String> = ranked.into_iter().take(20).map(|(key, _)| key).collect();

    let mut pool = SourcePool::default();
    for candidate in local.into_iter().chain(ytm) {
        if is_forgotten(&candidate, profile, starred, now) {
            pool.forgotten.push(candidate);
        } else if familiar.contains(&candidate.artist_key) {
            pool.library.push(candidate);
        } else {
            pool.explore.push(candidate);
        }
    }
    pool
}

fn candidate_from_value(
    track: Value,
    starred: &HashSet<String>,
    ranking: &Ranking,
) -> Option<Candidate> {
    let id = track.get("id")?.as_str()?.to_string();
    let title = track.get("title")?.as_str()?.to_string();
    let artist = track.get("artist")?.as_str()?.to_string();
    let mut score = rand::random::<f64>() * ranking.jitter + 0.6;
    if starred.contains(&id) {
        score += ranking.star;
    }
    Some(Candidate {
        id,
        artist_key: artist_key(&artist),
        track_key: track_key(&artist, &title),
        genre: None,
        score,
        payload: Payload::Ytm(track),
    })
}

async fn candidate_by_id(
    db: &SqlitePool,
    id: &str,
    starred: &HashSet<String>,
    ranking: &Ranking,
    now: i64,
) -> Option<Candidate> {
    if let Some(video_id) = id.strip_prefix(crate::ytm::ID_PREFIX) {
        let row: Option<(String, String, String, String, i64)> = sqlx::query_as(
            "SELECT video_id, title, artist, album, duration_ms FROM ytm_tracks WHERE video_id = ?",
        )
        .bind(video_id)
        .fetch_optional(db)
        .await
        .ok()?;
        let (video_id, title, artist, album, duration_ms) = row?;
        let mut score = rand::random::<f64>() * ranking.jitter;
        if starred.contains(id) {
            score += ranking.star;
        }
        return Some(Candidate {
            id: id.to_string(),
            artist_key: artist_key(&artist),
            track_key: track_key(&artist, &title),
            genre: None,
            score,
            payload: Payload::Ytm(ytm_track_json(
                &video_id,
                &title,
                &artist,
                &album,
                duration_ms,
                starred.contains(id),
                now,
                None,
                None,
                None,
            )),
        });
    }

    let row: Option<SongRow> = sqlx::query_as(&format!("{SONG_SELECT} WHERE t.track_id = ?"))
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()?;
    let row = row?;
    let mut score = rand::random::<f64>() * ranking.jitter;
    if starred.contains(id) {
        score += ranking.star;
    }
    Some(Candidate {
        id: row.0.clone(),
        artist_key: artist_key(&row.11),
        track_key: track_key(&row.11, &row.1),
        genre: None,
        score,
        payload: Payload::Local(Box::new(row)),
    })
}

/// Радио YouTube Music от недавно дослушанных треков. Сеть может не ответить —
/// тогда источник молча выпадает, а его доля уходит остальным.
/// Свежие треки артиста сида в теневой БД: первый из них становится зерном
/// радио, поэтому поток идёт от того, что играет, а не от истории недели.
async fn seed_artist_videos(db: &SqlitePool, seed: &str) -> Vec<(String,)> {
    let names: Vec<(String,)> = sqlx::query_as("SELECT DISTINCT artist FROM ytm_tracks")
        .fetch_all(db)
        .await
        .unwrap_or_default();
    let names: Vec<String> = names
        .into_iter()
        .map(|(name,)| name)
        .filter(|name| artist_key(name) == seed)
        .collect();
    if names.is_empty() {
        return Vec::new();
    }
    let placeholders = vec!["?"; names.len()].join(",");
    let sql = format!(
        "SELECT '{}' || video_id FROM ytm_tracks WHERE artist IN ({placeholders})
         ORDER BY last_used_at DESC, video_id LIMIT 2",
        crate::ytm::ID_PREFIX
    );
    let mut query = sqlx::query_as::<_, (String,)>(&sql);
    for name in &names {
        query = query.bind(name);
    }
    query.fetch_all(db).await.unwrap_or_default()
}

async fn radio_source(
    app: &Arc<RwLock<crate::AppState>>,
    db: &SqlitePool,
    user_id: &str,
    starred: &HashSet<String>,
    ranking: &Ranking,
    seed: Option<&str>,
) -> Vec<Candidate> {
    // Радио от артиста сида продолжает то, что играет; история — запасной
    // вариант, когда сида нет или у него нет треков в теневой БД.
    let mut seeds: Vec<(String,)> = match seed {
        Some(seed) => seed_artist_videos(db, seed).await,
        None => Vec::new(),
    };
    if seeds.is_empty() {
        seeds = sqlx::query_as(
            "SELECT track_id FROM plays
             WHERE user_id = ? AND completed = 1 AND track_id LIKE ?
             ORDER BY started_at DESC LIMIT 5",
        )
        .bind(user_id)
        .bind(format!("{}%", crate::ytm::ID_PREFIX))
        .fetch_all(db)
        .await
        .unwrap_or_default();
    }

    let ytm = app.read().await.ytm.clone();
    let mut out = Vec::new();
    for (track_id,) in seeds.iter().take(2) {
        let Some(video_id) = track_id.strip_prefix(crate::ytm::ID_PREFIX) else {
            continue;
        };
        let radio = tokio::time::timeout(
            Duration::from_secs(6),
            crate::ytm::radio(ytm.as_ref(), db, user_id, video_id, 12),
        )
        .await;
        match radio {
            Ok(Ok(tracks)) => out.extend(
                tracks
                    .into_iter()
                    .filter_map(|track| candidate_from_value(track, starred, ranking)),
            ),
            Ok(Err(error)) => {
                tracing::warn!("live radio for {video_id} unavailable: {error:#}");
            }
            Err(_) => {
                tracing::warn!("live radio for {video_id} timed out");
            }
        }
    }
    out
}

fn top_profile_artist(profile: &Profile, now: i64) -> Option<String> {
    profile
        .artists
        .iter()
        .max_by(|a, b| {
            raw_artist_weight(a.1, now)
                .partial_cmp(&raw_artist_weight(b.1, now))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(key, _)| key.clone())
}

/// Похожие треки ListenBrainz от артиста сида, иначе от любимого артиста
/// профиля. Без токена или при ошибке сети источник просто отсутствует.
#[allow(clippy::too_many_arguments)]
async fn listenbrainz_source(
    app: &Arc<RwLock<crate::AppState>>,
    db: &SqlitePool,
    user_id: &str,
    profile: &Profile,
    starred: &HashSet<String>,
    ranking: &Ranking,
    now: i64,
    seed: Option<&str>,
) -> Vec<Candidate> {
    let seed = match seed {
        Some(seed) => seed.to_string(),
        None => match top_profile_artist(profile, now) {
            Some(artist) => artist,
            None => return Vec::new(),
        },
    };
    let similar = tokio::time::timeout(
        Duration::from_secs(6),
        crate::lb::similar_by_seed(app, db, user_id, &seed, 10),
    )
    .await;
    let ids = match similar {
        Ok(Some(ids)) => ids,
        Ok(None) => return Vec::new(),
        Err(_) => {
            tracing::warn!("listenbrainz radio timed out for {seed}");
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for id in ids {
        if let Some(candidate) = candidate_by_id(db, &id, starred, ranking, now).await {
            out.push(candidate);
        }
    }
    out
}

const SIMILAR_LIBRARY_SHARE: f64 = 0.4;
const SIMILAR_RADIO_SHARE: f64 = 0.3;
const SIMILAR_LB_SHARE: f64 = 0.3;

/// Кандидат YouTube Music из строки теневой БД.
fn ytm_candidate_from_row(
    row: (String, String, String, String, i64),
    starred: &HashSet<String>,
    ranking: &Ranking,
    now: i64,
) -> Candidate {
    let (video_id, title, artist, album, duration_ms) = row;
    let id = format!("{}{video_id}", crate::ytm::ID_PREFIX);
    let is_starred = starred.contains(&id);
    let mut score: f64 = rand::random::<f64>() * (ranking.jitter + 0.6) + 0.6;
    if is_starred {
        score += ranking.star;
    }
    Candidate {
        id: id.clone(),
        artist_key: artist_key(&artist),
        track_key: track_key(&artist, &title),
        genre: None,
        score,
        payload: Payload::Ytm(ytm_track_json(
            &video_id,
            &title,
            &artist,
            &album,
            duration_ms,
            is_starred,
            now,
            None,
            None,
            None,
        )),
    }
}

/// Артист сида: локальная фонотека или теневая БД YouTube Music (с
/// live-догрузкой метаданных, когда `app` передан).
async fn seed_artist_name(
    db: &SqlitePool,
    user_id: &str,
    seed_id: &str,
    app: Option<&Arc<RwLock<crate::AppState>>>,
) -> Option<String> {
    if let Some(video_id) = crate::ytm::video_id(seed_id) {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT artist FROM ytm_tracks WHERE video_id = ?")
                .bind(video_id)
                .fetch_optional(db)
                .await
                .ok()
                .flatten();
        if let Some((artist,)) = row {
            return Some(artist);
        }
        let app = app?;
        let ytm = app.read().await.ytm.clone();
        return crate::ytm::ensure_meta(&ytm, db, user_id, video_id)
            .await
            .ok()
            .map(|meta| meta.artist);
    }
    sqlx::query_as::<_, (String,)>(
        "SELECT ar.name FROM tracks t JOIN artists ar ON ar.artist_id = t.artist_id
         WHERE t.track_id = ?",
    )
    .bind(seed_id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .map(|(name,)| name)
}

/// Похожие на сид треки из трёх источников: библиотека того же артиста или
/// жанра, ListenBrainz по сид-артисту и радио YouTube Music (только для
/// YTM-сида). Пустой источник отдаёт свою долю остальным.
pub async fn similar_to(
    db: &SqlitePool,
    user_id: &str,
    seed_id: &str,
    count: usize,
    app: Option<&Arc<RwLock<crate::AppState>>>,
) -> Vec<Value> {
    let count = count.clamp(1, 100);
    let now = chrono::Utc::now().timestamp();
    let starred = starred_set(db, user_id).await;
    let disliked = disliked_set(db, user_id).await;
    let profile = load_profile(db, user_id).await;
    let genres = local_genres(db).await;
    let ranking = Ranking::default();

    let Some(seed_artist) = seed_artist_name(db, user_id, seed_id, app).await else {
        return Vec::new();
    };
    let seed_key = artist_key(&seed_artist);
    let seed_genre = genres.get(seed_id).cloned();

    // Библиотека: тот же артист (регистр и «feat.» не мешают) или тот же жанр.
    let mut library: Vec<Candidate> =
        local_candidates(db, &profile, &starred, &disliked, &genres, &ranking, now).await;
    library.retain(|candidate| {
        candidate.id != seed_id
            && (candidate.artist_key == seed_key
                || (seed_genre.is_some() && candidate.genre == seed_genre))
    });

    // YTM того же артиста — прямой выборкой: профиль мог не знать артиста.
    let rows: Vec<(String, String, String, String, i64)> = sqlx::query_as(
        "SELECT video_id, title, artist, album, duration_ms FROM ytm_tracks
         WHERE artist = ? ORDER BY last_used_at DESC LIMIT ?",
    )
    .bind(&seed_artist)
    .bind(count as i64 * 4)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    for row in rows {
        let candidate = ytm_candidate_from_row(row, &starred, &ranking, now);
        if candidate.id != seed_id
            && candidate.artist_key == seed_key
            && !disliked.contains(&candidate.id)
            && !library
                .iter()
                .any(|existing| existing.track_key == candidate.track_key)
        {
            library.push(candidate);
        }
    }

    let mut listenbrainz = Vec::new();
    if let Some(app) = app {
        match tokio::time::timeout(
            Duration::from_secs(6),
            crate::lb::similar_by_seed(app, db, user_id, &seed_artist, count * 2),
        )
        .await
        {
            Ok(Some(ids)) => {
                for id in ids {
                    if let Some(candidate) = candidate_by_id(db, &id, &starred, &ranking, now).await
                    {
                        if candidate.id != seed_id && !disliked.contains(&candidate.id) {
                            listenbrainz.push(candidate);
                        }
                    }
                }
            }
            Ok(None) => {}
            Err(_) => tracing::warn!("listenbrainz similar timed out for {seed_artist}"),
        }
    }

    let mut ytm_radio = Vec::new();
    if let (Some(app), Some(video_id)) = (app, crate::ytm::video_id(seed_id)) {
        let ytm = app.read().await.ytm.clone();
        match tokio::time::timeout(
            Duration::from_secs(6),
            crate::ytm::radio(&ytm, db, user_id, video_id, count * 2),
        )
        .await
        {
            Ok(Ok(tracks)) => ytm_radio.extend(
                tracks
                    .into_iter()
                    .filter_map(|track| candidate_from_value(track, &starred, &ranking))
                    .filter(|candidate| {
                        candidate.id != seed_id && !disliked.contains(&candidate.id)
                    }),
            ),
            Ok(Err(error)) => {
                tracing::warn!("similar radio for {video_id} unavailable: {error:#}");
            }
            Err(_) => tracing::warn!("similar radio for {video_id} timed out"),
        }
    }

    let ordered = rotate_weighted(vec![
        (library, SIMILAR_LIBRARY_SHARE),
        (ytm_radio, SIMILAR_RADIO_SHARE),
        (listenbrainz, SIMILAR_LB_SHARE),
    ]);
    let picked = select_tracks(ordered, count, &Selection::default(), &profile.recent);
    picked
        .into_iter()
        .map(|candidate| candidate.into_json(&starred))
        .collect()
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

    let genres = local_genres(db).await;
    let ranking = Ranking::default();
    let mut local =
        local_candidates(db, &profile, &star_map, &disliked, &genres, &ranking, now).await;
    let mut ytm = ytm_candidates(db, &profile, &star_map, &disliked, &ranking, now).await;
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

/// Режим волны. Отличия режимов — доли источников и вес знакомого материала,
/// всё в одном месте и без ML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Familiar,
    Mixed,
    Discover,
    Popular,
}

impl Mode {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "familiar" => Some(Self::Familiar),
            "mixed" | "" => Some(Self::Mixed),
            "discover" => Some(Self::Discover),
            "popular" => Some(Self::Popular),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Familiar => "familiar",
            Self::Mixed => "mixed",
            Self::Discover => "discover",
            Self::Popular => "popular",
        }
    }

    fn rules(self) -> ModeRules {
        match self {
            Self::Familiar => ModeRules {
                profile_weight: 1.4,
                discover: false,
            },
            Self::Mixed => ModeRules {
                profile_weight: 1.0,
                discover: false,
            },
            Self::Discover => ModeRules {
                profile_weight: 0.4,
                discover: true,
            },
            Self::Popular => ModeRules {
                profile_weight: 1.1,
                discover: false,
            },
        }
    }
}

struct ModeRules {
    profile_weight: f64,
    discover: bool,
}

/// Веса линейного ранжирования — одна точка настройки.
#[derive(Debug, Clone)]
pub struct Ranking {
    pub star: f64,
    pub artist: f64,
    pub genre: f64,
    pub track: f64,
    pub jitter: f64,
    pub finish: f64,
    pub finish_artist: f64,
    pub skip_track: f64,
    pub skip_artist: f64,
    pub like: f64,
    pub like_artist: f64,
    pub like_neighbour: f64,
    pub dislike: f64,
    pub decay: f64,
    pub skip_streak_limit: i64,
    pub exclude_emissions: usize,
}

impl Default for Ranking {
    fn default() -> Self {
        Self {
            star: 5.0,
            artist: 2.5,
            genre: 1.2,
            track: 1.5,
            jitter: 2.0,
            finish: 1.0,
            finish_artist: 0.6,
            skip_track: 1.2,
            skip_artist: 0.5,
            like: 2.0,
            like_artist: 1.5,
            like_neighbour: 0.5,
            dislike: 100.0,
            decay: 0.97,
            skip_streak_limit: 3,
            exclude_emissions: 20,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LiveSession {
    pub session_id: String,
    pub user_id: String,
    pub mode: Mode,
    pub seed_type: Option<String>,
    pub seed_id: Option<String>,
    pub state: SessionState,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EmittedTrack {
    pub artist: String,
    #[serde(default)]
    pub genre: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ArtistState {
    #[serde(default)]
    pub weight: f64,
    #[serde(default)]
    pub plays: i64,
    #[serde(default)]
    pub skips: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrackState {
    #[serde(default)]
    pub weight: f64,
    #[serde(default)]
    pub plays: i64,
    #[serde(default)]
    pub skips: i64,
}

/// Состояние волны: веса артистов, жанров и треков с экспоненциальным
/// забыванием, кулдаун, исключения и дизлайки. Хранится как state_json.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionState {
    #[serde(default)]
    pub artists: HashMap<String, ArtistState>,
    #[serde(default)]
    pub genres: HashMap<String, f64>,
    #[serde(default)]
    pub tracks: HashMap<String, TrackState>,
    #[serde(default)]
    pub emitted: HashMap<String, EmittedTrack>,
    #[serde(default)]
    pub queue: Vec<(String, String)>,
    #[serde(default)]
    pub seen: Vec<String>,
    #[serde(default)]
    pub skipped: HashMap<String, i64>,
    #[serde(default)]
    pub excluded: HashMap<String, usize>,
    #[serde(default)]
    pub disliked: Vec<String>,
    #[serde(default)]
    pub emitted_count: usize,
    /// Жанр последнего выданного трека — якорь потока для следующей порции.
    #[serde(default)]
    pub last_genre: Option<String>,
}

impl SessionState {
    fn artist_weight(&self, key: &str) -> f64 {
        self.artists
            .get(key)
            .map(|state| state.weight)
            .unwrap_or(0.0)
    }

    fn track_weight(&self, id: &str) -> f64 {
        self.tracks.get(id).map(|state| state.weight).unwrap_or(0.0)
    }

    fn genre_weight(&self, genre: &Option<String>) -> f64 {
        genre
            .as_deref()
            .map(|genre| {
                self.genres
                    .get(&normalise_genre(genre))
                    .copied()
                    .unwrap_or(0.0)
            })
            .unwrap_or(0.0)
    }

    fn is_excluded(&self, key: &str) -> bool {
        self.excluded
            .get(key)
            .map(|until| *until > self.emitted_count)
            .unwrap_or(false)
    }

    fn is_disliked(&self, id: &str) -> bool {
        self.disliked.iter().any(|other| other == id)
    }

    fn history(&self) -> Vec<RecentTrack> {
        self.queue
            .iter()
            .rev()
            .map(|(artist, key)| RecentTrack {
                artist_key: artist.clone(),
                track_key: key.clone(),
                at: 0,
            })
            .collect()
    }

    fn decay(&mut self, factor: f64) {
        for artist in self.artists.values_mut() {
            artist.weight *= factor;
        }
        for genre in self.genres.values_mut() {
            *genre *= factor;
        }
    }

    fn record(&mut self, picked: &[Candidate], cooldown: usize) {
        for candidate in picked {
            self.emitted.insert(
                candidate.id.clone(),
                EmittedTrack {
                    artist: candidate.artist_key.clone(),
                    genre: candidate.genre.clone(),
                },
            );
            self.seen.push(candidate.track_key.clone());
            self.queue
                .push((candidate.artist_key.clone(), candidate.track_key.clone()));
            while self.queue.len() > cooldown {
                self.queue.remove(0);
            }
            self.emitted_count += 1;
        }
        if let Some(genre) = picked
            .iter()
            .rev()
            .find_map(|candidate| candidate.genre.clone())
        {
            self.last_genre = Some(genre);
        }
        if self.seen.len() > 2000 {
            let excess = self.seen.len() - 2000;
            self.seen.drain(..excess);
        }
    }
}

fn normalise_genre(genre: &str) -> String {
    genre.trim().to_lowercase()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feedback {
    Play,
    Finish,
    Skip,
    Like,
    Dislike,
    Unlike,
}

impl Feedback {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "play" => Some(Self::Play),
            "finish" => Some(Self::Finish),
            "skip" => Some(Self::Skip),
            "like" => Some(Self::Like),
            "dislike" => Some(Self::Dislike),
            "unlike" => Some(Self::Unlike),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Play => "play",
            Self::Finish => "finish",
            Self::Skip => "skip",
            Self::Like => "like",
            Self::Dislike => "dislike",
            Self::Unlike => "unlike",
        }
    }
}

async fn load_session(
    db: &SqlitePool,
    user_id: &str,
    session_id: &str,
) -> Result<Option<LiveSession>> {
    type Row = (
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        String,
    );
    let row: Option<Row> = sqlx::query_as(
        "SELECT session_id, user_id, mode, seed_type, seed_id, state_json
         FROM live_sessions WHERE session_id = ? AND user_id = ?",
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(
        |(session_id, user_id, mode, seed_type, seed_id, state_json)| LiveSession {
            session_id,
            user_id,
            mode: Mode::parse(&mode).unwrap_or(Mode::Mixed),
            seed_type,
            seed_id,
            state: serde_json::from_str(&state_json).unwrap_or_default(),
        },
    ))
}

async fn save_session(db: &SqlitePool, session: &LiveSession) -> Result<()> {
    let state_json = serde_json::to_string(&session.state).unwrap_or_else(|_| "{}".into());
    sqlx::query(
        "UPDATE live_sessions SET mode = ?, state_json = ? WHERE session_id = ? AND user_id = ?",
    )
    .bind(session.mode.as_str())
    .bind(state_json)
    .bind(&session.session_id)
    .bind(&session.user_id)
    .execute(db)
    .await?;
    Ok(())
}

async fn track_artist_key(db: &SqlitePool, track_id: &str) -> Option<String> {
    if let Some(video_id) = track_id.strip_prefix(crate::ytm::ID_PREFIX) {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT artist FROM ytm_tracks WHERE video_id = ?")
                .bind(video_id)
                .fetch_optional(db)
                .await
                .ok()?;
        return row.map(|(artist,)| artist_key(&artist));
    }
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT ar.name FROM tracks t JOIN artists ar ON ar.artist_id = t.artist_id
         WHERE t.track_id = ?",
    )
    .bind(track_id)
    .fetch_optional(db)
    .await
    .ok()?;
    row.map(|(name,)| artist_key(&name))
}

async fn neighbours_by_genre(db: &SqlitePool, genre: &str) -> Vec<String> {
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT DISTINCT ar.name FROM albums al JOIN artists ar ON ar.artist_id = al.artist_id
         WHERE lower(trim(al.genre)) = ?",
    )
    .bind(genre)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    rows.into_iter().map(|(name,)| artist_key(&name)).collect()
}

fn rank_session(
    candidates: &mut Vec<Candidate>,
    state: &SessionState,
    ranking: &Ranking,
    rules: &ModeRules,
    seen: &HashSet<String>,
    seed: Option<&str>,
    seed_genre: Option<&str>,
) {
    candidates.retain(|candidate| {
        !state.is_excluded(&candidate.artist_key)
            && !state.is_disliked(&candidate.id)
            && !seen.contains(&candidate.track_key)
    });
    for candidate in candidates.iter_mut() {
        candidate.score +=
            state.artist_weight(&candidate.artist_key) * ranking.artist * rules.profile_weight;
        candidate.score += state.track_weight(&candidate.id) * ranking.track;
        candidate.score += state.genre_weight(&candidate.genre) * ranking.genre;
        if Some(candidate.artist_key.as_str()) == seed {
            candidate.score += ranking.artist * rules.profile_weight;
        }
        // Жанр сида переживает обрезку пула: иначе в порции остаются треки
        // любых жанров и поток начинается с прыжка.
        if let (Some(wanted), Some(genre)) = (seed_genre, candidate.genre.as_deref()) {
            if wanted == genre {
                candidate.score += SAME_GENRE_BONUS;
            }
        }
    }
    candidates.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

async fn session_candidates(
    db: &SqlitePool,
    session: &LiveSession,
    app: Option<&Arc<RwLock<crate::AppState>>>,
) -> (SourcePool, HashSet<String>, StreamPos) {
    let now = chrono::Utc::now().timestamp();
    let ranking = Ranking::default();
    let rules = session.mode.rules();
    let starred = starred_set(db, &session.user_id).await;
    let disliked = disliked_set(db, &session.user_id).await;
    let profile = load_profile(db, &session.user_id).await;
    let genres = local_genres(db).await;

    let mut local =
        local_candidates(db, &profile, &starred, &disliked, &genres, &ranking, now).await;
    let mut ytm = ytm_candidates(db, &profile, &starred, &disliked, &ranking, now).await;
    let seen: HashSet<String> = session.state.seen.iter().cloned().collect();
    let seed = session_seed_artist(db, session).await;
    let seed_genre = session
        .seed_id
        .as_deref()
        .and_then(|id| genres.get(id).cloned());
    let anchor = StreamPos {
        artist: seed.clone(),
        genre: seed_genre.clone(),
        ..StreamPos::default()
    };

    if rules.discover {
        let cutoff = now - 90 * 86_400;
        let busy: HashSet<String> = profile
            .artists
            .iter()
            .filter(|(_, signal)| signal.completions >= 3 && signal.last_played >= cutoff)
            .map(|(key, _)| key.clone())
            .collect();
        local.retain(|candidate| !busy.contains(&candidate.artist_key));
        ytm.retain(|candidate| !busy.contains(&candidate.artist_key));
    }

    rank_session(
        &mut local,
        &session.state,
        &ranking,
        &rules,
        &seen,
        seed.as_deref(),
        seed_genre.as_deref(),
    );
    rank_session(
        &mut ytm,
        &session.state,
        &ranking,
        &rules,
        &seen,
        seed.as_deref(),
        seed_genre.as_deref(),
    );

    let mut pool = split_sources(local, ytm, &profile, &starred, now);
    if let Some(app) = app {
        let mut radio = radio_source(
            app,
            db,
            &session.user_id,
            &starred,
            &ranking,
            seed.as_deref(),
        )
        .await;
        let mut similar = listenbrainz_source(
            app,
            db,
            &session.user_id,
            &profile,
            &starred,
            &ranking,
            now,
            seed.as_deref(),
        )
        .await;
        rank_session(
            &mut radio,
            &session.state,
            &ranking,
            &rules,
            &seen,
            seed.as_deref(),
            seed_genre.as_deref(),
        );
        rank_session(
            &mut similar,
            &session.state,
            &ranking,
            &rules,
            &seen,
            seed.as_deref(),
            seed_genre.as_deref(),
        );
        pool.ytm_radio = radio;
        pool.listenbrainz = similar;
    }
    pool.dedupe();
    (pool, starred, anchor)
}

/// Артист сида: волна от трека или от исполнителя остаётся к нему привязанной,
/// даже когда исходный трек уже выдан.
async fn session_seed_artist(db: &SqlitePool, session: &LiveSession) -> Option<String> {
    let (kind, id) = (session.seed_type.as_deref()?, session.seed_id.as_deref()?);
    match kind {
        "artist" => Some(artist_key(id)),
        "track" => track_artist_key(db, id).await,
        _ => None,
    }
}

/// Размер порции волны по умолчанию: первая порция сессии и докачка.
pub const DEFAULT_BATCH: i64 = 20;
/// Серверный потолок count для порции волны.
pub const MAX_BATCH: i64 = 50;

pub async fn create_session(
    db: &SqlitePool,
    user_id: &str,
    mode: Mode,
    count: i64,
    seed_type: Option<&str>,
    seed_id: Option<&str>,
    app: Option<&Arc<RwLock<crate::AppState>>>,
) -> Result<(String, Vec<Value>)> {
    let count = count.clamp(1, MAX_BATCH);
    let session_id = format!("{:032x}", rand::random::<u128>());
    let created_at = chrono::Utc::now().timestamp();
    let mut state = SessionState::default();
    if let (Some(kind), Some(id)) = (seed_type, seed_id) {
        match kind {
            "artist" => {
                state.artists.entry(artist_key(id)).or_default().weight = 1.0;
            }
            "track" => {
                if let Some(key) = track_artist_key(db, id).await {
                    state.artists.entry(key).or_default().weight = 1.0;
                }
            }
            _ => {}
        }
    }
    let state_json = serde_json::to_string(&state).unwrap_or_else(|_| "{}".into());
    sqlx::query(
        "INSERT INTO live_sessions
             (session_id, user_id, mode, seed_type, seed_id, created_at, state_json)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&session_id)
    .bind(user_id)
    .bind(mode.as_str())
    .bind(seed_type)
    .bind(seed_id)
    .bind(created_at)
    .bind(state_json)
    .execute(db)
    .await?;

    let tracks = session_next(db, user_id, &session_id, count, app)
        .await?
        .unwrap_or_default();
    Ok((session_id, tracks))
}

pub async fn session_next(
    db: &SqlitePool,
    user_id: &str,
    session_id: &str,
    count: i64,
    app: Option<&Arc<RwLock<crate::AppState>>>,
) -> Result<Option<Vec<Value>>> {
    let Some(mut session) = load_session(db, user_id, session_id).await? else {
        return Ok(None);
    };
    let count = count.clamp(1, MAX_BATCH) as usize;
    let (mut pool, starred, anchor) = session_candidates(db, &session, app).await;
    pool.truncate((count * 4).max(count));

    let ranking = ranking_for(session.mode);
    let live = match app {
        Some(app) => Some(app.read().await.config.live.clone()),
        None => None,
    };
    let plan = plan_for(session.mode, live.as_ref());
    let recent = session.state.history();
    // Якорь потока — последний выданный трек: следующий выбирается рядом с ним.
    let anchor = match recent.first() {
        Some(last) => StreamPos {
            artist: Some(last.artist_key.clone()),
            genre: session.state.last_genre.clone(),
            ..StreamPos::default()
        },
        None => anchor,
    };
    let sources = pool.chained(&plan);
    let picked = chain_tracks(sources, count, &Selection::default(), &recent, &anchor);
    session.state.record(&picked, ARTIST_COOLDOWN);
    session.state.decay(ranking.decay);
    save_session(db, &session).await?;

    Ok(Some(
        picked
            .into_iter()
            .map(|candidate| candidate.into_json(&starred))
            .collect(),
    ))
}

pub async fn session_feedback(
    db: &SqlitePool,
    user_id: &str,
    session_id: &str,
    track_id: &str,
    kind: Feedback,
    position_ms: i64,
) -> Result<bool> {
    let Some(mut session) = load_session(db, user_id, session_id).await? else {
        return Ok(false);
    };
    let ranking = ranking_for(session.mode);
    let at_ms = chrono::Utc::now().timestamp_millis();
    sqlx::query(
        "INSERT INTO live_events (session_id, track_id, kind, at_ms, position_ms)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(session_id)
    .bind(track_id)
    .bind(kind.as_str())
    .bind(at_ms)
    .bind(position_ms)
    .execute(db)
    .await?;

    let emitted = session.state.emitted.get(track_id).cloned();
    let artist = match emitted.as_ref() {
        Some(track) => Some(track.artist.clone()),
        None => track_artist_key(db, track_id).await,
    }
    .unwrap_or_default();
    let genre = emitted.and_then(|track| track.genre);

    match kind {
        Feedback::Play => {
            session
                .state
                .tracks
                .entry(track_id.to_string())
                .or_default()
                .plays += 1;
        }
        Feedback::Finish => {
            session
                .state
                .tracks
                .entry(track_id.to_string())
                .or_default()
                .weight += ranking.finish;
            session
                .state
                .artists
                .entry(artist.clone())
                .or_default()
                .weight += ranking.finish_artist;
            session.state.skipped.remove(&artist);
        }
        Feedback::Skip => {
            let track = session
                .state
                .tracks
                .entry(track_id.to_string())
                .or_default();
            track.skips += 1;
            track.weight -= ranking.skip_track;
            let signal = session.state.artists.entry(artist.clone()).or_default();
            signal.skips += 1;
            signal.weight -= ranking.skip_artist;
            let streak = session.state.skipped.entry(artist.clone()).or_default();
            *streak += 1;
            if *streak >= ranking.skip_streak_limit {
                let until = session.state.emitted_count + ranking.exclude_emissions;
                session.state.excluded.insert(artist.clone(), until);
                session.state.skipped.insert(artist, 0);
            }
        }
        Feedback::Like => {
            session
                .state
                .tracks
                .entry(track_id.to_string())
                .or_default()
                .weight += ranking.like;
            session
                .state
                .artists
                .entry(artist.clone())
                .or_default()
                .weight += ranking.like_artist;
            session.state.skipped.remove(&artist);
            if let Some(genre) = genre {
                let key = normalise_genre(&genre);
                *session.state.genres.entry(key.clone()).or_default() += ranking.like_artist;
                for neighbour in neighbours_by_genre(db, &key).await {
                    if neighbour != artist {
                        session.state.artists.entry(neighbour).or_default().weight +=
                            ranking.like_neighbour;
                    }
                }
            }
        }
        Feedback::Dislike => {
            session
                .state
                .tracks
                .entry(track_id.to_string())
                .or_default()
                .weight -= ranking.dislike;
            if !session.state.disliked.iter().any(|id| id == track_id) {
                session.state.disliked.push(track_id.to_string());
            }
            session.state.artists.entry(artist).or_default().weight -= 1.0;
        }
        Feedback::Unlike => {
            session.state.disliked.retain(|id| id != track_id);
            session
                .state
                .tracks
                .entry(track_id.to_string())
                .or_default()
                .weight = 0.0;
        }
    }

    session.state.decay(ranking.decay);
    save_session(db, &session).await?;
    Ok(true)
}

/// Переключение режима на ходу: состояние (веса, кулдаун) сохраняется,
/// меняются только доли источников и терпимость к скипам.
pub async fn set_session_mode(
    db: &SqlitePool,
    user_id: &str,
    session_id: &str,
    mode: Mode,
) -> Result<bool> {
    let Some(mut session) = load_session(db, user_id, session_id).await? else {
        return Ok(false);
    };
    session.mode = mode;
    save_session(db, &session).await?;
    Ok(true)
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

    #[tokio::test]
    async fn session_batches_never_repeat_tracks() {
        let db = crate::db::test_pool().await;
        for index in 0..10 {
            seed_artist(&db, &format!("ar{index}"), &format!("Artist {index}"), 5).await;
        }

        let (session_id, first) = create_session(&db, "u", Mode::Mixed, 8, None, None, None)
            .await
            .unwrap();
        assert_eq!(first.len(), 8);
        let second = session_next(&db, "u", &session_id, 8, None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(second.len(), 8);

        let first_ids: HashSet<&str> = first
            .iter()
            .filter_map(|track| track["id"].as_str())
            .collect();
        for track in &second {
            let id = track["id"].as_str().unwrap();
            assert!(!first_ids.contains(id), "трек повторно выдан: {id}");
        }

        let session = load_session(&db, "u", &session_id).await.unwrap().unwrap();
        assert_eq!(session.state.emitted_count, 16);
    }

    /// Поток начинается с сида и не перескакивает в чужой жанр: соседние
    /// треки держатся жанра играющего, а не чередуются по источникам.
    #[tokio::test]
    async fn stream_starts_in_the_seed_genre() {
        let db = crate::db::test_pool().await;
        for index in 0..4 {
            seed_artist(&db, &format!("phonk{index}"), &format!("Phonk {index}"), 6).await;
            set_genre(&db, &format!("phonk{index}"), "phonk").await;
        }
        for index in 0..8 {
            seed_artist(&db, &format!("pop{index}"), &format!("Pop {index}"), 6).await;
            set_genre(&db, &format!("pop{index}"), "pop").await;
        }

        let (_, first) = create_session(
            &db,
            "u",
            Mode::Mixed,
            8,
            Some("track"),
            Some("phonk00"),
            None,
        )
        .await
        .unwrap();
        assert_eq!(first.len(), 8, "порция короче запрошенной");
        let artists: Vec<String> = first
            .iter()
            .map(|track| track["artist"].as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(
            artists[0], "Phonk 0",
            "поток начался не с сида: {artists:?}"
        );
        assert!(
            artists
                .iter()
                .take(3)
                .all(|artist| artist.starts_with("Phonk ")),
            "поток прыгнул в чужой жанр сразу: {artists:?}"
        );
        assert!(
            artists[3].starts_with("Pop "),
            "после трёх треков жанра поток не дрейфует: {artists:?}"
        );
    }

    /// Зерно радио — свежие треки артиста сида, а не история профиля.
    #[tokio::test]
    async fn seed_artist_videos_takes_the_freshest_tracks_of_the_seed() {
        let db = crate::db::test_pool().await;
        for (video_id, artist, used_at) in [
            ("v1", "Нагарт", 10),
            ("v2", "Нагарт", 40),
            ("v3", "Другой", 30),
        ] {
            sqlx::query(
                "INSERT INTO ytm_tracks (video_id, title, artist, created_at, last_used_at)
                 VALUES (?, 'трек', ?, 0, ?)",
            )
            .bind(video_id)
            .bind(artist)
            .bind(used_at)
            .execute(&db)
            .await
            .unwrap();
        }

        let ids: Vec<String> = seed_artist_videos(&db, &artist_key("Нагарт"))
            .await
            .into_iter()
            .map(|(id,)| id)
            .collect();
        assert_eq!(
            ids,
            vec![
                format!("{}v2", crate::ytm::ID_PREFIX),
                format!("{}v1", crate::ytm::ID_PREFIX)
            ],
            "радио должно начинаться с самого свежего трека артиста сида"
        );
        assert!(seed_artist_videos(&db, "нет такого").await.is_empty());
    }

    async fn set_genre(db: &SqlitePool, artist_id: &str, genre: &str) {
        sqlx::query("UPDATE albums SET genre = ? WHERE artist_id = ?")
            .bind(genre)
            .bind(artist_id)
            .execute(db)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn create_session_respects_requested_count() {
        let db = crate::db::test_pool().await;
        for index in 0..10 {
            seed_artist(&db, &format!("ar{index}"), &format!("Artist {index}"), 5).await;
        }

        let (_session_id, first) = create_session(&db, "u", Mode::Mixed, 20, None, None, None)
            .await
            .unwrap();
        assert_eq!(first.len(), 20);

        // Нижняя граница: count вне диапазона приводится к 1, а не к пустой порции.
        let (_session_id, tiny) = create_session(&db, "u2", Mode::Mixed, 0, None, None, None)
            .await
            .unwrap();
        assert_eq!(tiny.len(), 1);

        // Верхняя граница — 50, даже если просят больше.
        let (_session_id, big) = create_session(&db, "u3", Mode::Mixed, 500, None, None, None)
            .await
            .unwrap();
        assert_eq!(big.len(), 50);
    }

    #[tokio::test]
    async fn three_skips_exclude_the_artist() {
        let db = crate::db::test_pool().await;
        for index in 0..6 {
            seed_artist(&db, &format!("ar{index}"), &format!("Artist {index}"), 3).await;
        }

        let (session_id, batch) = create_session(&db, "u", Mode::Mixed, 8, None, None, None)
            .await
            .unwrap();
        let track_id = batch[0]["id"].as_str().unwrap().to_string();
        let artist = artist_key(batch[0]["artist"].as_str().unwrap());

        for _ in 0..3 {
            let ok = session_feedback(&db, "u", &session_id, &track_id, Feedback::Skip, 5_000)
                .await
                .unwrap();
            assert!(ok);
        }
        let events: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM live_events WHERE session_id = ?")
                .bind(&session_id)
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(events.0, 3);

        let next = session_next(&db, "u", &session_id, 12, None)
            .await
            .unwrap()
            .unwrap();
        assert!(!next.is_empty());
        for track in &next {
            let key = artist_key(track["artist"].as_str().unwrap_or_default());
            assert_ne!(key, artist, "скипнутый артист вернулся: {track}");
        }
    }

    #[tokio::test]
    async fn unknown_session_is_not_found() {
        let db = crate::db::test_pool().await;
        assert!(session_next(&db, "u", "missing", 5, None)
            .await
            .unwrap()
            .is_none());
        assert!(
            !session_feedback(&db, "u", "missing", "t0", Feedback::Skip, 0)
                .await
                .unwrap()
        );
    }

    fn candidate_stub(id: &str, artist: &str) -> Candidate {
        Candidate {
            id: id.to_string(),
            artist_key: artist_key(artist),
            track_key: track_key(artist, id),
            genre: None,
            score: 0.0,
            payload: Payload::Ytm(json!({
                "id": id,
                "title": id,
                "artist": artist,
                "source": "ytm",
            })),
        }
    }

    #[tokio::test]
    async fn discover_hides_artists_played_this_quarter() {
        let db = crate::db::test_pool().await;
        seed_artist(&db, "a1", "Alpha", 5).await;
        seed_artist(&db, "a2", "Beta", 5).await;
        seed_artist(&db, "a3", "Gamma", 5).await;
        let now = chrono::Utc::now().timestamp();
        for index in 0..3 {
            seed_play(
                &db,
                "u",
                &format!("a1{index}"),
                1,
                180000,
                now - index * 3600,
            )
            .await;
        }

        let (_session_id, batch) = create_session(&db, "u", Mode::Discover, 8, None, None, None)
            .await
            .unwrap();
        assert!(!batch.is_empty());
        for track in &batch {
            let key = artist_key(track["artist"].as_str().unwrap_or_default());
            assert_ne!(key, "alpha", "discover вернул заслушанного артиста");
        }
    }

    #[tokio::test]
    async fn mode_switches_and_persists() {
        let db = crate::db::test_pool().await;
        seed_artist(&db, "a1", "Alpha", 5).await;
        seed_artist(&db, "a2", "Beta", 5).await;

        let (session_id, _batch) = create_session(&db, "u", Mode::Mixed, 8, None, None, None)
            .await
            .unwrap();
        assert!(set_session_mode(&db, "u", &session_id, Mode::Discover)
            .await
            .unwrap());
        let session = load_session(&db, "u", &session_id).await.unwrap().unwrap();
        assert_eq!(session.mode, Mode::Discover);
        assert!(!set_session_mode(&db, "u", "missing", Mode::Familiar)
            .await
            .unwrap());
    }

    #[test]
    fn config_overrides_and_mode_tolerance() {
        let live = crate::config::LiveConfig {
            discover: Some(crate::config::LiveShares {
                library: Some(0.6),
                ..Default::default()
            }),
            ..Default::default()
        };
        let plan = plan_for(Mode::Discover, Some(&live));
        assert_eq!(plan.library, 0.6);
        assert_eq!(plan.ytm_radio, 0.3, "незаданная доля остаётся дефолтной");

        assert_eq!(ranking_for(Mode::Familiar).skip_streak_limit, 2);
        assert_eq!(ranking_for(Mode::Discover).skip_streak_limit, 4);
        assert_eq!(
            ranking_for(Mode::Mixed).skip_streak_limit,
            Ranking::default().skip_streak_limit
        );
    }

    #[test]
    fn empty_sources_do_not_starve_the_wave() {
        let library: Vec<Candidate> = (0..4)
            .map(|index| candidate_stub(&format!("t{index}"), &format!("Artist {index}")))
            .collect();
        let empty: Vec<Candidate> = Vec::new();
        // Восемь десятых доли приходится на пустой источник — материал
        // остальных приходит целиком.
        let ordered = rotate_weighted(vec![(library, 0.2), (empty, 0.8)]);
        assert_eq!(ordered.len(), 4);
    }

    #[test]
    fn forgotten_needs_history_and_a_quiet_month() {
        let now = 10_000_000;
        let mut profile = Profile::default();
        profile.tracks.insert(
            "t0".into(),
            TrackSignal {
                plays: 3,
                completions: 3,
                skips: 0,
                last_played: now - 70 * 86_400,
            },
        );
        profile.tracks.insert(
            "t1".into(),
            TrackSignal {
                plays: 3,
                completions: 3,
                skips: 0,
                last_played: now - 86_400,
            },
        );
        let starred = HashSet::new();
        assert!(is_forgotten(
            &candidate_stub("t0", "Artist"),
            &profile,
            &starred,
            now
        ));
        assert!(!is_forgotten(
            &candidate_stub("t1", "Artist"),
            &profile,
            &starred,
            now
        ));
        assert!(!is_forgotten(
            &candidate_stub("t2", "Artist"),
            &profile,
            &starred,
            now
        ));
    }

    #[tokio::test]
    async fn similar_to_excludes_the_seed_track() {
        let db = crate::db::test_pool().await;
        seed_artist(&db, "a1", "Alpha", 6).await;
        seed_artist(&db, "a2", "Beta", 4).await;

        let songs = similar_to(&db, "u", "a10", 4, None).await;
        assert!(!songs.is_empty());
        for song in &songs {
            assert_ne!(song["id"].as_str(), Some("a10"), "сид вернулся: {song}");
            assert_eq!(
                artist_key(song["artist"].as_str().unwrap_or_default()),
                "alpha",
                "чужой артист в похожих: {song}"
            );
        }
    }

    #[tokio::test]
    async fn similar_to_mixes_the_same_artist_from_both_catalogues() {
        let db = crate::db::test_pool().await;
        seed_artist(&db, "a1", "Alpha", 6).await;
        for index in 0..4 {
            sqlx::query(
                "INSERT INTO ytm_tracks
                     (video_id, title, artist, album, duration_ms, thumbnail, created_at, last_used_at)
                 VALUES (?1, ?2, 'Alpha', 'YT album', 200000, '', 0, ?3)",
            )
            .bind(format!("vid{index}"))
            .bind(format!("YT Alpha {index}"))
            .bind(index)
            .execute(&db)
            .await
            .unwrap();
        }

        let songs = similar_to(&db, "u", "a10", 8, None).await;
        assert!(songs.iter().any(|song| song["id"]
            .as_str()
            .is_some_and(|id| id.starts_with(crate::ytm::ID_PREFIX))));
        assert!(songs.iter().any(|song| song["id"]
            .as_str()
            .is_some_and(|id| !id.starts_with(crate::ytm::ID_PREFIX))));
        assert!(songs.len() <= 8);
    }

    #[test]
    fn similar_to_plan_keeps_the_documented_shares() {
        let total = SIMILAR_LIBRARY_SHARE + SIMILAR_RADIO_SHARE + SIMILAR_LB_SHARE;
        assert!((total - 1.0).abs() < 1e-9);
        assert!((SIMILAR_LIBRARY_SHARE - 0.4).abs() < 1e-9);
        assert!((SIMILAR_RADIO_SHARE - 0.3).abs() < 1e-9);
        assert!((SIMILAR_LB_SHARE - 0.3).abs() < 1e-9);
    }
}
