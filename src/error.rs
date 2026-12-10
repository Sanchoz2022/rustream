//! Unified error handling for the server.

use axum::{
    body::Body,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use std::fmt;
use thiserror::Error;
use tracing::error;

use crate::subsonic::{VERSION, SERVER_NAME, SERVER_VERSION};

/// Application error type that can be converted to Subsonic-compatible responses.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Bad request: {0}")]
    BadRequest(String),
    #[error("Unauthorized: {0}")]
    Unauthorized(String),
    #[error("Internal error: {0}")]
    Internal(String),
    #[error("Upstream error: {0}")]
    Upstream(String),
    #[error("Timeout: {0}")]
    Timeout(String),
    #[error("Service unavailable: {0}")]
    ServiceUnavailable(String),
}

impl AppError {
    /// Get the Subsonic error code for this error.
    fn subsonic_code(&self) -> i32 {
        match self {
            AppError::NotFound(_) => 70,
            AppError::BadRequest(_) => 10,
            AppError::Unauthorized(_) => 40,
            AppError::Internal(_) => 0,
            AppError::Upstream(_) => 0,
            AppError::Timeout(_) => 0,
            AppError::ServiceUnavailable(_) => 0,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let code = self.subsonic_code();
        let message = self.to_string();

        let body = Json(json!({
            "subsonic-response": {
                "status": "failed",
                "version": VERSION,
                "type": SERVER_NAME,
                "serverVersion": SERVER_VERSION,
                "openSubsonic": true,
                "error": { "code": code, "message": message }
            }
        }));

        (StatusCode::OK, body).into_response()
    }
}

/// Helper to convert any error to AppError.
pub fn into_app_error<E: fmt::Display + fmt::Debug + Send + Sync + 'static>(err: E) -> AppError {
    error!("Internal error: {}", err);
    AppError::Internal(err.to_string())
}

/// Result type using AppError.
pub type AppResult<T> = Result<T, AppError>;

/// Layer to catch panics and convert them to error responses.
/// Uses a middleware approach that doesn't require the inner service to be Clone.
pub mod catch_panic {
    use axum::{
        body::Body,
        http::{Request, Response, StatusCode},
        middleware::Next,
        response::IntoResponse,
    };
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use tracing::error;

    use super::AppError;

    /// Middleware that catches panics in the request handler.
    pub async fn catch_panic_middleware(
        request: Request<Body>,
        next: Next,
    ) -> Response<Body> {
        let result = catch_unwind(AssertUnwindSafe(|| next.run(request)));
        match result {
            Ok(response) => response.await,
            Err(panic) => {
                let msg = if let Some(s) = panic.downcast_ref::<&str>() {
                    s.to_string()
                } else if let Some(s) = panic.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "Unknown panic".to_string()
                };
                error!("Panic caught in request handler: {}", msg);
                let err = AppError::Internal(format!("Internal server error: {}", msg));
                err.into_response()
            }
        }
    }
}