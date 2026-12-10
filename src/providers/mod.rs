//! Unified provider layer for music sources.
//!
//! This module defines the `Provider` trait and implementations for
//! local library and YouTube Music. The `Hub` routes requests by ID prefix
//! (`l:` for local, `yt:` for YouTube) and merges results.

use async_trait::async_trait;
use axum::{
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio_util::io::ReaderStream;
use tracing;

use crate::ytm::{YtmState, TrackMeta};

pub const LOCAL_PREFIX: &str = "l:";
pub const YT_PREFIX: &str = "yt:";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub album: String,
    pub album_id: String,
    pub duration_secs: i64,
    pub track_number: Option<i64>,
    pub year: Option<i64>,
    pub genre: Option<String>,
    pub cover_art: String,
    pub content_type: String,
    pub suffix: String,
    pub size: Option<i64>,
    pub bitrate: Option<i64>,
    pub is_video: bool,
    pub source: String, // "local" or "ytm"
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub artist_id: String,
    pub track_count: i64,
    pub duration_secs: i64,
    pub year: Option<i64>,
    pub genre: Option<String>,
    pub cover_art: String,
    pub created_at: i64,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub album_count: i64,
    pub cover_art: String,
    pub artist_image_url: Option<String>,
    pub albums: Vec<Album>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    pub tracks: Vec<Track>,
}

#[derive(Debug)]
pub struct ByteStream {
    pub stream: ReaderStream<tokio::fs::File>,
    pub content_type: String,
    pub content_length: Option<u64>,
    pub accept_ranges: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Timeout: {0}")]
    Timeout(String),
    #[error("Circuit open: {0}")]
    CircuitOpen(String),
    #[error("Rate limited: {0}")]
    RateLimited(String),
    #[error("Upstream error: {0}")]
    Upstream(String),
    #[error("Internal error: {0}")]
    Internal(String),
}

impl IntoResponse for ProviderError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            ProviderError::NotFound(msg) => (StatusCode::NOT_FOUND, msg),
            ProviderError::Timeout(msg) => (StatusCode::GATEWAY_TIMEOUT, msg),
            ProviderError::CircuitOpen(msg) => (StatusCode::SERVICE_UNAVAILABLE, msg),
            ProviderError::RateLimited(msg) => (StatusCode::TOO_MANY_REQUESTS, msg),
            ProviderError::Upstream(msg) => (StatusCode::BAD_GATEWAY, msg),
            ProviderError::Internal(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
        };
        (status, message).into_response()
    }
}

pub type ProviderResult<T> = Result<T, ProviderError>;

#[async_trait]
pub trait Provider: Send + Sync {
    async fn search(&self, query: &str, limit: usize) -> ProviderResult<SearchResult>;
    async fn album(&self, id: &str) -> ProviderResult<Album>;
    async fn artist(&self, id: &str) -> ProviderResult<Artist>;
    async fn track(&self, id: &str) -> ProviderResult<Track>;
    async fn stream(&self, id: &str, range: Option<Range>) -> ProviderResult<Response>;
    async fn like(&self, id: &str, user_id: &str, on: bool) -> ProviderResult<()>;
    async fn report_play(&self, id: &str, user_id: &str, played_at: i64) -> ProviderResult<()>;
    async fn top_songs(&self, artist: &str, count: usize) -> ProviderResult<Vec<Track>>;
    async fn similar_songs(&self, seed_id: &str, count: usize) -> ProviderResult<Vec<Track>>;
    async fn random_songs(&self, count: usize, user_id: &str) -> ProviderResult<Vec<Track>>;
    async fn starred(&self, user_id: &str) -> ProviderResult<SearchResult>;
    async fn album_list(&self, list_type: &str, size: usize, offset: usize) -> ProviderResult<Vec<Album>>;
}

#[derive(Debug, Clone)]
pub struct Range {
    pub start: u64,
    pub end: Option<u64>,
}

impl Range {
    pub fn from_header(headers: &HeaderMap) -> Option<Self> {
        let range_header = headers.get("range")?.to_str().ok()?;
        if !range_header.starts_with("bytes=") {
            return None;
        }
        let range = &range_header[6..];
        let parts: Vec<&str> = range.split('-').collect();
        if parts.len() != 2 {
            return None;
        }
        let start = parts[0].parse().ok()?;
        let end = if parts[1].is_empty() {
            None
        } else {
            parts[1].parse().ok()
        };
        Some(Self { start, end })
    }
}

/// Circuit breaker state for external providers
#[derive(Debug, Clone)]
pub struct CircuitBreaker {
    failures: Arc<tokio::sync::Mutex<u32>>,
    last_failure: Arc<tokio::sync::Mutex<Option<std::time::Instant>>>,
    threshold: u32,
    timeout: std::time::Duration,
}

impl CircuitBreaker {
    pub fn new(threshold: u32, timeout_secs: u64) -> Self {
        Self {
            failures: Arc::new(tokio::sync::Mutex::new(0)),
            last_failure: Arc::new(tokio::sync::Mutex::new(None)),
            threshold,
            timeout: std::time::Duration::from_secs(timeout_secs),
        }
    }

    pub async fn is_open(&self) -> bool {
        let failures = *self.failures.lock().await;
        if failures < self.threshold {
            return false;
        }
        let last = *self.last_failure.lock().await;
        if let Some(last) = last {
            if last.elapsed() > self.timeout {
                // Reset after timeout
                *self.failures.lock().await = 0;
                *self.last_failure.lock().await = None;
                return false;
            }
        }
        true
    }

    pub async fn record_success(&self) {
        *self.failures.lock().await = 0;
        *self.last_failure.lock().await = None;
    }

    pub async fn record_failure(&self) {
        *self.failures.lock().await += 1;
        *self.last_failure.lock().await = Some(std::time::Instant::now());
    }
}

pub mod local;
pub mod yt;
pub mod hub;

pub use local::LocalProvider;
pub use yt::YtProvider;
pub use hub::Hub;