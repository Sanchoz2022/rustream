//! rustream — a small self-hosted music server with a Subsonic API and
//! per-profile YouTube Music.

use anyhow::Result;
use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde_json::json;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing::info;

mod api;
mod auth;
mod config;
mod db;
mod error;
mod genre;
mod invites;
mod lb;
mod live;
mod lyrics;
mod outbox;
mod providers;
mod scanner;
mod scrobble;
mod streaming;
mod subsonic;
mod web;
mod ytm;

use config::Config;
use std::sync::atomic::{AtomicBool, AtomicI64};

#[derive(Default)]
pub struct ScanState {
    pub scanning: AtomicBool,
    pub last_scan: AtomicI64,
    pub last_scan_count: AtomicI64,
}

pub struct AppState {
    pub db: sqlx::SqlitePool,
    pub config: Config,
    pub ytm: Arc<ytm::YtmState>,
    /// Пользователи, чьи подборки ListenBrainz сейчас обновляются:
    /// getPlaylists и воркер не должны штурмить LB одной и той же задачей.
    pub lb_refreshing: Arc<tokio::sync::Mutex<HashSet<String>>>,
    pub scan_state: Arc<ScanState>,
    pub hub: Arc<providers::Hub>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "rustream=info,tower_http=warn".into()),
        )
        .init();

    info!("Starting rustream music server");

    let config = config::load()?;
    info!("Loaded config: {config:?}");

    // UI встроен в бинарник. Если рядом лежит реальная папка `static`
    // (dev-режим, `npm run build` + `cargo run`), отдаём файлы с диска,
    // чтобы правки CSS/JS не требовали перекомпиляции.
    if std::path::Path::new(&config.static_dir).is_dir() {
        std::env::set_var("RUSTREAM_STATIC_DIR", &config.static_dir);
    }

    let _ = ytm::catalog::EXCEPTIONS.set(config.ytm_artist_exceptions.clone());
    if std::env::args().nth(1).as_deref() == Some("--ytm-diagnose") {
        return ytm::catalog::diagnose(&config.db_path).await;
    }
    let db = db::init(&config.db_path).await?;
    db::run_migrations(&db).await?;
    auth::ensure_admin(&db).await?;

    if let Some(proxy) = config
        .ytm_proxy
        .as_deref()
        .filter(|proxy| !proxy.is_empty())
    {
        info!("YouTube Music traffic goes through {proxy}");
    }
    let ytm = ytm::YtmState::new(
        config.ytm_proxy.as_deref(),
        config.ytm_sidecar_url.as_deref(),
    )?;
    if config.ytm_enabled {
        if let Err(error) = tokio::fs::create_dir_all(&config.ytm_cache_dir).await {
            tracing::warn!(
                "Cannot create YouTube Music cache directory {}: {error}",
                config.ytm_cache_dir
            );
        }
    }

    let scan_state = Arc::new(ScanState::default());

    // Create unified provider Hub
    let hub = Arc::new(providers::Hub::new(
        db.clone(),
        Arc::new(ytm),
        config.clone(),
    ));

    let state = Arc::new(RwLock::new(AppState {
        db: db.clone(),
        config: config.clone(),
        ytm: hub.yt().ytm.clone(),
        lb_refreshing: Arc::new(tokio::sync::Mutex::new(HashSet::new())),
        scan_state: scan_state.clone(),
        hub: hub.clone(),
    }));

    // Helper to spawn background tasks with auto-restart on panic/error
    fn spawn_restarting<F, Fut>(name: &'static str, state: Arc<RwLock<AppState>>, task: F)
    where
        F: Fn(Arc<RwLock<AppState>>) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = ()> + Send + 'static,
    {
        tokio::spawn(async move {
            loop {
                // We can't catch_unwind across await points, so we accept that
                // panics in background tasks will crash that task only.
                // The tokio::spawn will catch panics and we can restart.
                let handle = tokio::spawn(task(state.clone()));
                match handle.await {
                    Ok(_) => {
                        tracing::warn!("Background task '{}' exited. Restarting in 10s...", name);
                    }
                    Err(e) if e.is_panic() => {
                        tracing::error!(
                            "Background task '{}' panicked: {}. Restarting in 10s...",
                            name,
                            e
                        );
                    }
                    Err(e) => {
                        tracing::error!(
                            "Background task '{}' error: {}. Restarting in 10s...",
                            name,
                            e
                        );
                    }
                }
                tokio::time::sleep(std::time::Duration::from_secs(10)).await;
            }
        });
    }

    // Wrap fallible tasks to convert Result to ()
    async fn run_scanner_wrapped(state: Arc<RwLock<AppState>>) {
        let _ = scanner::run_scanner(state).await;
    }
    async fn run_watcher_wrapped(state: Arc<RwLock<AppState>>) {
        let _ = scanner::run_watcher(state).await;
    }
    async fn run_personal_sync_wrapped(state: Arc<RwLock<AppState>>) {
        let (db, ytm, period) = {
            let app = state.read().await;
            (app.db.clone(), app.ytm.clone(), app.config.ytm_sync_secs)
        };
        ytm::run_personal_sync(
            db,
            ytm,
            std::time::Duration::from_secs(period.clamp(60, 86_400)),
        )
        .await;
    }

    // Start background tasks with auto-restart on panic/error
    spawn_restarting("scanner", state.clone(), run_scanner_wrapped);
    spawn_restarting("watcher", state.clone(), run_watcher_wrapped);
    spawn_restarting("lb_sync", state.clone(), lb::run_sync_worker);
    spawn_restarting("lb_recs", state.clone(), lb::run_recs_worker);

    // Period personal sync (likes, library playlists) for profiles with
    // YouTube cookies.
    let (ytm_enabled, ytm_sync_secs) = {
        let app = state.read().await;
        (app.config.ytm_enabled, app.config.ytm_sync_secs)
    };
    if ytm_enabled && ytm_sync_secs > 0 {
        spawn_restarting("ytm_personal", state.clone(), run_personal_sync_wrapped);
    }

    // One-shot metadata backfill after META_VERSION changes. Ongoing
    // enrichment is lazy (sync_album/sync_artist when a page is opened).
    {
        let (db, ytm) = {
            let app = state.read().await;
            (app.db.clone(), app.ytm.clone())
        };
        tokio::spawn(async move {
            if let Err(error) = tokio::spawn(ytm::run_meta_reindex(db, ytm)).await {
                tracing::error!("Meta backfill task failed: {error}");
            }
        });
    }

    // Outbox worker with auto-restart
    spawn_restarting("outbox", state.clone(), outbox::run_outbox_worker);

    let protected = api::protected_routes()
        .route_layer(middleware::from_fn_with_state(state.clone(), require_auth));

    let app = Router::new()
        .route("/", get(web::serve_index))
        .route("/favicon.ico", get(web::serve_favicon))
        .route("/static", get(web::serve_static))
        .route("/static/*path", get(web::serve_static))
        .route("/assets", get(web::serve_static))
        .route("/assets/*path", get(web::serve_static))
        .route("/stream/:track_id", get(api::playback::stream_route))
        .nest("/rest", subsonic::routes(state.clone()))
        .merge(api::public_routes())
        .merge(protected)
        .layer(CorsLayer::permissive())
        .with_state(state)
        .layer(TraceLayer::new_for_http())
        .layer(axum::middleware::from_fn(
            error::catch_panic::catch_panic_middleware,
        ));

    let addr: SocketAddr = config.bind_addr.parse()?;
    info!("Listening on {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn require_auth(
    State(state): State<Arc<RwLock<AppState>>>,
    mut request: Request,
    next: Next,
) -> Response {
    let db = state.read().await.db.clone();
    match auth::user_from_headers(&db, request.headers()).await {
        Some(user) => {
            request.extensions_mut().insert(user);
            next.run(request).await
        }
        None => (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Требуется вход в аккаунт" })),
        )
            .into_response(),
    }
}
