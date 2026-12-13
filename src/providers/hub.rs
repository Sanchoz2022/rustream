//! Hub that routes requests to the appropriate provider by ID prefix
//! and merges search results from multiple providers.

use super::*;
use crate::config::Config;
use sqlx::SqlitePool;
use std::sync::Arc;

pub struct Hub {
    local: Arc<LocalProvider>,
    yt: Arc<YtProvider>,
}

impl Hub {
    pub fn new(db: SqlitePool, ytm: Arc<YtmState>, config: Config) -> Self {
        let local = Arc::new(LocalProvider::new(db.clone()));
        let yt = Arc::new(YtProvider::new(db, ytm, config));
        Self { local, yt }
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

    /// Search across all providers in parallel and merge results
    pub async fn search(&self, query: &str, limit: usize) -> ProviderResult<SearchResult> {
        let local_limit = limit;
        let yt_limit = limit;

        let (local_result, yt_result) =
            tokio::join!(self.local.search(query, local_limit), async {
                // YT search with shorter timeout for better UX
                tokio::time::timeout(
                    std::time::Duration::from_secs(2),
                    self.yt.search(query, yt_limit),
                )
                .await
            });

        let mut merged = SearchResult {
            artists: Vec::new(),
            albums: Vec::new(),
            tracks: Vec::new(),
        };

        // Add local results first (instant)
        if let Ok(local) = local_result {
            merged.artists.extend(local.artists);
            merged.albums.extend(local.albums);
            merged.tracks.extend(local.tracks);
        }

        // Add YT results if available
        if let Ok(Ok(yt)) = yt_result {
            merged.artists.extend(yt.artists);
            merged.albums.extend(yt.albums);
            merged.tracks.extend(yt.tracks);
        }

        // Deduplicate tracks by title+artist
        merged
            .tracks
            .sort_by(|a, b| a.title.cmp(&b.title).then(a.artist.cmp(&b.artist)));
        merged
            .tracks
            .dedup_by(|a, b| a.title == b.title && a.artist == b.artist);

        // Limit total results
        merged.tracks.truncate(limit);
        merged.albums.truncate(limit);
        merged.artists.truncate(limit);

        Ok(merged)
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
        let ytm = Arc::new(crate::ytm::YtmState::new(None, None).unwrap());
        let hub = Hub::new(db, ytm, Config::default());

        let group = hub.artist("ytm-group-a-e").await.unwrap();
        assert_eq!(group.album_count, 520);
        assert_eq!(group.albums.len(), 200);
        let size = serde_json::to_vec(&group.albums).unwrap().len();
        assert!(size < 500 * 1024, "ответ группы {size} байт");

        // Старый корневой id усечён до 500 альбомов, а не отдаёт весь каталог.
        let root = hub.artist("ytm").await.unwrap();
        assert_eq!(root.album_count, 520);
        assert_eq!(root.albums.len(), 500);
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
