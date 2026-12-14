//! YouTube Music provider implementation with circuit breaker, timeout, and semaphore.

use super::*;
use crate::config::Config;
use crate::ytm::{self, TrackMeta, YtmAlbum, YtmArtist, YtmState};
use sqlx::SqlitePool;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tracing::{debug, warn};

const YT_DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
const YT_MAX_CONCURRENT: usize = 10;
const CIRCUIT_THRESHOLD: u32 = 5;
const CIRCUIT_TIMEOUT_SECS: u64 = 60;

/// Бюджет живого InnerTube-поиска: теневая БД уже в ответе, ждать дольше
/// этого нельзя — поиск должен укладываться примерно в 2 секунды.
pub const LIVE_SEARCH_TIMEOUT: Duration = Duration::from_millis(1500);

/// Мгновенная выдача теневой БД: записи вместе с числом прослушиваний.
#[derive(Default)]
pub struct RankedSearch {
    pub tracks: Vec<(Track, i64)>,
    pub albums: Vec<(Album, i64)>,
    pub artists: Vec<(Artist, i64)>,
}

/// Живой поиск InnerTube, подменяемый в тестах.
pub trait LiveSearch: Send + Sync {
    fn search<'a>(
        &'a self,
        provider: &'a YtProvider,
        query: &'a str,
        limit: usize,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = ProviderResult<SearchResult>> + Send + 'a>,
    >;
}

/// Публичный InnerTube: cookies профиля нужны только синхронизации,
/// поэтому поиск обходится без них.
pub struct InnerTubeLive;

impl LiveSearch for InnerTubeLive {
    fn search<'a>(
        &'a self,
        provider: &'a YtProvider,
        query: &'a str,
        limit: usize,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = ProviderResult<SearchResult>> + Send + 'a>,
    > {
        Box::pin(provider.live_search(query, limit))
    }
}

pub struct YtProvider {
    pub db: SqlitePool,
    pub ytm: Arc<YtmState>,
    pub config: Config,
    circuit: CircuitBreaker,
    semaphore: Arc<Semaphore>,
}

impl YtProvider {
    /// Compatibility page for old clients. Never expose another user's activity.
    pub async fn recent_catalog(&self, user: &str) -> ProviderResult<Artist> {
        if !self.config.ytm_enabled {
            return Err(ProviderError::NotFound("YouTube Music not enabled".into()));
        }
        let albums:Vec<YtmAlbum>=sqlx::query_as(
                "WITH recent AS (
                    SELECT item_id id,opened_at ts FROM ytm_opened WHERE user_id=?1
                    UNION ALL SELECT item_id,created_at FROM stars WHERE user_id=?1
                    UNION ALL SELECT track_id,started_at FROM plays WHERE user_id=?1
                    UNION ALL SELECT 'ytm-'||video_id,confirmed_at FROM ytm_liked WHERE user_id=?1
                ), activity AS (
                    SELECT coalesce(t.catalog_id,r.id) id,max(r.ts) ts FROM recent r
                    LEFT JOIN ytm_tracks t ON t.video_id=CASE WHEN r.id LIKE 'ytm-%' THEN substr(r.id,5) WHEN r.id LIKE 'yt:%' THEN substr(r.id,4) END GROUP BY 1
                )
                SELECT a.album_id id,a.title album,a.artist,a.artist_id,a.year,a.genre,a.track_count,
                       a.duration_ms,a.created_at,a.browse_id
                FROM ytm_albums a LEFT JOIN activity b ON b.id=a.album_id
                WHERE (a.track_count>0 OR a.track_count_confirmed=0) AND trim(a.title)!=''
                ORDER BY b.ts DESC,a.synced_at DESC,a.album_id LIMIT ?2")
                .bind(user).bind(ROOT_ALBUM_LIMIT as i64).fetch_all(&self.db).await.map_err(|e|ProviderError::Internal(e.to_string()))?;
        let album_count = albums.len() as i64;
        Ok(Artist {
            id: ytm::ARTIST_ID.to_string(),
            name: YTM_ARTIST_NAME.to_string(),
            album_count,
            cover_art: ytm::ARTIST_ID.to_string(),
            artist_image_url: None,
            albums: albums.iter().map(|a| self.ytm_album_to_album(a)).collect(),
        })
    }

    pub fn new(db: SqlitePool, ytm: Arc<YtmState>, config: Config) -> Self {
        Self {
            db,
            ytm,
            config,
            circuit: CircuitBreaker::new(CIRCUIT_THRESHOLD, CIRCUIT_TIMEOUT_SECS),
            semaphore: Arc::new(Semaphore::new(YT_MAX_CONCURRENT)),
        }
    }

    fn make_track_id(&self, video_id: &str) -> String {
        format!("{}{}", ytm::ID_PREFIX, video_id)
    }

    fn make_artist_id(&self, artist: &str) -> String {
        ytm::artist_id_for(artist)
    }

    /// Виртуальный каталог YouTube Music целиком: так его открывают клиенты,
    /// которые пришли из `getArtists`.
    fn is_catalog_root(&self, id: &str) -> bool {
        id == ytm::ARTIST_ID || id == ytm::artist_id_for(YTM_ARTIST_NAME)
    }

    async fn execute_with_circuit<T, F, Fut>(&self, f: F) -> ProviderResult<T>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = ProviderResult<T>>,
    {
        if self.circuit.is_open().await {
            return Err(ProviderError::CircuitOpen(
                "YouTube Music circuit breaker open".into(),
            ));
        }

        let _permit = self
            .semaphore
            .acquire()
            .await
            .map_err(|_| ProviderError::Internal("Semaphore closed".into()))?;

        let result = timeout(YT_DEFAULT_TIMEOUT, f()).await;

        match result {
            Ok(Ok(value)) => {
                self.circuit.record_success().await;
                Ok(value)
            }
            Ok(Err(e)) => {
                self.circuit.record_failure().await;
                Err(e)
            }
            Err(_) => {
                self.circuit.record_failure().await;
                Err(ProviderError::Timeout(
                    "YouTube Music request timed out".into(),
                ))
            }
        }
    }

    async fn ensure_meta(&self, video_id: &str, user_id: &str) -> ProviderResult<TrackMeta> {
        ytm::ensure_meta(&self.ytm, &self.db, user_id, video_id)
            .await
            .map_err(|e| ProviderError::Upstream(e.to_string()))
    }

    fn track_meta_to_track(&self, meta: &TrackMeta, _starred: bool) -> Track {
        Track {
            id: self.make_track_id(&meta.video_id),
            title: meta.title.clone(),
            artist: meta.artist.clone(),
            artist_id: meta.artist_id.clone(),
            album: meta.album.clone(),
            album_id: meta.album_id.clone(),
            duration_secs: meta.duration_ms / 1000,
            track_number: meta.track,
            year: meta.year,
            genre: meta.genre.clone(),
            cover_art: self.make_track_id(&meta.video_id),
            content_type: "audio/mp4".to_string(),
            suffix: "m4a".to_string(),
            size: None,
            bitrate: None,
            is_video: false,
            source: "ytm".to_string(),
            created_at: meta.created_at,
        }
    }

    fn ytm_album_to_album(&self, album: &YtmAlbum) -> Album {
        Album {
            id: album.id.clone(),
            name: album.album.clone(),
            artist: album.artist.clone(),
            artist_id: match ytm::canonical_id(&album.artist_id) {
                Some(id) if id.starts_with(ytm::ARTIST_PREFIX) => id,
                _ => self.make_artist_id(&album.artist),
            },
            track_count: album.track_count,
            duration_secs: album.duration_ms / 1000,
            year: album.year,
            genre: album.genre.clone(),
            cover_art: album.id.clone(),
            created_at: album.created_at,
            tracks: vec![],
        }
    }

    fn ytm_artist_to_artist(&self, artist: &YtmArtist) -> Artist {
        Artist {
            id: artist.artist_id.clone(),
            name: artist.name.clone(),
            album_count: artist.album_count,
            cover_art: artist.artist_id.clone(),
            artist_image_url: if artist.thumbnail.is_empty() {
                None
            } else {
                Some(artist.thumbnail.clone())
            },
            albums: vec![],
        }
    }

    fn song_to_track(&self, song: &ytm::innertube::Song) -> Track {
        Track {
            id: self.make_track_id(&song.video_id),
            title: song.title.clone(),
            artist: song.artist.clone(),
            artist_id: self.make_artist_id(&song.artist),
            album: song.album.clone(),
            album_id: ytm::album_id_for(&song.artist, &song.album),
            duration_secs: song.duration_secs,
            track_number: song.track,
            year: song.year,
            genre: song.genre.clone(),
            cover_art: self.make_track_id(&song.video_id),
            content_type: "audio/mp4".to_string(),
            suffix: "m4a".to_string(),
            size: None,
            bitrate: None,
            is_video: false,
            source: "ytm".to_string(),
            created_at: song.created_at,
        }
    }

    /// Теневая БД: треки, альбомы и артисты без единого сетевого запроса,
    /// вместе с числом прослушиваний для ранжирования.
    pub async fn shadow_search(&self, query: &str, limit: usize) -> ProviderResult<RankedSearch> {
        let hits = ytm::search_shadow_hits(&self.db, query, limit.clamp(1, 50))
            .await
            .map_err(|e| ProviderError::Upstream(e.to_string()))?;
        Ok(RankedSearch {
            tracks: hits
                .tracks
                .iter()
                .map(|(song, plays)| (self.song_to_track(song), *plays))
                .collect(),
            albums: hits
                .albums
                .iter()
                .map(|(album, plays)| (self.ytm_album_to_album(album), *plays))
                .collect(),
            artists: hits
                .artists
                .iter()
                .map(|(artist, plays)| (self.ytm_artist_to_artist(artist), *plays))
                .collect(),
        })
    }

    /// Живой публичный InnerTube: альбомы и артисты параллельно. Cookies
    /// профиля не нужны — они служат только синхронизации лайков и
    /// рекомендаций. Найденное запоминается в каталог в фоне: ответ не ждёт
    /// записи в БД.
    pub async fn live_search(&self, query: &str, limit: usize) -> ProviderResult<SearchResult> {
        let catalog_limit = limit.clamp(1, 50);
        let (albums, artists) = tokio::join!(
            ytm::innertube::search_albums(&self.ytm.client, &[], query, catalog_limit),
            ytm::innertube::search_artists(&self.ytm.client, &[], query, catalog_limit),
        );
        let albums = albums.unwrap_or_default();
        let artists = artists.unwrap_or_default();

        {
            let db = self.db.clone();
            let albums = albums.clone();
            tokio::spawn(async move {
                for album in &albums {
                    if let Err(error) = ytm::remember_search_album(&db, album).await {
                        tracing::debug!("не удалось запомнить альбом {}: {error}", album.title);
                    }
                }
            });
        }

        // Артиста запоминаем сразу, а не в фоне: только после записи в каталог
        // `artist_album_count` знает его имя и отдаёт то же число, что страница
        // артиста, — живой поиск и теневая БД не расходятся.
        let mut artist_rows = Vec::with_capacity(artists.len());
        for artist in artists
            .iter()
            .filter(|artist| !artist.name.trim().is_empty())
        {
            let row = match ytm::remember_search_artist(&self.db, artist).await {
                Ok(row) => row,
                Err(error) => {
                    tracing::debug!("не удалось запомнить артиста {}: {error}", artist.name);
                    ytm::search_artist_row(artist, 0)
                }
            };
            // Артист без альбомов, треков и взаимодействий — шум выдачи,
            // если имя не совпало с запросом точно. Ошибку БД считаем
            // «видим»: лучше показать, чем спрятать всё.
            match ytm::artist_is_visible(&self.db, &row.artist_id, &row.name, query).await {
                Ok(false) => {}
                _ => artist_rows.push(self.ytm_artist_to_artist(&row)),
            }
        }

        Ok(SearchResult {
            // Свежие живые записи с нераспознанным счётчиком (0) в ответ не
            // идут — клиент показывает «songCount: 0»; в каталог они уже
            // запомнены и попадут в выдачу после подтверждения.
            albums: albums
                .iter()
                .filter(|album| album.track_count > 0 && !album.title.trim().is_empty())
                .map(ytm::search_album_row)
                .map(|album| self.ytm_album_to_album(&album))
                .collect(),
            artists: artist_rows,
            tracks: vec![],
        })
    }
}

// We need to import this constant from ytm
const YTM_ARTIST_NAME: &str = "YouTube Music";
/// Старый id `ytm` сохраняется, но отдаёт усечённый каталог.
const ROOT_ALBUM_LIMIT: usize = 200;
/// Одна группа букв: примерно 70–90 КБ ответа.
const GROUP_ALBUM_LIMIT: usize = 200;

#[async_trait]
impl Provider for YtProvider {
    async fn search(&self, query: &str, limit: usize) -> ProviderResult<SearchResult> {
        if !self.config.ytm_enabled {
            return Ok(SearchResult::default());
        }

        let shadow = self.shadow_search(query, limit).await.unwrap_or_else(|e| {
            warn!("YT shadow search failed: {}", e);
            RankedSearch::default()
        });
        let live = tokio::time::timeout(
            LIVE_SEARCH_TIMEOUT,
            self.execute_with_circuit(|| async { self.live_search(query, limit).await }),
        )
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default();

        let RankedSearch {
            tracks,
            albums,
            artists,
        } = shadow;
        let mut tracks = tracks;
        let mut albums = albums;
        let mut artists = artists;
        tracks.extend(live.tracks.into_iter().map(|track| (track, 0)));
        albums.extend(live.albums.into_iter().map(|album| (album, 0)));
        artists.extend(live.artists.into_iter().map(|artist| (artist, 0)));

        Ok(SearchResult {
            tracks: rank_items(
                tracks,
                query,
                |track| (track.title.clone(), track.artist.clone()),
                |track| {
                    format!(
                        "{}|{}",
                        track.title.trim().to_lowercase(),
                        track.artist.trim().to_lowercase()
                    )
                },
                limit,
            ),
            albums: rank_items(
                albums,
                query,
                |album| (album.name.clone(), album.artist.clone()),
                |album| album.id.clone(),
                limit,
            ),
            artists: rank_items(
                artists,
                query,
                |artist| (artist.name.clone(), String::new()),
                |artist| artist.id.clone(),
                limit,
            ),
        })
    }

    async fn album(&self, id: &str) -> ProviderResult<Album> {
        if !self.config.ytm_enabled {
            return Err(ProviderError::NotFound("YouTube Music not enabled".into()));
        }

        let album_id = ytm::canonical_id(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid YT album ID: {}", id)))?;

        // Обновляем альбом из YT Music, но без сети и побочного сервиса
        // открываем то, что уже лежит в теневой БД.
        let refreshed = self
            .execute_with_circuit(|| async {
                Ok::<bool, ProviderError>(
                    ytm::sync_album(&self.ytm, &self.db, &album_id)
                        .await
                        .is_some(),
                )
            })
            .await?;
        debug!("YT album {} refreshed: {}", album_id, refreshed);

        let ytm_album = ytm::album_by_id(&self.db, &album_id)
            .await
            .ok_or_else(|| ProviderError::NotFound("Album not found".into()))?;

        let tracks =
            ytm::album_tracks_struct(&self.db, &ytm_album.id, &ytm_album.artist, &ytm_album.album)
                .await
                .map_err(|e| ProviderError::Upstream(e.to_string()))?;

        let mut album = self.ytm_album_to_album(&ytm_album);
        album.tracks = tracks
            .into_iter()
            .map(|t| {
                let meta = TrackMeta {
                    album_id: ytm_album.id.clone(),
                    artist_id: ytm_album.artist_id.clone(),
                    video_id: t.video_id,
                    title: t.title,
                    artist: t.artist,
                    album: t.album,
                    duration_ms: t.duration_secs * 1000,
                    thumbnail: t.thumbnail,
                    created_at: t.created_at,
                    year: t.year,
                    genre: t.genre,
                    track: t.track,
                };
                self.track_meta_to_track(&meta, false)
            })
            .collect();

        Ok(album)
    }

    async fn artist(&self, id: &str) -> ProviderResult<Artist> {
        if !self.config.ytm_enabled {
            return Err(ProviderError::NotFound("YouTube Music not enabled".into()));
        }

        let artist_id = ytm::canonical_id(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid YT artist ID: {}", id)))?;

        // «YouTube Music · A–E» — группа каталога: только её альбомы.
        if let Some(group) = ytm::group_by_id(&artist_id) {
            let albums = ytm::albums(&self.db)
                .await
                .map_err(|e| ProviderError::Upstream(e.to_string()))?;
            let group_albums: Vec<_> = albums
                .into_iter()
                .filter(|album| ytm::group_for(&album.artist).id == group.id)
                .collect();
            let album_count = group_albums.len() as i64;
            return Ok(Artist {
                id: group.id.to_string(),
                name: group.name(),
                album_count,
                cover_art: group.id.to_string(),
                artist_image_url: None,
                albums: group_albums
                    .iter()
                    .take(GROUP_ALBUM_LIMIT)
                    .map(|a| self.ytm_album_to_album(a))
                    .collect(),
            });
        }

        if self.is_catalog_root(&artist_id) {
            return self.recent_catalog("").await;
        }

        // Обновляем артиста из YT Music; без сети отдаём то, что уже
        // накопилось в теневой БД.
        let refreshed = self
            .execute_with_circuit(|| async {
                Ok::<bool, ProviderError>(
                    ytm::sync_artist(&self.ytm, &self.db, &artist_id)
                        .await
                        .is_some(),
                )
            })
            .await?;
        debug!("YT artist {} refreshed: {}", artist_id, refreshed);

        let albums = ytm::albums_by_artist(&self.db, &artist_id)
            .await
            .map_err(|e| ProviderError::Upstream(e.to_string()))?;
        let album_count = ytm::artist_album_count(&self.db, &artist_id)
            .await
            .map_err(|e| ProviderError::Upstream(e.to_string()))?;

        let ytm_artist = match ytm::artist_by_id(&self.db, &artist_id).await {
            Some(artist) => artist,
            None if albums.is_empty() => {
                return Err(ProviderError::NotFound("Artist not found".into()));
            }
            None => {
                let name = albums.first().map(|a| a.artist.clone()).unwrap_or_default();
                YtmArtist {
                    artist_id: artist_id.clone(),
                    browse_id: String::new(),
                    name,
                    thumbnail: String::new(),
                    description: String::new(),
                    created_at: 0,
                    album_count,
                }
            }
        };

        let mut artist = self.ytm_artist_to_artist(&ytm_artist);
        artist.album_count = album_count;
        artist.albums = albums.iter().map(|a| self.ytm_album_to_album(a)).collect();

        Ok(artist)
    }

    async fn track(&self, id: &str) -> ProviderResult<Track> {
        if !self.config.ytm_enabled {
            return Err(ProviderError::NotFound("YouTube Music not enabled".into()));
        }

        let video_id = ytm::canonical_id(id)
            .and_then(|canonical| ytm::video_id(&canonical).map(str::to_string))
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid YT track ID: {}", id)))?;

        let meta = self.ensure_meta(&video_id, "").await?;
        Ok(self.track_meta_to_track(&meta, false))
    }

    async fn stream(
        &self,
        id: &str,
        user_id: &str,
        headers: &HeaderMap,
    ) -> ProviderResult<Response> {
        if !self.config.ytm_enabled {
            return Err(ProviderError::NotFound("YouTube Music not enabled".into()));
        }

        let video_id = ytm::canonical_id(id)
            .and_then(|canonical| ytm::video_id(&canonical).map(str::to_string))
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid YT track ID: {}", id)))?;

        self.execute_with_circuit(|| async {
            ytm::serve_stream(
                &self.ytm,
                &self.db,
                &self.config,
                user_id,
                &video_id,
                headers,
            )
            .await
            .map_err(|e| ProviderError::Upstream(e.to_string()))
        })
        .await
    }

    async fn like(&self, id: &str, user_id: &str, on: bool) -> ProviderResult<()> {
        if !self.config.ytm_enabled {
            return Err(ProviderError::NotFound("YouTube Music not enabled".into()));
        }

        let video_id = ytm::canonical_id(id)
            .and_then(|canonical| ytm::video_id(&canonical).map(str::to_string))
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid YT track ID: {}", id)))?;

        // Ensure metadata exists
        let _meta = self.ensure_meta(&video_id, user_id).await?;

        // Record in local stars table
        let track_id = self.make_track_id(&video_id);
        if on {
            sqlx::query(
                "INSERT OR IGNORE INTO stars (user_id, item_id, item_type, created_at)
                 VALUES (?, ?, 'track', ?)",
            )
            .bind(user_id)
            .bind(&track_id)
            .bind(chrono::Utc::now().timestamp())
            .execute(&self.db)
            .await
            .map_err(|e| ProviderError::Internal(e.to_string()))?;
        } else {
            // Снимаем и старую запись `yt:<video>` от промежуточной сборки.
            sqlx::query(
                "DELETE FROM stars WHERE user_id = ? AND item_type = 'track' AND item_id IN (?, ?)",
            )
            .bind(user_id)
            .bind(&track_id)
            .bind(format!("{}{}", ytm::LEGACY_PREFIX, video_id))
            .execute(&self.db)
            .await
            .map_err(|e| ProviderError::Internal(e.to_string()))?;
        }

        // Queue YT Music like/dislike via outbox
        crate::scrobble::queue_ytm_like(&self.db, user_id, &video_id, on)
            .await
            .map_err(|e| ProviderError::Internal(e.to_string()))?;

        Ok(())
    }

    async fn top_songs(&self, artist: &str, count: usize) -> ProviderResult<Vec<Track>> {
        if !self.config.ytm_enabled {
            return Ok(vec![]);
        }

        // Search for artist and get their top tracks
        let tracks = self
            .execute_with_circuit(|| async {
                ytm::search_shadow_songs(&self.db, artist, count * 2)
                    .await
                    .map_err(|e| ProviderError::Upstream(e.to_string()))
            })
            .await
            .unwrap_or_default();

        let mut result = Vec::new();
        for song in tracks.into_iter().take(count) {
            if let Ok(meta) = self.ensure_meta(&song.video_id, "").await {
                result.push(self.track_meta_to_track(&meta, false));
            }
        }
        Ok(result)
    }

    async fn similar_songs(&self, seed_id: &str, count: usize) -> ProviderResult<Vec<Track>> {
        if !self.config.ytm_enabled {
            return Ok(vec![]);
        }

        let video_id = ytm::canonical_id(seed_id)
            .and_then(|canonical| ytm::video_id(&canonical).map(str::to_string))
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid YT track ID: {}", seed_id)))?;

        // Get radio/next tracks from YT Music (fallback to search for now)
        let tracks = self
            .execute_with_circuit(|| async {
                let meta = self.ensure_meta(&video_id, "").await?;
                // Use search for similar tracks based on artist
                crate::ytm::search_shadow_songs(&self.db, &meta.artist, count * 2)
                    .await
                    .map_err(|e| ProviderError::Upstream(e.to_string()))
            })
            .await
            .unwrap_or_default();

        let mut result = Vec::new();
        for song in tracks.into_iter().take(count) {
            if let Ok(meta) = self.ensure_meta(&song.video_id, "").await {
                result.push(self.track_meta_to_track(&meta, false));
            }
        }
        Ok(result)
    }

    async fn random_songs(&self, count: usize, user_id: &str) -> ProviderResult<Vec<Track>> {
        if !self.config.ytm_enabled {
            return Ok(vec![]);
        }

        // Get random tracks from shadow DB, excluding disliked
        let disliked: HashSet<String> = sqlx::query_scalar(
            "SELECT item_id FROM dislikes WHERE user_id = ? AND item_type = 'track'",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await
        .unwrap_or_default()
        .into_iter()
        .collect();

        let tracks: Vec<(String, String, String, String, i64, i64,String,String)> = sqlx::query_as(
            "SELECT video_id, title, artist, album, duration_ms, created_at,catalog_id,coalesce((SELECT artist_id FROM ytm_albums WHERE album_id=catalog_id),'')
             FROM ytm_tracks
             WHERE video_id NOT IN (SELECT item_id FROM dislikes WHERE user_id = ? AND item_type = 'track')
             ORDER BY RANDOM() LIMIT ?"
        )
        .bind(user_id)
        .bind((count * 2) as i64)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let mut result = Vec::new();
        for (video_id, title, artist, album, duration_ms, created, album_id, artist_id) in tracks {
            let id = self.make_track_id(&video_id);
            if disliked.contains(&id) || result.len() >= count {
                continue;
            }
            let meta = TrackMeta {
                album_id,
                artist_id,
                video_id,
                title,
                artist,
                album,
                duration_ms,
                thumbnail: String::new(),
                created_at: created,
                year: None,
                genre: None,
                track: None,
            };
            result.push(self.track_meta_to_track(&meta, false));
        }
        Ok(result)
    }

    async fn starred(&self, user_id: &str) -> ProviderResult<SearchResult> {
        if !self.config.ytm_enabled {
            return Ok(SearchResult {
                artists: vec![],
                albums: vec![],
                tracks: vec![],
            });
        }

        let starred_ids: Vec<String> = sqlx::query_scalar(
            "SELECT item_id FROM stars WHERE user_id = ? AND item_type = 'track'
             AND (item_id LIKE 'ytm-%' OR item_id LIKE 'yt:%')",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let mut tracks = Vec::new();
        for id in starred_ids {
            // Канонический id — `ytm-<video>`; `yt:<video>` писали промежуточные сборки.
            let Some(canonical) = ytm::canonical_id(&id) else {
                continue;
            };
            let Some(video_id) = ytm::video_id(&canonical) else {
                continue;
            };
            if let Ok(meta) = self.ensure_meta(video_id, user_id).await {
                tracks.push(self.track_meta_to_track(&meta, true));
            }
        }

        Ok(SearchResult {
            artists: vec![],
            albums: vec![],
            tracks,
        })
    }

    async fn album_list(
        &self,
        list_type: &str,
        size: usize,
        offset: usize,
    ) -> ProviderResult<Vec<Album>> {
        if !self.config.ytm_enabled {
            return Ok(vec![]);
        }

        // Only support basic types for YT
        if list_type != "alphabeticalByName" && list_type != "newest" {
            return Ok(vec![]);
        }

        let order = if list_type == "newest" {
            "created_at DESC"
        } else {
            "title COLLATE NOCASE"
        };

        let rows: Vec<(String, String, String, String, i64, i64, i64, Option<String>, i64)> = sqlx::query_as(&format!(
            "SELECT album_id, title, artist, artist_id, track_count, duration_ms, COALESCE(year, 0), genre, created_at
             FROM ytm_albums
             WHERE title != ?
             ORDER BY {} LIMIT ? OFFSET ?",
            order
        ))
        .bind(ytm::NO_ALBUM)
        .bind(size as i64)
        .bind(offset as i64)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(
                |(id, title, artist, artist_id, count, duration, year, genre, created)| Album {
                    id: id.clone(),
                    name: title,
                    artist: artist.clone(),
                    artist_id: if artist_id.is_empty() {
                        self.make_artist_id(&artist)
                    } else {
                        artist_id
                    },
                    track_count: count,
                    duration_secs: duration / 1000,
                    year: if year == 0 { None } else { Some(year) },
                    genre,
                    cover_art: id,
                    created_at: created,
                    tracks: vec![],
                },
            )
            .collect())
    }
}
