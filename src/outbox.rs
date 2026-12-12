//! Outbox pattern implementation for reliable async operations.
//!
//! This module provides functions to queue operations (scrobble, like, history)
//! and background workers to process them with retries and exponential backoff.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::Duration;
use tracing::{error, info, warn};

use crate::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrobblePayload {
    pub track_id: String,
    pub artist: String,
    pub title: String,
    pub album: String,
    pub mbid: Option<String>,
    pub played_at: i64,
    pub submission: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtmLikePayload {
    pub video_id: String,
    pub liked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtmHistoryPayload {
    pub video_id: String,
    pub played_at: i64,
}

#[allow(clippy::too_many_arguments)]
pub async fn queue_scrobble(
    db: &SqlitePool,
    user_id: &str,
    track_id: &str,
    artist: &str,
    title: &str,
    album: &str,
    mbid: Option<String>,
    played_at: i64,
    submission: bool,
) -> Result<()> {
    let payload = ScrobblePayload {
        track_id: track_id.to_string(),
        artist: artist.to_string(),
        title: title.to_string(),
        album: album.to_string(),
        mbid,
        played_at,
        submission,
    };

    let payload_json = serde_json::to_string(&payload)?;
    let now = chrono::Utc::now().timestamp();

    sqlx::query(
        "INSERT INTO outbox (user_id, operation, payload, status, created_at, updated_at, next_retry_at)
         VALUES (?, 'scrobble', ?, 'pending', ?, ?, ?)"
    )
    .bind(user_id)
    .bind(payload_json)
    .bind(now)
    .bind(now)
    .bind(now)
    .execute(db)
    .await?;

    Ok(())
}

pub async fn queue_ytm_like(
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
    liked: bool,
) -> Result<()> {
    let payload = YtmLikePayload {
        video_id: video_id.to_string(),
        liked,
    };

    // Явное действие пользователя: сверка лайков отправит в аккаунт только
    // такие снятия, отсутствие звезды снятием не считается.
    crate::ytm::note_star_change(
        db,
        user_id,
        &format!("{}{}", crate::ytm::ID_PREFIX, video_id),
        liked,
    )
    .await?;

    let payload_json = serde_json::to_string(&payload)?;
    let now = chrono::Utc::now().timestamp();

    sqlx::query(
        "INSERT INTO outbox (user_id, operation, payload, status, created_at, updated_at, next_retry_at)
         VALUES (?, 'ytm_like', ?, 'pending', ?, ?, ?)"
    )
    .bind(user_id)
    .bind(payload_json)
    .bind(now)
    .bind(now)
    .bind(now)
    .execute(db)
    .await?;

    Ok(())
}

pub async fn queue_ytm_history(
    db: &SqlitePool,
    user_id: &str,
    video_id: &str,
    played_at: i64,
) -> Result<()> {
    let payload = YtmHistoryPayload {
        video_id: video_id.to_string(),
        played_at,
    };

    let payload_json = serde_json::to_string(&payload)?;
    let now = chrono::Utc::now().timestamp();

    sqlx::query(
        "INSERT INTO outbox (user_id, operation, payload, status, created_at, updated_at, next_retry_at)
         VALUES (?, 'ytm_history', ?, 'pending', ?, ?, ?)"
    )
    .bind(user_id)
    .bind(payload_json)
    .bind(now)
    .bind(now)
    .bind(now)
    .execute(db)
    .await?;

    Ok(())
}

/// Process pending outbox items for a specific user
pub async fn process_user_outbox(
    db: &SqlitePool,
    state: &Arc<RwLock<AppState>>,
    user_id: &str,
) -> Result<usize> {
    let now = chrono::Utc::now().timestamp();
    let items: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT id, operation, payload FROM outbox
         WHERE user_id = ? AND status IN ('pending', 'failed')
         AND (next_retry_at IS NULL OR next_retry_at <= ?)
         ORDER BY created_at ASC LIMIT 50",
    )
    .bind(user_id)
    .bind(now)
    .fetch_all(db)
    .await?;

    let mut processed = 0;
    for (id, operation, payload) in items {
        // Mark as processing
        sqlx::query("UPDATE outbox SET status = 'processing', updated_at = ? WHERE id = ?")
            .bind(now)
            .bind(id)
            .execute(db)
            .await?;

        let result = match operation.as_str() {
            "scrobble" => process_scrobble(db, state, user_id, &payload).await,
            "ytm_like" => process_ytm_like(db, state, user_id, &payload).await,
            "ytm_history" => process_ytm_history(db, state, user_id, &payload).await,
            _ => {
                warn!("Unknown outbox operation: {}", operation);
                Err(anyhow::anyhow!("Unknown operation"))
            }
        };

        match result {
            Ok(_) => {
                sqlx::query("UPDATE outbox SET status = 'done', updated_at = ? WHERE id = ?")
                    .bind(chrono::Utc::now().timestamp())
                    .bind(id)
                    .execute(db)
                    .await?;
                processed += 1;
            }
            Err(e) => {
                let attempts: i64 =
                    sqlx::query_scalar("SELECT attempts + 1 FROM outbox WHERE id = ?")
                        .bind(id)
                        .fetch_one(db)
                        .await?;

                let next_retry = if attempts >= 5 {
                    // Max retries reached, mark as dead_letter (preserved for manual review)
                    None
                } else {
                    // Exponential backoff: 1min, 2min, 4min, 8min, 16min
                    let delay = Duration::from_secs(60 * 2_u64.pow(attempts as u32 - 1));
                    Some(chrono::Utc::now().timestamp() + delay.as_secs() as i64)
                };

                let status = if attempts >= 5 {
                    "dead_letter"
                } else {
                    "pending"
                };
                sqlx::query(
                    "UPDATE outbox SET status = ?, attempts = ?, updated_at = ?, next_retry_at = ? WHERE id = ?"
                )
                .bind(status)
                .bind(attempts)
                .bind(chrono::Utc::now().timestamp())
                .bind(next_retry)
                .bind(id)
                .execute(db)
                .await?;

                if attempts >= 5 {
                    error!(
                        "Outbox item {} moved to dead_letter after {} attempts: {}",
                        id, attempts, e
                    );
                } else {
                    warn!(
                        "Outbox item {} failed (attempt {}), retry in {:?}: {}",
                        id,
                        attempts,
                        next_retry
                            .map(|ts| {
                                let delay = ts - chrono::Utc::now().timestamp();
                                Duration::from_secs(delay.max(0) as u64)
                            })
                            .unwrap_or(Duration::from_secs(0)),
                        e
                    );
                }
            }
        }
    }

    Ok(processed)
}

async fn process_scrobble(
    db: &SqlitePool,
    state: &Arc<RwLock<AppState>>,
    user_id: &str,
    payload: &str,
) -> Result<()> {
    let payload: ScrobblePayload = serde_json::from_str(payload)?;

    let app = state.read().await;
    let config = app.config.clone();
    drop(app);

    // Send to ListenBrainz if user has token
    let lb_token: Option<String> =
        sqlx::query_scalar("SELECT listenbrainz_token FROM users WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(db)
            .await?
            .flatten();

    if let Some(token) = lb_token {
        let client = crate::lb::LbClient::new(&config.listenbrainz_url)?;
        let listen = crate::lb::LbListen {
            artist: payload.artist.clone(),
            title: payload.title.clone(),
            album: payload.album.clone(),
            mbid: payload.mbid.clone(),
            duration_ms: 0,
            listened_at: payload.played_at,
        };

        if payload.submission {
            client.submit_listens(&token, &[listen]).await?;
        } else {
            client.playing_now(&token, &listen).await?;
        }
    }

    // Send to Last.fm if user has session
    let lfm_session: Option<String> =
        sqlx::query_scalar("SELECT lastfm_session_key FROM users WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(db)
            .await?
            .flatten();

    if let Some(session) = lfm_session {
        let track_info = crate::scrobble::TrackInfo {
            artist: payload.artist,
            title: payload.title,
            album: payload.album,
            duration_ms: 0,
            mbid: payload.mbid,
        };

        if payload.submission {
            crate::scrobble::scrobble_lastfm(&config, &session, &track_info, payload.played_at)
                .await?;
        } else {
            // For now playing, we could add a separate function if needed
        }
    }

    // Update scrobbles table
    if payload.submission {
        sqlx::query("UPDATE scrobbles SET synced_to_lb = 1 WHERE user_id = ? AND track_id = ? AND played_at = ?")
            .bind(user_id)
            .bind(&payload.track_id)
            .bind(payload.played_at)
            .execute(db)
            .await?;
    }

    Ok(())
}

async fn process_ytm_like(
    db: &SqlitePool,
    state: &Arc<RwLock<AppState>>,
    user_id: &str,
    payload: &str,
) -> Result<()> {
    let payload: YtmLikePayload = serde_json::from_str(payload)?;

    let app = state.read().await;
    let ytm = app.ytm.clone();
    drop(app);

    let cookies = crate::ytm::load_cookies(db, user_id)
        .await?
        .unwrap_or_default();
    if cookies.is_empty() {
        // The profile is not connected to YouTube Music: the local change
        // already happened, there is nothing to push and nothing to retry.
        warn!("YouTube Music is not connected for {user_id}; outbox write skipped");
        return Ok(());
    }

    // ytmusicapi is the reference implementation and survives YouTube format
    // changes; InnerTube stays as the fallback for deployments without it.
    crate::ytm::push_like_to_account(&ytm, &cookies, &payload.video_id, payload.liked).await?;

    Ok(())
}

async fn process_ytm_history(
    db: &SqlitePool,
    state: &Arc<RwLock<AppState>>,
    user_id: &str,
    payload: &str,
) -> Result<()> {
    let payload: YtmHistoryPayload = serde_json::from_str(payload)?;

    let app = state.read().await;
    let ytm = app.ytm.clone();
    drop(app);

    let cookies = crate::ytm::load_cookies(db, user_id)
        .await?
        .unwrap_or_default();
    if cookies.is_empty() {
        // The profile is not connected to YouTube Music: the local change
        // already happened, there is nothing to push and nothing to retry.
        warn!("YouTube Music is not connected for {user_id}; outbox write skipped");
        return Ok(());
    }
    let Some(sidecar) = ytm.sidecar() else {
        // No sidecar means no history transport. Keeping the item pending
        // would only bump attempts until it dead-letters, so drop it loudly.
        warn!(
            "ytm sidecar is not configured; history for {} was not sent",
            payload.video_id
        );
        return Ok(());
    };
    sidecar
        .add_history_item(&cookies, &payload.video_id)
        .await?;

    Ok(())
}

/// Background worker that processes outbox for all users
pub async fn run_outbox_worker(state: Arc<RwLock<AppState>>) {
    info!("Starting outbox worker");
    let mut interval = tokio::time::interval(Duration::from_secs(30));

    loop {
        interval.tick().await;

        let db = {
            let app = state.read().await;
            app.db.clone()
        };

        // Get users with pending outbox items
        let users: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT user_id FROM outbox WHERE status IN ('pending', 'failed') AND (next_retry_at IS NULL OR next_retry_at <= ?)"
        )
        .bind(chrono::Utc::now().timestamp())
        .fetch_all(&db)
        .await
        .unwrap_or_default();

        for user_id in users {
            if let Err(e) = process_user_outbox(&db, &state, &user_id).await {
                error!("Failed to process outbox for user {}: {}", user_id, e);
            }
        }
    }
}
