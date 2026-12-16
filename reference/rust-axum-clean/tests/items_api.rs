//! Runs the real router against a real PostgreSQL database.
//! Ignored by default. Run with: DATABASE_URL=... cargo test -- --ignored
//! `#[sqlx::test]` creates a fresh database per test and applies ./migrations.

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use my_api::application::item_service::ItemService;
use my_api::delivery::router::{AppState, router};
use my_api::infrastructure::postgres_item_repository::PostgresItemRepository;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

fn app(pool: PgPool) -> Router {
    let repository = Arc::new(PostgresItemRepository::new(pool));
    router(AppState {
        items: ItemService::new(repository.clone()),
        readiness: repository,
    })
}

async fn call(app: &Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        },
    )
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn ready_and_crud_against_postgres(pool: PgPool) {
    let app = app(pool);
    assert_eq!(call(&app, "GET", "/ready", None).await.0, StatusCode::OK);

    let (status, created) = call(
        &app,
        "POST",
        "/api/v1/items",
        Some(json!({"name": "pen", "description": "blue"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap();
    let uri = format!("/api/v1/items/{id}");

    assert_eq!(
        call(&app, "GET", &uri, None).await,
        (StatusCode::OK, created)
    );

    let (status, body) = call(&app, "PUT", &uri, Some(json!({"name": "ink"}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"id": id, "name": "ink", "description": null}));

    let (status, list) = call(&app, "GET", "/api/v1/items?limit=5", None).await;
    assert_eq!(
        (status, list.as_array().unwrap().len()),
        (StatusCode::OK, 1)
    );

    assert_eq!(
        call(&app, "DELETE", &uri, None).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(call(&app, "GET", &uri, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        call(&app, "DELETE", &uri, None).await.0,
        StatusCode::NOT_FOUND
    );
}
