//! Hub that routes requests to the appropriate provider by ID prefix
//! and merges search results from multiple providers.

use super::*;
use crate::config::Config;
use sqlx::SqlitePool;
use std::sync::Arc;
use tracing::warn;

pub struct Hub {
    local: Arc<LocalProvider>,
    yt: Arc<YtProvider>,
    live: Arc<dyn LiveSearch>,
}

impl Hub {
    pub fn new(db: SqlitePool, ytm: Arc<YtmState>, config: Config) -> Self {
        let local = Arc::new(LocalProvider::new(db.clone()));
        let yt = Arc::new(YtProvider::new(db, ytm, config));
        Self {
            local,
            yt,
            live: Arc::new(InnerTubeLive),
        }
    }

    /// Подменяет живой InnerTube-поиск: тесты проверяют бюджет времени без
    /// сети.
    pub fn with_live(mut self, live: Arc<dyn LiveSearch>) -> Self {
        self.live = live;
        self
    }

    pub fn local(&self) -> &LocalProvider {
        &self.local
    }

    pub fn yt(&self) -> &YtProvider {
        &self.yt
    }

    /// Приводит id к каноническому виду. Канонический формат — `ytm-…`
    /// (`ytm`, `ytm-<video>`, `ytm-album-<hash>`, `ytm-artist-<hash>`);
    /// `yt:`-id, которые писали промежуточные сборки, возвращаются к нему.
    /// Голый локальный id получает префикс `l:`.
    fn normalize_legacy_id(id: &str) -> String {
        if id == crate::ytm::ARTIST_ID || id.starts_with(crate::ytm::ID_PREFIX) {
            // Уже канонический id YouTube Music
            id.to_string()
        } else if let Some(rest) = id.strip_prefix(YT_PREFIX) {
            // yt:<video> -> ytm-<video>, yt:album-<hash> -> ytm-album-<hash>
            format!("{}{}", crate::ytm::ID_PREFIX, rest)
        } else if id.starts_with(LOCAL_PREFIX) {
            id.to_string()
        } else {
            // Bare ID - assume local (matches old behavior where IDs were just DB keys)
            format!("{}{}", LOCAL_PREFIX, id)
        }
    }

    /// Провайдер, которому принадлежит id, вместе с канонической формой id.
    /// Провайдер получает именно её: голый локальный ключ превращается в `l:…`,
    /// `yt:`-id — в `ytm-…`.
    fn route(&self, id: &str) -> (&dyn Provider, String) {
        let normalized = Self::normalize_legacy_id(id);
        let provider: &dyn Provider = if normalized.starts_with(LOCAL_PREFIX) {
            self.local.as_ref()
        } else {
            self.yt.as_ref()
        };
        (provider, normalized)
    }

    /// Поиск по всем источникам. Теневая БД отдаётся сразу, живой InnerTube
    /// (альбомы и артисты) идёт параллельно со своим бюджетом времени;
    /// найденное им запоминается в каталог фоновой задачей. Порядок —
    /// релевантность, затем число прослушиваний; дубли убираются без
    /// пересортировки по алфавиту.
    pub async fn search(&self, query: &str, limit: usize) -> ProviderResult<SearchResult> {
        let shadow = self.yt.shadow_search(query, limit);
        let live = tokio::time::timeout(
            super::yt::LIVE_SEARCH_TIMEOUT,
            self.live.search(self.yt.as_ref(), query, limit),
        );
        let local = self.local.search(query, limit);

        let (shadow, live, local) = tokio::join!(shadow, live, local);

        let mut tracks: Vec<(Track, i64)> = Vec::new();
        let mut albums: Vec<(Album, i64)> = Vec::new();
        let mut artists: Vec<(Artist, i64)> = Vec::new();

        match shadow {
            Ok(hits) => {
                tracks.extend(hits.tracks);
                albums.extend(hits.albums);
                artists.extend(hits.artists);
            }
            Err(error) => warn!("shadow search failed: {}", error),
        }
        if let Ok(Ok(found)) = live {
            tracks.extend(found.tracks.into_iter().map(|track| (track, 0)));
            albums.extend(found.albums.into_iter().map(|album| (album, 0)));
            artists.extend(found.artists.into_iter().map(|artist| (artist, 0)));
        }
        if let Ok(found) = local {
            let ids: Vec<String> = found
                .tracks
                .iter()
                .map(|track| crate::scrobble::normalize_track_id(&track.id).to_string())
                .collect();
            let plays = crate::db::play_counts(&self.yt.db, &ids)
                .await
                .unwrap_or_default();
            tracks.extend(found.tracks.into_iter().map(|track| {
                let count = plays
                    .get(crate::scrobble::normalize_track_id(&track.id))
                    .copied()
                    .unwrap_or(0);
                (track, count)
            }));
            albums.extend(found.albums.into_iter().map(|album| (album, 0)));
            artists.extend(found.artists.into_iter().map(|artist| (artist, 0)));
        }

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

    pub async fn album(&self, id: &str) -> ProviderResult<Album> {
        let (provider, id) = self.route(id);
        provider.album(&id).await
    }

    pub async fn artist(&self, id: &str) -> ProviderResult<Artist> {
        let (provider, id) = self.route(id);
        provider.artist(&id).await
    }

    pub async fn track(&self, id: &str) -> ProviderResult<Track> {
        let (provider, id) = self.route(id);
        provider.track(&id).await
    }

    pub async fn stream(
        &self,
        id: &str,
        user_id: &str,
        headers: &HeaderMap,
    ) -> ProviderResult<Response> {
        let (provider, id) = self.route(id);
        provider.stream(&id, user_id, headers).await
    }

    pub async fn like(&self, id: &str, user_id: &str, on: bool) -> ProviderResult<()> {
        let (provider, id) = self.route(id);
        provider.like(&id, user_id, on).await
    }

    pub async fn top_songs(&self, artist: &str, count: usize) -> ProviderResult<Vec<Track>> {
        // Try local first, then YT
        let local = self
            .local
            .top_songs(artist, count)
            .await
            .unwrap_or_default();
        if local.len() >= count {
            return Ok(local);
        }

        let mut result = local;
        let remaining = count - result.len();
        if let Ok(yt) = self.yt.top_songs(artist, remaining).await {
            result.extend(yt);
        }
        Ok(result)
    }

    pub async fn similar_songs(&self, seed_id: &str, count: usize) -> ProviderResult<Vec<Track>> {
        let (provider, seed_id) = self.route(seed_id);
        provider.similar_songs(&seed_id, count).await
    }

    pub async fn random_songs(&self, count: usize, user_id: &str) -> ProviderResult<Vec<Track>> {
        // Mix local and YT random songs
        let local_count = count / 2;
        let yt_count = count - local_count;

        let (local, yt) = tokio::join!(
            self.local.random_songs(local_count, user_id),
            self.yt.random_songs(yt_count, user_id)
        );

        let mut result = Vec::new();
        if let Ok(mut l) = local {
            result.append(&mut l);
        }
        if let Ok(mut y) = yt {
            result.append(&mut y);
        }

        // Shuffle the combined result
        use rand::seq::SliceRandom;
        let mut rng = rand::thread_rng();
        result.shuffle(&mut rng);

        result.truncate(count);
        Ok(result)
    }

    pub async fn starred(&self, user_id: &str) -> ProviderResult<SearchResult> {
        let (local, yt) = tokio::join!(self.local.starred(user_id), self.yt.starred(user_id));

        let mut merged = SearchResult {
            artists: Vec::new(),
            albums: Vec::new(),
            tracks: Vec::new(),
        };

        if let Ok(l) = local {
            merged.artists.extend(l.artists);
            merged.albums.extend(l.albums);
            merged.tracks.extend(l.tracks);
        }
        if let Ok(y) = yt {
            merged.artists.extend(y.artists);
            merged.albums.extend(y.albums);
            merged.tracks.extend(y.tracks);
        }

        // Sort tracks by created_at desc
        merged
            .tracks
            .sort_by_key(|track| std::cmp::Reverse(track.created_at));

        Ok(merged)
    }

    pub async fn album_list(
        &self,
        list_type: &str,
        size: usize,
        offset: usize,
    ) -> ProviderResult<Vec<Album>> {
        let (local, yt) = tokio::join!(
            self.local.album_list(list_type, size, offset),
            self.yt.album_list(list_type, size, offset)
        );

        let mut merged = Vec::new();
        if let Ok(mut l) = local {
            merged.append(&mut l);
        }
        if let Ok(mut y) = yt {
            merged.append(&mut y);
        }

        // Sort based on list_type
        match list_type {
            "newest" | "recent" => merged.sort_by_key(|album| std::cmp::Reverse(album.created_at)),
            "byYear" => merged.sort_by_key(|album| std::cmp::Reverse(album.year.unwrap_or(0))),
            "alphabeticalByArtist" => {
                merged.sort_by(|a, b| a.artist.cmp(&b.artist).then(a.name.cmp(&b.name)))
            }
            _ => merged.sort_by_key(|album| album.name.clone()),
        }

        merged.truncate(size);
        Ok(merged)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_ids_stay_in_canonical_form() {
        assert_eq!(Hub::normalize_legacy_id("ytm"), "ytm");
        assert_eq!(Hub::normalize_legacy_id("ytm-album-abc"), "ytm-album-abc");
        assert_eq!(Hub::normalize_legacy_id("ytm-artist-abc"), "ytm-artist-abc");
        assert_eq!(Hub::normalize_legacy_id("yt:abc"), "ytm-abc");
        assert_eq!(Hub::normalize_legacy_id("yt:album-abc"), "ytm-album-abc");
        assert_eq!(Hub::normalize_legacy_id("abc"), "l:abc");
        assert_eq!(Hub::normalize_legacy_id("l:abc"), "l:abc");
    }

    #[tokio::test]
    async fn legacy_ytm_ids_open_through_the_hub() {
        let db = crate::db::test_pool().await;
        let album_id = crate::ytm::album_id_for("PSY", "Psy 6");
        sqlx::query(
            "INSERT INTO ytm_tracks
                 (video_id, title, artist, album, duration_ms, year, created_at, last_used_at)
             VALUES ('9bZkp7q19f0', 'Gangnam Style', 'PSY', 'Psy 6', 253000, 2012, 1, 1)",
        )
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO ytm_albums (album_id, title, artist, created_at, synced_at)
             VALUES (?, 'Psy 6', 'PSY', 1, 1)",
        )
        .bind(&album_id)
        .execute(&db)
        .await
        .unwrap();

        crate::ytm::catalog::migrate(&db).await.unwrap();
        let ytm = Arc::new(crate::ytm::YtmState::new(None, None).unwrap());
        let hub = Hub::new(db.clone(), ytm, Config::default());

        // «YouTube Music» (id `ytm`) из getArtists снова открывается каталогом.
        let artist = hub.artist("ytm").await.expect("виртуальный артист");
        assert_eq!(artist.id, "ytm");
        assert_eq!(artist.album_count, 1);
        assert_eq!(artist.albums[0].id, album_id);
        assert_eq!(artist.albums[0].track_count, 1);

        // Канонический `ytm-album-…` и промежуточный `yt:album-…` — один альбом.
        let legacy = format!(
            "yt:album-{}",
            album_id.trim_start_matches(crate::ytm::ALBUM_PREFIX)
        );
        assert_eq!(hub.album(&album_id).await.unwrap().id, album_id);
        assert_eq!(hub.album(&legacy).await.unwrap().id, album_id);
    }

    #[tokio::test]
    async fn ytm_catalog_is_split_into_letter_groups() {
        let db = crate::db::test_pool().await;
        for (video, artist, album) in [
            ("a1", "Adele", "25"),
            ("r1", "Radiohead", "OK Computer"),
            ("m1", "Мумий Тролль", "Морская"),
        ] {
            sqlx::query(
                "INSERT INTO ytm_tracks
                     (video_id, title, artist, album, duration_ms, created_at, last_used_at)
                 VALUES (?, 'Song', ?, ?, 200000, 1, 1)",
            )
            .bind(video)
            .bind(artist)
            .bind(album)
            .execute(&db)
            .await
            .unwrap();
        }
        crate::ytm::catalog::migrate(&db).await.unwrap();
        let ytm = Arc::new(crate::ytm::YtmState::new(None, None).unwrap());
        let hub = Hub::new(db, ytm, Config::default());

        // Старый id `ytm` остаётся рабочим, но каталог усечён.
        let root = hub.artist("ytm").await.expect("виртуальный артист");
        assert_eq!(root.album_count, 3);
        assert_eq!(root.albums.len(), 3);

        let latin = hub.artist("ytm-group-a-e").await.unwrap();
        assert_eq!(latin.name, "YouTube Music · A–E");
        assert_eq!(latin.album_count, 1);
        assert_eq!(latin.albums[0].artist, "Adele");
        assert_eq!(
            hub.artist("ytm-group-p-t").await.unwrap().albums[0].artist,
            "Radiohead"
        );

        let cyrillic = hub.artist("ytm-group-cyr-m-r").await.unwrap();
        assert_eq!(cyrillic.album_count, 1);
        assert_eq!(cyrillic.albums[0].artist, "Мумий Тролль");

        assert!(hub.artist("ytm-group-u-z").await.unwrap().albums.is_empty());
    }

    #[tokio::test]
    async fn ytm_group_response_is_capped_for_mobile_clients() {
        let db = crate::db::test_pool().await;
        for index in 0..520 {
            sqlx::query(
                "INSERT INTO ytm_tracks
                     (video_id, title, artist, album, duration_ms, created_at, last_used_at)
                 VALUES (?, 'Song', 'Adele', ?, 200000, 1, 1)",
            )
            .bind(format!("adele-{index}"))
            .bind(format!("Album {index}"))
            .execute(&db)
            .await
            .unwrap();
        }
        crate::ytm::catalog::migrate(&db).await.unwrap();
        let ytm = Arc::new(crate::ytm::YtmState::new(None, None).unwrap());
        let hub = Hub::new(db, ytm, Config::default());

        let group = hub.artist("ytm-group-a-e").await.unwrap();
        assert_eq!(group.album_count, 520);
        assert_eq!(group.albums.len(), 200);
        let size = serde_json::to_vec(&group.albums).unwrap().len();
        assert!(size < 200 * 1024, "ответ группы {size} байт");

        // Старый корневой id усечён до 200 альбомов, а не отдаёт весь каталог.
        let root = hub.artist("ytm").await.unwrap();
        assert_eq!(root.album_count, 200);
        assert_eq!(root.albums.len(), 200);
    }

    /// Subsonic-клиенты перематывают через Range: заголовки должны дойти
    /// до провайдера, а не потеряться в Hub.
    #[tokio::test]
    async fn stream_passes_range_headers_to_the_provider() {
        use axum::http::{header, HeaderMap, StatusCode};

        let db = crate::db::test_pool().await;
        let dir = std::env::temp_dir().join(format!("rustream-hub-stream-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("track.mp3");
        std::fs::write(&path, vec![7u8; 64 * 1024]).unwrap();

        sqlx::query(
            "INSERT INTO artists (artist_id, name, created_at) VALUES ('ar1', 'Artist', 1)",
        )
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO albums (album_id, artist_id, title, created_at) VALUES ('a1', 'ar1', 'Album', 1)",
        )
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO tracks
                 (track_id, album_id, artist_id, title, duration_ms, file_path, file_size, content_type, created_at)
             VALUES ('t1', 'a1', 'ar1', 'Track', 1000, ?, 65536, 'audio/mpeg', 1)",
        )
        .bind(path.to_string_lossy().to_string())
        .execute(&db)
        .await
        .unwrap();

        let ytm = Arc::new(crate::ytm::YtmState::new(None, None).unwrap());
        let hub = Hub::new(db.clone(), ytm, Config::default());

        let mut headers = HeaderMap::new();
        headers.insert(header::RANGE, "bytes=0-1023".parse().unwrap());
        let response = hub.stream("t1", "alice", &headers).await.unwrap();

        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(body.len(), 1024);

        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod search_tests {
    use super::*;
    use std::future::Future;
    use std::pin::Pin;
    use std::time::{Duration, Instant};

    fn empty_search() -> SearchResult {
        SearchResult {
            artists: vec![],
            albums: vec![],
            tracks: vec![],
        }
    }

    /// Живой поиск без сети: теневую БД проверяем в изоляции от InnerTube.
    struct SilentLive;

    impl LiveSearch for SilentLive {
        fn search<'a>(
            &'a self,
            _provider: &'a YtProvider,
            _query: &'a str,
            _limit: usize,
        ) -> Pin<Box<dyn Future<Output = ProviderResult<SearchResult>> + Send + 'a>> {
            Box::pin(async { Ok(empty_search()) })
        }
    }

    /// Живой InnerTube, который отвечает через `delay` с одним альбомом.
    struct SlowLive {
        delay: Duration,
        album: Album,
    }

    impl LiveSearch for SlowLive {
        fn search<'a>(
            &'a self,
            _provider: &'a YtProvider,
            _query: &'a str,
            _limit: usize,
        ) -> Pin<Box<dyn Future<Output = ProviderResult<SearchResult>> + Send + 'a>> {
            let delay = self.delay;
            let album = self.album.clone();
            Box::pin(async move {
                tokio::time::sleep(delay).await;
                Ok(SearchResult {
                    artists: vec![],
                    albums: vec![album],
                    tracks: vec![],
                })
            })
        }
    }

    fn test_hub(db: &sqlx::SqlitePool, live: Arc<dyn LiveSearch>) -> Hub {
        let ytm = Arc::new(crate::ytm::YtmState::new(None, None).unwrap());
        Hub::new(db.clone(), ytm, Config::default()).with_live(live)
    }

    async fn seed_artist(db: &sqlx::SqlitePool, artist_id: &str, name: &str) {
        sqlx::query(
            "INSERT INTO ytm_artists (artist_id, name, created_at, synced_at)
             VALUES (?, ?, 1, 1)",
        )
        .bind(artist_id)
        .bind(name)
        .execute(db)
        .await
        .unwrap();
    }

    async fn seed_album(
        db: &sqlx::SqlitePool,
        album_id: &str,
        artist_id: &str,
        artist: &str,
        title: &str,
        track_count: i64,
        confirmed: bool,
    ) {
        sqlx::query(
            "INSERT INTO ytm_albums
                 (album_id, title, artist, artist_id, track_count,
                  track_count_confirmed, created_at, synced_at)
             VALUES (?, ?, ?, ?, ?, ?, 1, 1)",
        )
        .bind(album_id)
        .bind(title)
        .bind(artist)
        .bind(artist_id)
        .bind(track_count)
        .bind(i64::from(confirmed))
        .execute(db)
        .await
        .unwrap();
    }

    /// Артист из теневой БД, 30 его альбомов ещё не открывались
    /// (`track_count = 0`, `synced_at > 0`): поиск обязан их показать.
    #[tokio::test]
    async fn search_finds_artist_and_unopened_albums() {
        let db = crate::db::test_pool().await;
        let artist_id = crate::ytm::artist_id_for("zutomayo");
        seed_artist(&db, &artist_id, "zutomayo").await;
        for i in 0..30 {
            seed_album(
                &db,
                &format!("ytm-album-{i:02}"),
                &artist_id,
                "zutomayo",
                &format!("Album {i:02}"),
                0,
                false,
            )
            .await;
        }
        let hub = test_hub(&db, Arc::new(SilentLive));

        let result = hub.search("zutomayo", 50).await.expect("поиск");

        let artist = result
            .artists
            .iter()
            .find(|a| a.name == "zutomayo")
            .expect("артист из теневой БД найден");
        assert_eq!(
            artist.album_count, 30,
            "album_count считается подзапросом по ytm_albums"
        );
        assert_eq!(
            result.albums.len(),
            30,
            "альбомы без подтверждённого track_count остаются в выдаче"
        );
    }

    /// Синхронизация подтвердила ноль треков или название пустое — только
    /// такие альбомы поиск прячет.
    #[tokio::test]
    async fn search_hides_only_confirmed_empty_albums() {
        let db = crate::db::test_pool().await;
        let artist_id = crate::ytm::artist_id_for("zutomayo");
        seed_artist(&db, &artist_id, "zutomayo").await;
        seed_album(
            &db,
            "ytm-album-zero",
            &artist_id,
            "zutomayo",
            "Empty",
            0,
            true,
        )
        .await;
        seed_album(
            &db,
            "ytm-album-blank",
            &artist_id,
            "zutomayo",
            "   ",
            0,
            false,
        )
        .await;
        seed_album(
            &db,
            "ytm-album-ok",
            &artist_id,
            "zutomayo",
            "Zutto",
            4,
            false,
        )
        .await;
        let hub = test_hub(&db, Arc::new(SilentLive));

        let result = hub.search("zutomayo", 20).await.expect("поиск");

        let names: Vec<&str> = result.albums.iter().map(|a| a.name.as_str()).collect();
        assert!(!names.contains(&"Empty"), "подтверждённый ноль скрыт");
        assert!(
            !names.iter().any(|name| name.trim().is_empty()),
            "пустое название скрыто"
        );
        assert!(names.contains(&"Zutto"), "живой альбом на месте: {names:?}");
    }

    /// Живой InnerTube отвечает за 5 секунд: выдача всё равно содержит
    /// теневую БД, а поиск укладывается в бюджет ~2 с.
    #[tokio::test]
    async fn shadow_results_survive_slow_live_search() {
        let db = crate::db::test_pool().await;
        let artist_id = crate::ytm::artist_id_for("zutomayo");
        seed_artist(&db, &artist_id, "zutomayo").await;
        seed_album(
            &db,
            "ytm-album-01",
            &artist_id,
            "zutomayo",
            "Zutto",
            0,
            false,
        )
        .await;
        let live_album = Album {
            id: "ytm-album-live".to_string(),
            name: "Live Album".to_string(),
            artist: "Someone".to_string(),
            artist_id: "ytm-artist-someone".to_string(),
            track_count: 5,
            duration_secs: 0,
            year: None,
            genre: None,
            cover_art: "ytm-album-live".to_string(),
            created_at: 1,
            tracks: vec![],
        };
        let hub = test_hub(
            &db,
            Arc::new(SlowLive {
                delay: Duration::from_secs(5),
                album: live_album,
            }),
        );

        let started = Instant::now();
        let result = hub.search("zutomayo", 20).await.expect("поиск");
        let elapsed = started.elapsed();

        let names: Vec<&str> = result.albums.iter().map(|a| a.name.as_str()).collect();
        assert!(names.contains(&"Zutto"), "теневая БД в выдаче: {names:?}");
        assert!(
            elapsed < Duration::from_millis(2000),
            "поиск не ждёт живой InnerTube, занял {elapsed:?}"
        );
    }

    /// Точное совпадение названия/артиста выше частичного: популярность и
    /// алфавит не перебивают релевантность.
    #[tokio::test]
    async fn exact_match_ranks_above_partial() {
        let db = crate::db::test_pool().await;
        for (video_id, title, artist) in [
            ("a1", "A Zutto Song", "Someone"),
            ("b1", "Zutto", "Zutomayo"),
            ("c1", "Zutto (Live)", "Zutomayo"),
        ] {
            sqlx::query(
                "INSERT INTO ytm_tracks
                     (video_id, title, artist, album, duration_ms, created_at, last_used_at)
                 VALUES (?, ?, ?, 'Album', 200000, 1, 1)",
            )
            .bind(video_id)
            .bind(title)
            .bind(artist)
            .execute(&db)
            .await
            .unwrap();
        }
        // «A Zutto Song» слушали чаще всех — релевантность важнее.
        for _ in 0..10 {
            sqlx::query(
                "INSERT INTO plays (user_id, track_id, started_at, completed, scrobbled)
                 VALUES ('alice', 'ytm-a1', 1, 1, 1)",
            )
            .execute(&db)
            .await
            .unwrap();
        }
        let hub = test_hub(&db, Arc::new(SilentLive));

        let result = hub.search("zutto", 10).await.expect("поиск");

        let titles: Vec<&str> = result.tracks.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Zutto", "Zutto (Live)", "A Zutto Song"],
            "точное совпадение выше префикса и подстроки"
        );
    }
}
