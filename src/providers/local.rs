//! Local library provider implementation.

use super::*;
use crate::db;
use crate::scrobble;
use axum::{http::HeaderMap, response::Response};
use sqlx::SqlitePool;

#[derive(sqlx::FromRow)]
struct TrackRow {
    track_id: String,
    title: String,
    artist: String,
    artist_id: String,
    album: String,
    album_id: String,
    track_number: i64,
    duration_ms: i64,
    year: i64,
    genre: Option<String>,
    suffix: String,
    content_type: String,
    file_size: i64,
    bitrate: Option<i64>,
    created_at: i64,
}

pub struct LocalProvider {
    pub db: SqlitePool,
}

impl LocalProvider {
    pub fn new(db: SqlitePool) -> Self {
        Self { db }
    }

    fn make_track_id(&self, track_id: &str) -> String {
        format!("{}{}", LOCAL_PREFIX, track_id)
    }

    fn make_album_id(&self, album_id: &str) -> String {
        format!("{}{}", LOCAL_PREFIX, album_id)
    }

    fn make_artist_id(&self, artist_id: &str) -> String {
        format!("{}{}", LOCAL_PREFIX, artist_id)
    }

    fn strip_local_prefix(&self, id: &str) -> Option<String> {
        // Handle new format: l:<id>
        if let Some(rest) = id.strip_prefix(LOCAL_PREFIX) {
            return Some(rest.to_string());
        }
        // Handle legacy format: bare ID (no prefix)
        // Check if it looks like a local ID (exists in database)
        Some(id.to_string())
    }
}

#[async_trait]
impl Provider for LocalProvider {
    async fn search(&self, query: &str, limit: usize) -> ProviderResult<SearchResult> {
        let q = format!("%{}%", query.to_lowercase());
        let lim = limit as i64;

        // Search tracks
        let tracks: Vec<TrackRow> = sqlx::query_as(
            "SELECT t.track_id, t.title, ar.name as artist, ar.artist_id,
                    a.title as album, a.album_id, t.track_number, t.duration_ms,
                    a.year, a.genre, t.suffix, t.content_type, t.file_size,
                    t.bitrate, t.created_at
             FROM tracks t
             JOIN artists ar ON ar.artist_id = t.artist_id
             JOIN albums a ON a.album_id = t.album_id
             WHERE t.title LIKE ? COLLATE NOCASE
                OR ar.name LIKE ? COLLATE NOCASE
                OR a.title LIKE ? COLLATE NOCASE
             LIMIT ?",
        )
        .bind(&q)
        .bind(&q)
        .bind(&q)
        .bind(lim)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let tracks: Vec<Track> = tracks
            .into_iter()
            .map(|t| Track {
                id: self.make_track_id(&t.track_id),
                title: t.title,
                artist: t.artist,
                artist_id: self.make_artist_id(&t.artist_id),
                album: t.album,
                album_id: self.make_album_id(&t.album_id),
                duration_secs: t.duration_ms / 1000,
                track_number: if t.track_number == 0 {
                    None
                } else {
                    Some(t.track_number)
                },
                year: if t.year == 0 { None } else { Some(t.year) },
                genre: t.genre,
                cover_art: self.make_album_id(&t.album_id),
                content_type: t.content_type,
                suffix: t.suffix,
                size: Some(t.file_size),
                bitrate: t.bitrate,
                is_video: false,
                source: "local".to_string(),
                created_at: t.created_at,
            })
            .collect();

        // Search albums
        let albums: Vec<(String, String, String, String, i64, i64, i64, Option<String>, i64)> = sqlx::query_as(
            "SELECT a.album_id, a.title, ar.name, ar.artist_id, a.track_count, a.duration_ms, COALESCE(a.year, 0), a.genre, a.created_at
             FROM albums a
             JOIN artists ar ON ar.artist_id = a.artist_id
             WHERE a.title LIKE ? COLLATE NOCASE
             LIMIT ?"
        )
        .bind(&q)
        .bind(lim)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let albums: Vec<Album> = albums
            .into_iter()
            .map(
                |(id, title, artist, artist_id, count, duration, year, genre, created)| Album {
                    id: self.make_album_id(&id),
                    name: title,
                    artist,
                    artist_id: self.make_artist_id(&artist_id),
                    track_count: count,
                    duration_secs: duration / 1000,
                    year: if year == 0 { None } else { Some(year) },
                    genre,
                    cover_art: self.make_album_id(&id),
                    created_at: created,
                    tracks: vec![],
                },
            )
            .collect();

        // Search artists
        let artists: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT artist_id, name, album_count FROM artists WHERE name LIKE ? COLLATE NOCASE LIMIT ?"
        )
        .bind(&q)
        .bind(lim)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let artists: Vec<Artist> = artists
            .into_iter()
            .map(|(id, name, count)| Artist {
                id: self.make_artist_id(&id),
                name,
                album_count: count,
                cover_art: self.make_artist_id(&id),
                artist_image_url: None,
                albums: vec![],
            })
            .collect();

        Ok(SearchResult {
            artists,
            albums,
            tracks,
        })
    }

    async fn album(&self, id: &str) -> ProviderResult<Album> {
        let local_id = self
            .strip_local_prefix(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid local album ID: {}", id)))?;

        let album_row: Option<(String, String, String, String, i64, i64, i64, Option<String>, i64)> = sqlx::query_as(
            "SELECT a.album_id, a.title, ar.name, ar.artist_id, a.track_count, a.duration_ms, COALESCE(a.year, 0), a.genre, a.created_at
             FROM albums a JOIN artists ar ON ar.artist_id = a.artist_id
             WHERE a.album_id = ?"
        )
        .bind(&local_id)
        .fetch_optional(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let (album_id, title, artist, artist_id, count, duration, year, genre, created) = album_row
            .ok_or_else(|| ProviderError::NotFound(format!("Album not found: {}", local_id)))?;

        let tracks: Vec<TrackRow> = sqlx::query_as(
            "SELECT t.track_id, t.title, ar.name as artist, ar.artist_id,
                    a.title as album, a.album_id, t.track_number, t.duration_ms,
                    a.year, a.genre, t.suffix, t.content_type, t.file_size,
                    t.bitrate, t.created_at
             FROM tracks t
             JOIN artists ar ON ar.artist_id = t.artist_id
             JOIN albums a ON a.album_id = t.album_id
             WHERE t.album_id = ?
             ORDER BY COALESCE(t.track_number, 0), t.title COLLATE NOCASE",
        )
        .bind(&local_id)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let tracks: Vec<Track> = tracks
            .into_iter()
            .map(|t| Track {
                id: self.make_track_id(&t.track_id),
                title: t.title,
                artist: t.artist,
                artist_id: self.make_artist_id(&t.artist_id),
                album: t.album,
                album_id: self.make_album_id(&t.album_id),
                duration_secs: t.duration_ms / 1000,
                track_number: if t.track_number == 0 {
                    None
                } else {
                    Some(t.track_number)
                },
                year: if t.year == 0 { None } else { Some(t.year) },
                genre: t.genre,
                cover_art: self.make_album_id(&t.album_id),
                content_type: t.content_type,
                suffix: t.suffix,
                size: Some(t.file_size),
                bitrate: t.bitrate,
                is_video: false,
                source: "local".to_string(),
                created_at: t.created_at,
            })
            .collect();

        Ok(Album {
            id: self.make_album_id(&album_id),
            name: title,
            artist,
            artist_id: self.make_artist_id(&artist_id),
            track_count: count,
            duration_secs: duration / 1000,
            year: if year == 0 { None } else { Some(year) },
            genre,
            cover_art: self.make_album_id(&album_id),
            created_at: created,
            tracks,
        })
    }

    async fn artist(&self, id: &str) -> ProviderResult<Artist> {
        let local_id = self
            .strip_local_prefix(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid local artist ID: {}", id)))?;

        let artist_row: Option<(String, String, i64)> =
            sqlx::query_as("SELECT artist_id, name, album_count FROM artists WHERE artist_id = ?")
                .bind(&local_id)
                .fetch_optional(&self.db)
                .await
                .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let (artist_id, name, count) = artist_row
            .ok_or_else(|| ProviderError::NotFound(format!("Artist not found: {}", local_id)))?;

        let albums: Vec<(String, String, i64, i64, i64, Option<String>, i64)> = sqlx::query_as(
            "SELECT album_id, title, track_count, duration_ms, COALESCE(year, 0), genre, created_at
             FROM albums WHERE artist_id = ? ORDER BY COALESCE(year, 0), title COLLATE NOCASE",
        )
        .bind(&local_id)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let albums: Vec<Album> = albums
            .into_iter()
            .map(|(id, title, count, duration, year, genre, created)| Album {
                id: self.make_album_id(&id),
                name: title,
                artist: name.clone(),
                artist_id: self.make_artist_id(&artist_id),
                track_count: count,
                duration_secs: duration / 1000,
                year: if year == 0 { None } else { Some(year) },
                genre,
                cover_art: self.make_album_id(&id),
                created_at: created,
                tracks: vec![],
            })
            .collect();

        Ok(Artist {
            id: self.make_artist_id(&artist_id),
            name,
            album_count: count,
            cover_art: self.make_artist_id(&artist_id),
            artist_image_url: None,
            albums,
        })
    }

    async fn track(&self, id: &str) -> ProviderResult<Track> {
        let local_id = self
            .strip_local_prefix(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid local track ID: {}", id)))?;

        let row: Option<TrackRow> = sqlx::query_as(
            "SELECT t.track_id, t.title, ar.name as artist, ar.artist_id,
                    a.title as album, a.album_id, t.track_number, t.duration_ms,
                    a.year, a.genre, t.suffix, t.content_type, t.file_size,
                    t.bitrate, t.created_at
             FROM tracks t
             JOIN artists ar ON ar.artist_id = t.artist_id
             JOIN albums a ON a.album_id = t.album_id
             WHERE t.track_id = ?",
        )
        .bind(&local_id)
        .fetch_optional(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let t =
            row.ok_or_else(|| ProviderError::NotFound(format!("Track not found: {}", local_id)))?;

        Ok(Track {
            id: self.make_track_id(&t.track_id),
            title: t.title,
            artist: t.artist,
            artist_id: self.make_artist_id(&t.artist_id),
            album: t.album,
            album_id: self.make_album_id(&t.album_id),
            duration_secs: t.duration_ms / 1000,
            track_number: if t.track_number == 0 {
                None
            } else {
                Some(t.track_number)
            },
            year: if t.year == 0 { None } else { Some(t.year) },
            genre: t.genre,
            cover_art: self.make_album_id(&t.album_id),
            content_type: t.content_type,
            suffix: t.suffix,
            size: Some(t.file_size),
            bitrate: t.bitrate,
            is_video: false,
            source: "local".to_string(),
            created_at: t.created_at,
        })
    }

    async fn stream(
        &self,
        id: &str,
        _user_id: &str,
        headers: &HeaderMap,
    ) -> ProviderResult<Response> {
        let local_id = self
            .strip_local_prefix(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid local track ID: {}", id)))?;

        let track: Option<db::Track> = sqlx::query_as("SELECT * FROM tracks WHERE track_id = ?")
            .bind(&local_id)
            .fetch_optional(&self.db)
            .await
            .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let track = track
            .ok_or_else(|| ProviderError::NotFound(format!("Track not found: {}", local_id)))?;

        // Заголовки (в первую очередь Range) нужны для перемотки в Subsonic-клиентах.
        crate::streaming::serve_file(
            std::path::Path::new(&track.file_path),
            &track.content_type,
            headers,
        )
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))
    }

    async fn like(&self, id: &str, user_id: &str, on: bool) -> ProviderResult<()> {
        let local_id = self
            .strip_local_prefix(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid local track ID: {}", id)))?;

        if on {
            sqlx::query(
                "INSERT OR IGNORE INTO stars (user_id, item_id, item_type, created_at)
                 VALUES (?, ?, 'track', ?)",
            )
            .bind(user_id)
            .bind(&local_id)
            .bind(chrono::Utc::now().timestamp())
            .execute(&self.db)
            .await
            .map_err(|e| ProviderError::Internal(e.to_string()))?;
        } else {
            sqlx::query(
                "DELETE FROM stars WHERE user_id = ? AND item_id = ? AND item_type = 'track'",
            )
            .bind(user_id)
            .bind(&local_id)
            .execute(&self.db)
            .await
            .map_err(|e| ProviderError::Internal(e.to_string()))?;
        }
        Ok(())
    }

    async fn report_play(&self, id: &str, user_id: &str, played_at: i64) -> ProviderResult<()> {
        let local_id = self
            .strip_local_prefix(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Invalid local track ID: {}", id)))?;

        // Record in local plays table
        sqlx::query(
            "INSERT INTO plays (user_id, track_id, started_at, ended_at, position_ms, duration_ms, completed, source)
             VALUES (?, ?, ?, ?, 0, 0, 1, 'subsonic')"
        )
        .bind(user_id)
        .bind(&local_id)
        .bind(played_at)
        .bind(played_at)
        .execute(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        // Also queue for ListenBrainz/Last.fm via outbox
        scrobble::queue_submission(
            &self.db,
            user_id,
            &format!("{}{}", LOCAL_PREFIX, local_id),
            &scrobble::TrackInfo {
                artist: String::new(),
                title: String::new(),
                album: String::new(),
                duration_ms: 0,
                mbid: None,
            },
            played_at,
            None,
        )
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        Ok(())
    }

    async fn top_songs(&self, artist: &str, count: usize) -> ProviderResult<Vec<Track>> {
        let rows: Vec<TrackRow> = sqlx::query_as(
            "SELECT t.track_id, t.title, ar.name as artist, ar.artist_id,
                    a.title as album, a.album_id, t.track_number, t.duration_ms,
                    a.year, a.genre, t.suffix, t.content_type, t.file_size,
                    t.bitrate, t.created_at
             FROM tracks t
             JOIN artists ar ON ar.artist_id = t.artist_id
             JOIN albums a ON a.album_id = t.album_id
             WHERE ar.name = ? COLLATE NOCASE
             ORDER BY a.year DESC, COALESCE(t.track_number, 0)
             LIMIT ?",
        )
        .bind(artist)
        .bind(count as i64)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|t| Track {
                id: self.make_track_id(&t.track_id),
                title: t.title,
                artist: t.artist,
                artist_id: self.make_artist_id(&t.artist_id),
                album: t.album,
                album_id: self.make_album_id(&t.album_id),
                duration_secs: t.duration_ms / 1000,
                track_number: if t.track_number == 0 {
                    None
                } else {
                    Some(t.track_number)
                },
                year: if t.year == 0 { None } else { Some(t.year) },
                genre: t.genre,
                cover_art: self.make_album_id(&t.album_id),
                content_type: t.content_type,
                suffix: t.suffix,
                size: Some(t.file_size),
                bitrate: t.bitrate,
                is_video: false,
                source: "local".to_string(),
                created_at: t.created_at,
            })
            .collect())
    }

    async fn similar_songs(&self, _seed_id: &str, count: usize) -> ProviderResult<Vec<Track>> {
        // For local, return random songs as fallback
        self.random_songs(count, "").await
    }

    async fn random_songs(&self, count: usize, _user_id: &str) -> ProviderResult<Vec<Track>> {
        let rows: Vec<TrackRow> = sqlx::query_as(
            "SELECT t.track_id, t.title, ar.name as artist, ar.artist_id,
                    a.title as album, a.album_id, t.track_number, t.duration_ms,
                    a.year, a.genre, t.suffix, t.content_type, t.file_size,
                    t.bitrate, t.created_at
             FROM tracks t
             JOIN artists ar ON ar.artist_id = t.artist_id
             JOIN albums a ON a.album_id = t.album_id
             ORDER BY RANDOM() LIMIT ?",
        )
        .bind(count as i64)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(|t| Track {
                id: self.make_track_id(&t.track_id),
                title: t.title,
                artist: t.artist,
                artist_id: self.make_artist_id(&t.artist_id),
                album: t.album,
                album_id: self.make_album_id(&t.album_id),
                duration_secs: t.duration_ms / 1000,
                track_number: if t.track_number == 0 {
                    None
                } else {
                    Some(t.track_number)
                },
                year: if t.year == 0 { None } else { Some(t.year) },
                genre: t.genre,
                cover_art: self.make_album_id(&t.album_id),
                content_type: t.content_type,
                suffix: t.suffix,
                size: Some(t.file_size),
                bitrate: t.bitrate,
                is_video: false,
                source: "local".to_string(),
                created_at: t.created_at,
            })
            .collect())
    }

    async fn starred(&self, user_id: &str) -> ProviderResult<SearchResult> {
        let tracks: Vec<TrackRow> = sqlx::query_as(
            "SELECT t.track_id, t.title, ar.name as artist, ar.artist_id,
                    a.title as album, a.album_id, t.track_number, t.duration_ms,
                    a.year, a.genre, t.suffix, t.content_type, t.file_size,
                    t.bitrate, t.created_at
             FROM stars s
             JOIN tracks t ON t.track_id = s.item_id
             JOIN artists ar ON ar.artist_id = t.artist_id
             JOIN albums a ON a.album_id = t.album_id
             WHERE s.user_id = ? AND s.item_type = 'track'
             ORDER BY s.created_at DESC",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let tracks: Vec<Track> = tracks
            .into_iter()
            .map(|t| Track {
                id: self.make_track_id(&t.track_id),
                title: t.title,
                artist: t.artist,
                artist_id: self.make_artist_id(&t.artist_id),
                album: t.album,
                album_id: self.make_album_id(&t.album_id),
                duration_secs: t.duration_ms / 1000,
                track_number: if t.track_number == 0 {
                    None
                } else {
                    Some(t.track_number)
                },
                year: if t.year == 0 { None } else { Some(t.year) },
                genre: t.genre,
                cover_art: self.make_album_id(&t.album_id),
                content_type: t.content_type,
                suffix: t.suffix,
                size: Some(t.file_size),
                bitrate: t.bitrate,
                is_video: false,
                source: "local".to_string(),
                created_at: t.created_at,
            })
            .collect();

        // Also get starred albums
        let albums: Vec<(String, String, String, String, i64, i64, i64, Option<String>, i64)> = sqlx::query_as(
            "SELECT a.album_id, a.title, ar.name, ar.artist_id, a.track_count, a.duration_ms, COALESCE(a.year, 0), a.genre, a.created_at
             FROM stars s
             JOIN albums a ON a.album_id = s.item_id
             JOIN artists ar ON ar.artist_id = a.artist_id
             WHERE s.user_id = ? AND s.item_type = 'album'
             ORDER BY s.created_at DESC"
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await
        .map_err(|e| ProviderError::Internal(e.to_string()))?;

        let albums: Vec<Album> = albums
            .into_iter()
            .map(
                |(id, title, artist, artist_id, count, duration, year, genre, created)| Album {
                    id: self.make_album_id(&id),
                    name: title,
                    artist,
                    artist_id: self.make_artist_id(&artist_id),
                    track_count: count,
                    duration_secs: duration / 1000,
                    year: if year == 0 { None } else { Some(year) },
                    genre,
                    cover_art: self.make_album_id(&id),
                    created_at: created,
                    tracks: vec![],
                },
            )
            .collect();

        Ok(SearchResult {
            artists: vec![],
            albums,
            tracks,
        })
    }

    async fn album_list(
        &self,
        list_type: &str,
        size: usize,
        offset: usize,
    ) -> ProviderResult<Vec<Album>> {
        let order = match list_type {
            "newest" => "a.created_at DESC",
            "recent" => "a.created_at DESC",
            "random" => "RANDOM()",
            "alphabeticalByArtist" => "ar.name COLLATE NOCASE, a.title COLLATE NOCASE",
            "byYear" => "a.year DESC, a.title COLLATE NOCASE",
            "starred" => "a.created_at DESC",
            _ => "a.title COLLATE NOCASE",
        };

        let sql = format!(
            "SELECT a.album_id, a.title, ar.name, ar.artist_id, a.track_count, a.duration_ms, COALESCE(a.year, 0), a.genre, a.created_at
             FROM albums a JOIN artists ar ON ar.artist_id = a.artist_id
             ORDER BY {} LIMIT ? OFFSET ?",
            order
        );

        let rows: Vec<(
            String,
            String,
            String,
            String,
            i64,
            i64,
            i64,
            Option<String>,
            i64,
        )> = sqlx::query_as(&sql)
            .bind(size as i64)
            .bind(offset as i64)
            .fetch_all(&self.db)
            .await
            .map_err(|e| ProviderError::Internal(e.to_string()))?;

        Ok(rows
            .into_iter()
            .map(
                |(id, title, artist, artist_id, count, duration, year, genre, created)| Album {
                    id: self.make_album_id(&id),
                    name: title,
                    artist,
                    artist_id: self.make_artist_id(&artist_id),
                    track_count: count,
                    duration_secs: duration / 1000,
                    year: if year == 0 { None } else { Some(year) },
                    genre,
                    cover_art: self.make_album_id(&id),
                    created_at: created,
                    tracks: vec![],
                },
            )
            .collect())
    }
}
