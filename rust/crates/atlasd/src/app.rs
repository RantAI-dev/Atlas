use axum::extract::State;
use axum::middleware::from_fn;
use axum::routing::get;
use axum::{Json, Router};
use platform::{ApiResult, AppError, AppState, ErrorCode, around_request};
use serde::Serialize;
use utoipa_axum::router::OpenApiRouter;

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

const OK: Json<Health> = Json(Health { status: "ok" });

/// Every route of the service.
pub(crate) fn router(state: AppState) -> Router {
    with_features(features::router(), state)
}

fn with_features(features: OpenApiRouter<AppState>, state: AppState) -> Router {
    let (features, _) = features.split_for_parts();
    features
        .route("/health", get(async || OK))
        .route("/ready", get(ready))
        .fallback(async || AppError::not_found())
        .method_not_allowed_fallback(async || AppError::new(ErrorCode::MethodNotAllowed))
        .layer(from_fn(around_request))
        .with_state(state)
}

/// 503 while the store does not answer, so that nobody is sent here.
async fn ready(State(state): State<AppState>) -> ApiResult<Json<Health>> {
    state.store.ping().await?;
    Ok(OK)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use platform::testing::TestApp;
    use platform::{AppState, Clock, Store};
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn an_unknown_address_or_method_is_an_error_like_any_other() {
        let app = TestApp::with(super::router).await;
        let user = app.admin().await;
        assert_eq!(user.get("/v1/nothing").await.error(), (404, "not_found"));
        let deleted = user.delete("/health").await;
        assert_eq!(deleted.error(), (405, "method_not_allowed"));
    }

    #[tokio::test]
    async fn it_is_ready_when_the_store_answers() {
        let app = TestApp::with(super::router).await;
        assert_eq!(app.stranger().get("/ready").await.status, 200);
        assert_eq!(app.stranger().get("/health").await.status, 200);
    }

    #[tokio::test]
    async fn it_is_not_ready_when_the_store_does_not_answer() {
        let nobody = ["http://127.0.0.1:1".to_owned()];
        let state = AppState {
            store: Store::connect(&nobody, "test/").await.unwrap(),
            clock: Clock::default(),
        };
        let request = Request::get("/ready").body(Body::empty()).unwrap();
        let answer = super::router(state).oneshot(request).await.unwrap();
        assert_eq!(answer.status(), 503);
        assert!(answer.headers().contains_key("retry-after"));
        assert!(answer.headers().contains_key("x-request-id"));
    }
}
