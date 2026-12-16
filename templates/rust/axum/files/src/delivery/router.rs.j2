use std::sync::Arc;

use axum::Router;
use axum::routing::get;

use super::{health, item_handlers};
use crate::application::item_service::ItemService;
use crate::domain::repository::Readiness;

#[derive(Clone)]
pub struct AppState {
    pub items: ItemService,
    pub readiness: Arc<dyn Readiness>,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .route("/ready", get(health::ready))
        .route(
            "/api/v1/items",
            get(item_handlers::list).post(item_handlers::create),
        )
        .route(
            "/api/v1/items/{id}",
            get(item_handlers::get)
                .put(item_handlers::replace)
                .delete(item_handlers::delete),
        )
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;
    use crate::application::item_service::fake::FakeRepository;
    use crate::domain::error::DomainError;

    struct Ready(bool);

    #[async_trait]
    impl Readiness for Ready {
        async fn check(&self) -> Result<(), DomainError> {
            if self.0 {
                Ok(())
            } else {
                Err(DomainError::Internal("down".into()))
            }
        }
    }

    fn app(ready: bool) -> Router {
        router(AppState {
            items: ItemService::new(Arc::new(FakeRepository::default())),
            readiness: Arc::new(Ready(ready)),
        })
    }

    async fn call(
        app: &Router,
        method: &str,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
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
        let json = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        (status, json)
    }

    #[tokio::test]
    async fn health_is_ok() {
        let (status, body) = call(&app(true), "GET", "/health", None).await;
        assert_eq!((status, body), (StatusCode::OK, json!({"status": "ok"})));
    }

    #[tokio::test]
    async fn ready_follows_readiness() {
        assert_eq!(
            call(&app(true), "GET", "/ready", None).await.0,
            StatusCode::OK
        );
        let (status, body) = call(&app(false), "GET", "/ready", None).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["error"]["code"], "unavailable");
    }

    #[tokio::test]
    async fn crud_flow() {
        let app = app(true);
        let (status, created) = call(
            &app,
            "POST",
            "/api/v1/items",
            Some(json!({"name": "pen", "description": "blue"})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(
            created,
            json!({"id": 1, "name": "pen", "description": "blue"})
        );

        let (status, body) = call(&app, "GET", "/api/v1/items/1", None).await;
        assert_eq!((status, body), (StatusCode::OK, created));

        let (status, body) =
            call(&app, "PUT", "/api/v1/items/1", Some(json!({"name": "ink"}))).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({"id": 1, "name": "ink", "description": null}));

        let (status, body) = call(&app, "GET", "/api/v1/items", None).await;
        assert_eq!(
            (status, body.as_array().unwrap().len()),
            (StatusCode::OK, 1)
        );

        assert_eq!(
            call(&app, "DELETE", "/api/v1/items/1", None).await.0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            call(&app, "GET", "/api/v1/items/1", None).await.0,
            StatusCode::NOT_FOUND
        );
    }

    #[tokio::test]
    async fn errors_use_the_api_format() {
        let app = app(true);

        let (status, body) = call(&app, "GET", "/api/v1/items/7", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"]["code"], "not_found");

        let (status, body) = call(&app, "POST", "/api/v1/items", Some(json!({"name": " "}))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"]["code"], "validation_failed");

        let (status, body) = call(
            &app,
            "POST",
            "/api/v1/items",
            Some(json!({"name": "a", "extra": 1})),
        )
        .await;
        assert_eq!(status.as_u16() / 100, 4);
        assert_eq!(body["error"]["code"], "invalid_request");

        let (status, body) = call(&app, "GET", "/api/v1/items/abc", None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"]["code"], "invalid_request");

        let (status, body) = call(&app, "GET", "/api/v1/items?limit=1000", None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"]["code"], "validation_failed");
    }
}
