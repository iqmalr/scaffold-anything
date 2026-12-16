use axum::Json;
use axum::extract::{FromRequest, FromRequestParts, State};
use axum::http::StatusCode;
use serde::Deserialize;

use super::error::ApiError;
use super::router::AppState;
use crate::domain::item::{Item, NewItem};

// Extractors whose rejections use the API error format instead of plain text.
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(ApiError))]
pub struct AppJson<T>(T);

#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(ApiError))]
pub struct AppPath<T>(T);

#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(ApiError))]
pub struct AppQuery<T>(T);

#[derive(Deserialize)]
pub struct ListParams {
    limit: Option<i64>,
    offset: Option<i64>,
}

pub async fn create(
    State(state): State<AppState>,
    AppJson(new): AppJson<NewItem>,
) -> Result<(StatusCode, Json<Item>), ApiError> {
    Ok((StatusCode::CREATED, Json(state.items.create(new).await?)))
}

pub async fn list(
    State(state): State<AppState>,
    AppQuery(params): AppQuery<ListParams>,
) -> Result<Json<Vec<Item>>, ApiError> {
    Ok(Json(state.items.list(params.limit, params.offset).await?))
}

pub async fn get(
    State(state): State<AppState>,
    AppPath(id): AppPath<i64>,
) -> Result<Json<Item>, ApiError> {
    Ok(Json(state.items.get(id).await?))
}

pub async fn replace(
    State(state): State<AppState>,
    AppPath(id): AppPath<i64>,
    AppJson(new): AppJson<NewItem>,
) -> Result<Json<Item>, ApiError> {
    Ok(Json(state.items.replace(id, new).await?))
}

pub async fn delete(
    State(state): State<AppState>,
    AppPath(id): AppPath<i64>,
) -> Result<StatusCode, ApiError> {
    state.items.delete(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
