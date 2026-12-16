use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

use super::error::ApiError;
use super::router::AppState;

/// Liveness: the process is up. Does not touch the database.
pub async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

/// Readiness: the database answers.
pub async fn ready(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    state.readiness.check().await.map_err(|e| {
        tracing::error!(error = %e, "readiness check failed");
        ApiError::unavailable()
    })?;
    Ok(Json(json!({ "status": "ok" })))
}
