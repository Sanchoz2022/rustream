//! HTTP client for the optional `ytmusicapi` sidecar.
//!
//! The sidecar (a small Python process, see `deploy/ytm-sidecar/`) returns
//! normalised YouTube Music metadata: album and artist pages with real track
//! lists, years and genre tags. Everything here is best-effort: when the
//! sidecar is not configured or does not answer, callers fall back to the
//! built-in InnerTube client.

use anyhow::{anyhow, Result};
use serde::Deserialize;
use std::time::Duration;

use crate::ytm::cookies::Cookie;

#[derive(Debug, Clone, Deserialize)]
pub struct ArtistRef {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    #[serde(default)]
    pub video_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artists: Vec<ArtistRef>,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub album_id: String,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub duration_seconds: i64,
    #[serde(default)]
    pub thumbnail: String,
    #[serde(default)]
    pub track_number: Option<i64>,
    #[serde(default = "default_true")]
    pub is_available: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    #[serde(default, alias = "type")]
    pub album_type: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub genre: Option<String>,
    /// True when MusicBrainz could not be asked (503/timeout): the genre is
    /// unknown, not absent, so enrichment must be retried later.
    #[serde(default)]
    pub genre_unavailable: bool,
    #[serde(default)]
    pub artists: Vec<ArtistRef>,
    #[serde(default)]
    pub track_count: i64,
    #[serde(default)]
    pub duration_seconds: i64,
    #[serde(default)]
    pub thumbnail: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumRef {
    #[serde(default)]
    pub browse_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default, alias = "type")]
    pub album_type: String,
    #[serde(default)]
    pub thumbnail: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub thumbnail: String,
    #[serde(default)]
    pub albums: Vec<AlbumRef>,
    #[serde(default)]
    pub singles: Vec<AlbumRef>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistRef {
    #[serde(default)]
    pub playlist_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub count: i64,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub thumbnail: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    #[serde(default)]
    pub playlist_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub thumbnail: String,
    #[serde(default)]
    pub track_count: i64,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

fn default_true() -> bool {
    true
}

/// Names of the credited artists, joined the way Subsonic expects them.
pub fn join_artists(artists: &[ArtistRef]) -> String {
    artists
        .iter()
        .map(|artist| artist.name.trim())
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// First non-empty InnerTube artist id, if the sidecar knows one.
pub fn first_artist_id(artists: &[ArtistRef]) -> String {
    artists
        .iter()
        .find(|artist| !artist.id.is_empty())
        .map(|artist| artist.id.clone())
        .unwrap_or_default()
}

#[derive(Clone)]
pub struct Sidecar {
    base: String,
    client: reqwest::Client,
}

impl Sidecar {
    pub fn new(base: &str, proxy: Option<&str>) -> Result<Self> {
        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(25))
            .user_agent("rustream-ytm-sidecar/1");
        if let Some(proxy) = proxy.filter(|proxy| !proxy.trim().is_empty()) {
            builder = builder.proxy(reqwest::Proxy::all(proxy)?);
        }
        Ok(Self {
            base: base.trim().trim_end_matches('/').to_string(),
            client: builder.build()?,
        })
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T> {
        let url = reqwest::Url::parse(&format!("{}{}", self.base, path))?;
        self.get_url(url).await
    }

    async fn get_url<T: serde::de::DeserializeOwned>(&self, url: reqwest::Url) -> Result<T> {
        let response = self.client.get(url).send().await?;
        let status = response.status();
        if !status.is_success() {
            return Err(anyhow!("ytmusicapi sidecar ответил {status}"));
        }
        Ok(response.json().await?)
    }

    pub async fn song(&self, video_id: &str) -> Result<Track> {
        self.get(&format!("/song/{video_id}")).await
    }

    pub async fn album(&self, browse_id: &str) -> Result<Album> {
        self.get(&format!("/album/{browse_id}")).await
    }

    pub async fn artist(&self, browse_id: &str) -> Result<Artist> {
        self.get(&format!("/artist/{browse_id}")).await
    }

    /// Песни по запросу. ytmusicapi отдаёт настоящий альбом и всех
    /// исполнителей трека — то, чего нет в плоском ответе InnerTube.
    pub async fn search_songs(&self, query: &str, limit: usize) -> Result<Vec<Track>> {
        let response: SearchResults<Track> = self.search(query, "songs", limit).await?;
        Ok(response.results)
    }

    /// Альбомы по запросу: нужны, чтобы найти browseId для старых записей
    /// теневой БД, созданных ещё до появления каталога.
    pub async fn search_albums(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        let response: SearchResults<SearchHit> = self.search(query, "albums", limit).await?;
        Ok(response.results)
    }

    /// Исполнители по запросу — то же для `ytm_artists` без browse_id.
    pub async fn search_artists(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        let response: SearchResults<SearchHit> = self.search(query, "artists", limit).await?;
        Ok(response.results)
    }

    /// Плейлисты личной библиотеки профиля (ytmusicapi `get_library_playlists`).
    pub async fn library_playlists(
        &self,
        cookies: &[Cookie],
        limit: usize,
    ) -> Result<Vec<PlaylistRef>> {
        let path = format!("/library/playlists?limit={}", limit.clamp(1, 500));
        let response: Playlists = self.get_auth(&path, cookies).await?;
        Ok(response.playlists)
    }

    /// Полный плейлист: порядок треков и метаданные каждого трека.
    pub async fn playlist(&self, cookies: &[Cookie], playlist_id: &str) -> Result<Playlist> {
        self.get_auth(&format!("/playlist/{playlist_id}"), cookies)
            .await
    }

    /// Отметить прослушивание в истории аккаунта.
    pub async fn add_history_item(&self, cookies: &[Cookie], video_id: &str) -> Result<()> {
        self.post_auth(
            "/history",
            cookies,
            serde_json::json!({ "videoId": video_id }),
        )
        .await
    }

    /// Поставить оценку (`LIKE`, `DISLIKE` или `INDIFFERENT`).
    pub async fn rate_song(&self, cookies: &[Cookie], video_id: &str, rating: &str) -> Result<()> {
        self.post_auth(
            "/rate",
            cookies,
            serde_json::json!({ "videoId": video_id, "rating": rating }),
        )
        .await
    }

    async fn get_auth<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        cookies: &[Cookie],
    ) -> Result<T> {
        let url = reqwest::Url::parse(&format!("{}{}", self.base, path))?;
        let response = self
            .client
            .get(url)
            .header("X-YTM-Cookies", crate::ytm::cookies::to_header(cookies))
            .send()
            .await?;
        self.decode(response).await
    }

    async fn post_auth(
        &self,
        path: &str,
        cookies: &[Cookie],
        body: serde_json::Value,
    ) -> Result<()> {
        let url = reqwest::Url::parse(&format!("{}{}", self.base, path))?;
        let response = self
            .client
            .post(url)
            .header("X-YTM-Cookies", crate::ytm::cookies::to_header(cookies))
            .json(&body)
            .send()
            .await?;
        let _: serde_json::Value = self.decode(response).await?;
        Ok(())
    }

    async fn decode<T: serde::de::DeserializeOwned>(
        &self,
        response: reqwest::Response,
    ) -> Result<T> {
        let status = response.status();
        if !status.is_success() {
            let detail = response.text().await.unwrap_or_default();
            return Err(anyhow!("ytmusicapi sidecar ответил {status}: {detail}"));
        }
        Ok(response.json().await?)
    }

    async fn search<T: serde::de::DeserializeOwned>(
        &self,
        query: &str,
        filter: &str,
        limit: usize,
    ) -> Result<SearchResults<T>> {
        let mut url = reqwest::Url::parse(&format!("{}/search", self.base))?;
        url.query_pairs_mut()
            .append_pair("q", query)
            .append_pair("filter", filter)
            .append_pair("limit", &limit.to_string());
        self.get_url(url).await
    }
}

#[derive(Debug, Deserialize)]
struct SearchResults<T> {
    #[serde(default = "Vec::new")]
    results: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct Playlists {
    #[serde(default = "Vec::new")]
    playlists: Vec<PlaylistRef>,
}

/// Общая форма результата поиска по альбомам и исполнителям.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    #[serde(default)]
    pub browse_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub name: String,
}
