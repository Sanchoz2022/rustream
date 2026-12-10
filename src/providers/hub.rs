//! Hub that routes requests to the appropriate provider by ID prefix
//! and merges search results from multiple providers.

use super::*;
use crate::config::Config;
use sqlx::SqlitePool;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, info, warn};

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

    /// Normalize legacy ID to new provider prefix format.
    /// Legacy YT: ytm-<video_id> -> yt:<video_id>
    ///            ytm-album-<hash> -> yt:album-<hash>
    ///            ytm-artist-<hash> -> yt:artist-<hash>
    /// Legacy local: bare ID -> l:<id> (assumed local if not YT)
    fn normalize_legacy_id(id: &str) -> String {
        if id.starts_with("ytm-") {
            // Old format: ytm-<video_id> or ytm-album-<hash> or ytm-artist-<hash>
            if let Some(rest) = id.strip_prefix("ytm-album-") {
                format!("yt:album-{}", rest)
            } else if let Some(rest) = id.strip_prefix("ytm-artist-") {
                format!("yt:artist-{}", rest)
            } else if let Some(rest) = id.strip_prefix("ytm-") {
                format!("yt:{}", rest)
            } else {
                id.to_string()
            }
        } else if id.starts_with(LOCAL_PREFIX) || id.starts_with(YT_PREFIX) {
            // Already has new prefix
            id.to_string()
        } else {
            // Bare ID - assume local (matches old behavior where IDs were just DB keys)
            format!("{}{}", LOCAL_PREFIX, id)
        }
    }

    /// Determine which provider handles the given ID (handles legacy IDs)
    fn provider_for_id(&self, id: &str) -> Option<&dyn Provider> {
        let normalized = Self::normalize_legacy_id(id);
        if normalized.starts_with(LOCAL_PREFIX) {
            Some(self.local.as_ref())
        } else if normalized.starts_with(YT_PREFIX) {
            Some(self.yt.as_ref())
        } else {
            None
        }
    }

    /// Search across all providers in parallel and merge results
    pub async fn search(&self, query: &str, limit: usize) -> ProviderResult<SearchResult> {
        let local_limit = limit;
        let yt_limit = limit;

        let (local_result, yt_result) = tokio::join!(
            self.local.search(query, local_limit),
            async {
                // YT search with shorter timeout for better UX
                tokio::time::timeout(
                    std::time::Duration::from_secs(2),
                    self.yt.search(query, yt_limit)
                ).await
            }
        );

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
        merged.tracks.sort_by(|a, b| a.title.cmp(&b.title).then(a.artist.cmp(&b.artist)));
        merged.tracks.dedup_by(|a, b| a.title == b.title && a.artist == b.artist);

        // Limit total results
        merged.tracks.truncate(limit);
        merged.albums.truncate(limit);
        merged.artists.truncate(limit);

        Ok(merged)
    }

    pub async fn album(&self, id: &str) -> ProviderResult<Album> {
        let provider = self.provider_for_id(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Unknown ID prefix: {}", id)))?;
        provider.album(id).await
    }

    pub async fn artist(&self, id: &str) -> ProviderResult<Artist> {
        let provider = self.provider_for_id(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Unknown ID prefix: {}", id)))?;
        provider.artist(id).await
    }

    pub async fn track(&self, id: &str) -> ProviderResult<Track> {
        let provider = self.provider_for_id(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Unknown ID prefix: {}", id)))?;
        provider.track(id).await
    }

    pub async fn stream(&self, id: &str, range: Option<Range>) -> ProviderResult<Response> {
        let provider = self.provider_for_id(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Unknown ID prefix: {}", id)))?;
        provider.stream(id, range).await
    }

    pub async fn like(&self, id: &str, user_id: &str, on: bool) -> ProviderResult<()> {
        let provider = self.provider_for_id(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Unknown ID prefix: {}", id)))?;
        provider.like(id, user_id, on).await
    }

    pub async fn report_play(&self, id: &str, user_id: &str, played_at: i64) -> ProviderResult<()> {
        let provider = self.provider_for_id(id)
            .ok_or_else(|| ProviderError::NotFound(format!("Unknown ID prefix: {}", id)))?;
        provider.report_play(id, user_id, played_at).await
    }

    pub async fn top_songs(&self, artist: &str, count: usize) -> ProviderResult<Vec<Track>> {
        // Try local first, then YT
        let local = self.local.top_songs(artist, count).await.unwrap_or_default();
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
        let provider = self.provider_for_id(seed_id)
            .ok_or_else(|| ProviderError::NotFound(format!("Unknown ID prefix: {}", seed_id)))?;
        provider.similar_songs(seed_id, count).await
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
        let (local, yt) = tokio::join!(
            self.local.starred(user_id),
            self.yt.starred(user_id)
        );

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
        merged.tracks.sort_by(|a, b| b.created_at.cmp(&a.created_at));

        Ok(merged)
    }

    pub async fn album_list(&self, list_type: &str, size: usize, offset: usize) -> ProviderResult<Vec<Album>> {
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
            "newest" | "recent" => merged.sort_by(|a, b| b.created_at.cmp(&a.created_at)),
            "byYear" => merged.sort_by(|a, b| b.year.unwrap_or(0).cmp(&a.year.unwrap_or(0))),
            "alphabeticalByArtist" => merged.sort_by(|a, b| a.artist.cmp(&b.artist).then(a.name.cmp(&b.name))),
            _ => merged.sort_by(|a, b| a.name.cmp(&b.name)),
        }

        merged.truncate(size);
        Ok(merged)
    }
}