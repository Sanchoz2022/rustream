//! The signed-in user's own profile: settings, ratings, password, history.

use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::RwLock;

use super::fail;
use crate::auth::{self, AuthUser};
use crate::AppState;

/// The `{user, settings}` payload shared by `/api/me` and `/api/session`.
pub async fn payload(state: &Arc<RwLock<AppState>>, user: &AuthUser) -> Json<Value> {
    let db = super::db(state).await;
    let row = auth::get_user_by_id(&db, &user.user_id)
        .await
        .ok()
        .flatten();
    let lastfm_username = row.as_ref().and_then(|r| r.lastfm_username.clone());
    let lastfm_connected = row.as_ref().is_some_and(|r| r.lastfm_session_key.is_some());
    let listenbrainz_connected = row.as_ref().is_some_and(|r| r.listenbrainz_token.is_some());
    let listenbrainz_username = row.as_ref().and_then(|r| r.lb_username.clone());
    let api_key = row.as_ref().and_then(|r| r.api_key.clone());
    let theme = row.as_ref().and_then(|r| r.theme.clone());
    let scrobble_enabled = row.as_ref().is_none_or(|r| r.scrobble_enabled != 0);
    let scrobble_ytm = row.as_ref().is_none_or(|r| r.scrobble_ytm != 0);

    Json(json!({
        "user": {
            "id": user.user_id,
            "username": user.username,
            "displayName": user.name(),
            "isAdmin": user.is_admin
        },
        "settings": {
            "lastfmUsername": lastfm_username,
            "lastfmConnected": lastfm_connected,
            "listenbrainzConnected": listenbrainz_connected,
            "listenbrainzUsername": listenbrainz_username,
            "scrobbleEnabled": scrobble_enabled,
            "scrobbleYtm": scrobble_ytm,
            "subsonicApiKey": api_key,
            "theme": theme.unwrap_or_else(|| "violet".to_string())
        }
    }))
}

pub async fn api_me(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
) -> Json<Value> {
    payload(&state, &user).await
}

#[derive(Deserialize)]
pub struct UpdateMeRequest {
    #[serde(default, alias = "displayName")]
    display_name: Option<String>,
    #[serde(default)]
    theme: Option<String>,
}

pub async fn api_update_me(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Json(request): Json<UpdateMeRequest>,
) -> Response {
    let db = super::db(&state).await;
    if let Some(display_name) = request.display_name.as_deref() {
        if let Err(error) = auth::update_profile(&db, &user.user_id, Some(display_name)).await {
            return fail(StatusCode::BAD_REQUEST, error.to_string());
        }
    }
    if let Some(theme) = request.theme {
        if let Err(error) = auth::set_theme(&db, &user.user_id, &theme).await {
            return fail(StatusCode::BAD_REQUEST, error.to_string());
        }
    }
    Json(json!({ "status": "ok" })).into_response()
}

#[derive(Deserialize)]
pub struct RatingRequest {
    #[serde(alias = "trackId")]
    track_id: String,
    /// 1 = like, -1 = dislike, 0 = clear.
    rating: i64,
}

pub async fn api_get_ratings(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
) -> Response {
    let db = super::db(&state).await;
    let ids = |table: &str| {
        let db = db.clone();
        let user_id = user.user_id.clone();
        let sql = format!(
            "SELECT item_id FROM {table} WHERE user_id = ? AND item_type = 'track' ORDER BY created_at DESC"
        );
        async move {
            sqlx::query_scalar::<_, String>(&sql)
                .bind(user_id)
                .fetch_all(&db)
                .await
                .unwrap_or_default()
        }
    };
    let (liked, disliked) = tokio::join!(ids("stars"), ids("dislikes"));
    Json(json!({ "liked": liked, "disliked": disliked })).into_response()
}

pub async fn api_set_rating(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Json(request): Json<RatingRequest>,
) -> Response {
    let track_id = request.track_id.trim();
    if track_id.is_empty() {
        return fail(StatusCode::BAD_REQUEST, "Не указан трек");
    }
    let db = super::db(&state).await;
    let rating = request.rating.clamp(-1, 1);
    let now = chrono::Utc::now().timestamp();

    // A track is either liked, disliked, or neither — never both.
    let result = async {
        sqlx::query("DELETE FROM stars WHERE user_id = ? AND item_id = ? AND item_type = 'track'")
            .bind(&user.user_id)
            .bind(track_id)
            .execute(&db)
            .await?;
        sqlx::query(
            "DELETE FROM dislikes WHERE user_id = ? AND item_id = ? AND item_type = 'track'",
        )
        .bind(&user.user_id)
        .bind(track_id)
        .execute(&db)
        .await?;
        match rating {
            1 => sqlx::query(
                "INSERT INTO stars (user_id, item_id, item_type, created_at) VALUES (?, ?, 'track', ?)",
            )
            .bind(&user.user_id)
            .bind(track_id)
            .bind(now)
            .execute(&db)
            .await
            .map(|_| ()),
            -1 => sqlx::query(
                "INSERT INTO dislikes (user_id, item_id, item_type, created_at) VALUES (?, ?, 'track', ?)",
            )
            .bind(&user.user_id)
            .bind(track_id)
            .bind(now)
            .execute(&db)
            .await
            .map(|_| ()),
            _ => Ok(()),
        }
    }
    .await;

    match result {
        Ok(()) => {
            // Лайк трека YouTube уходит и в подключённый аккаунт, чтобы оценки
            // не расходились. Ошибка сети не должна ломать саму оценку.
            if let Some(video_id) = track_id.strip_prefix(crate::ytm::ID_PREFIX) {
                let video_id = video_id.to_string();
                let ytm_state = { state.read().await.ytm.clone() };
                let db = db.clone();
                let user_id = user.user_id.clone();
                tokio::spawn(async move {
                    if let Err(error) =
                        crate::ytm::push_like(&ytm_state, &db, &user_id, &video_id, rating == 1)
                            .await
                    {
                        tracing::warn!("YouTube Music: оценка {video_id} не ушла: {error:#}");
                    }
                });
            }
            Json(json!({ "status": "ok", "rating": rating })).into_response()
        }
        Err(error) => fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

#[derive(Deserialize)]
pub struct ChangePasswordRequest {
    #[serde(default, alias = "currentPassword")]
    current_password: String,
    #[serde(default, alias = "newPassword")]
    new_password: String,
}

pub async fn api_change_password(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Json(request): Json<ChangePasswordRequest>,
) -> Response {
    if let Err(message) = auth::validate_password(&request.new_password) {
        return fail(StatusCode::BAD_REQUEST, message);
    }
    let db = super::db(&state).await;
    let Some(row) = auth::get_user_by_id(&db, &user.user_id)
        .await
        .ok()
        .flatten()
    else {
        return fail(StatusCode::NOT_FOUND, "Пользователь не найден");
    };
    if !auth::verify_password(&row.password_hash, &request.current_password) {
        return fail(StatusCode::BAD_REQUEST, "Текущий пароль неверен");
    }
    match auth::set_password(&db, &user.user_id, &request.new_password).await {
        Ok(()) => Json(json!({ "status": "ok" })).into_response(),
        Err(error) => fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

#[derive(Deserialize, Default)]
pub struct ScrobblingRequest {
    #[serde(default, alias = "lastfmUsername")]
    lastfm_username: Option<String>,
    #[serde(default, alias = "lastfmSessionKey")]
    lastfm_session_key: Option<String>,
    #[serde(default, alias = "listenbrainzToken")]
    listenbrainz_token: Option<String>,
    #[serde(default, alias = "scrobbleEnabled")]
    scrobble_enabled: Option<bool>,
    #[serde(default, alias = "scrobbleYtm")]
    scrobble_ytm: Option<bool>,
}

pub async fn api_update_scrobbling(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Json(request): Json<ScrobblingRequest>,
) -> Response {
    let db = super::db(&state).await;

    // Токен ListenBrainz проверяем сразу через /1/validate-token: так пользователь
    // узнаёт об опечатке при сохранении, а сервер заодно запоминает ник (он
    // нужен для плейлистов createdfor и промптов lb-radio).
    if let Some(token) = request
        .listenbrainz_token
        .as_deref()
        .map(str::trim)
        .filter(|token| !token.is_empty())
    {
        let (_, config) = super::db_and_config(&state).await;
        match crate::lb::LbClient::new(&config.listenbrainz_url) {
            Ok(client) => match client.validate_token(token).await {
                Ok(Some(username)) => {
                    if let Err(error) =
                        auth::set_listenbrainz(&db, &user.user_id, token, Some(&username)).await
                    {
                        return fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string());
                    }
                }
                _ => {
                    return fail(
                        StatusCode::BAD_REQUEST,
                        "ListenBrainz отклонил токен: проверьте его в настройках listenbrainz.org",
                    );
                }
            },
            Err(error) => {
                return fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string());
            }
        }
    }

    match auth::set_scrobbling(
        &db,
        &user.user_id,
        request.lastfm_username.as_deref(),
        request.lastfm_session_key.as_deref(),
        request.listenbrainz_token.as_deref(),
    )
    .await
    {
        Ok(()) => {
            if let Err(error) = auth::set_scrobbling_prefs(
                &db,
                &user.user_id,
                request.scrobble_enabled,
                request.scrobble_ytm,
            )
            .await
            {
                return fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string());
            }
            Json(json!({ "status": "ok" })).into_response()
        }
        Err(error) => fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

/// Отключить ListenBrainz: токен и ник стираются, несинхронизированные
/// скробблы остаются в очереди до повторного подключения.
pub async fn api_disconnect_listenbrainz(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
) -> Response {
    let db = super::db(&state).await;
    match auth::clear_listenbrainz(&db, &user.user_id).await {
        Ok(()) => Json(json!({ "status": "ok" })).into_response(),
        Err(error) => fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

pub async fn api_clear_history(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
) -> Response {
    let db = super::db(&state).await;
    match sqlx::query("DELETE FROM plays WHERE user_id = ?")
        .bind(&user.user_id)
        .execute(&db)
        .await
    {
        Ok(_) => Json(json!({ "status": "ok" })).into_response(),
        Err(error) => fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}

// --- Состояние плеера (синхронизация между устройствами) ---------------------

#[derive(Deserialize)]
pub struct PlayerStateRequest {
    /// Непрозрачный JSON: очередь, текущий трек, позиция, режимы.
    pub state: Value,
}

/// `GET /api/me/player` — что этот пользователь слушал в последний раз.
pub async fn api_get_player(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
) -> Response {
    let db = super::db(&state).await;
    let row: Option<(String, i64)> =
        sqlx::query_as("SELECT payload, updated_at FROM player_state WHERE user_id = ?")
            .bind(&user.user_id)
            .fetch_optional(&db)
            .await
            .unwrap_or(None);

    match row {
        Some((payload, updated_at)) => {
            let parsed: Value = serde_json::from_str(&payload).unwrap_or(Value::Null);
            Json(json!({ "state": parsed, "updatedAt": updated_at })).into_response()
        }
        None => Json(json!({ "state": null, "updatedAt": 0 })).into_response(),
    }
}

/// `PUT /api/me/player` — устройство сообщает своё состояние.
pub async fn api_put_player(
    State(state): State<Arc<RwLock<AppState>>>,
    Extension(user): Extension<AuthUser>,
    Json(body): Json<PlayerStateRequest>,
) -> Response {
    // Ограничиваем размер: состояние — это очередь из треков, а не файлы.
    let payload = body.state.to_string();
    if payload.len() > 512 * 1024 {
        return fail(StatusCode::PAYLOAD_TOO_LARGE, "player state is too large");
    }

    let db = super::db(&state).await;
    let now = chrono::Utc::now().timestamp();
    let result = sqlx::query(
        "INSERT INTO player_state (user_id, payload, updated_at) VALUES (?, ?, ?)
         ON CONFLICT (user_id) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
    )
    .bind(&user.user_id)
    .bind(&payload)
    .bind(now)
    .execute(&db)
    .await;

    match result {
        Ok(_) => Json(json!({ "status": "ok", "updatedAt": now })).into_response(),
        Err(error) => fail(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    }
}
