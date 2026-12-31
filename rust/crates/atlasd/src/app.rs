use std::sync::Arc;

use axum::extract::State;
use axum::http::{Method, StatusCode, Uri};
use axum::middleware::from_fn;
use axum::response::{IntoResponse as _, Response};
use axum::routing::get;
use axum::{Json, Router};
use platform::{AppError, AppState, ErrorCode, around_request};
use serde::Serialize;
use utoipa::OpenApi as _;
use utoipa::openapi::OpenApi;
use utoipa_axum::router::OpenApiRouter;

use crate::console::Console;

#[derive(utoipa::OpenApi)]
#[openapi(info(title = "Atlas"), components(schemas(platform::ErrorBody)))]
struct Description;

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

const OK: Json<Health> = Json(Health { status: "ok" });

/// Every route of the service, and the console at every other address.
pub(crate) fn router(state: AppState, console: Console) -> Router {
    with_features(features::router(), state, console)
}

/// What the API offers, for the console's types.
pub(crate) fn description() -> OpenApi {
    OpenApiRouter::with_openapi(Description::openapi())
        .merge(features::router())
        .into_openapi()
}

fn with_features(features: OpenApiRouter<AppState>, state: AppState, console: Console) -> Router {
    let (features, _) = features.split_for_parts();
    let console = Arc::new(console);
    features
        .route("/health", get(async || OK))
        .route("/ready", get(ready))
        .fallback(async move |method: Method, uri: Uri| console.answer(&method, &uri))
        .method_not_allowed_fallback(async || AppError::new(ErrorCode::MethodNotAllowed))
        .layer(from_fn(around_request))
        .with_state(state)
}

#[derive(Serialize)]
struct NotReady {
    status: &'static str,
    checks: Checks,
}

#[derive(Serialize)]
struct Checks {
    etcd: &'static str,
}

/// 503 while the store does not answer, so that nobody is sent here. Why is in the log.
async fn ready(State(state): State<AppState>) -> Response {
    if state.store.ping().await.is_ok() {
        return OK.into_response();
    }
    let checks = Checks { etcd: "failed" };
    let status = "degraded";
    let body = Json(NotReady { status, checks });
    (StatusCode::SERVICE_UNAVAILABLE, body).into_response()
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use platform::testing::TestApp;
    use platform::{AppState, Clock, ErrorCode, Store};
    use tokio::net::TcpListener;
    use tower::ServiceExt as _;

    use crate::console::Console;

    fn router(state: AppState) -> axum::Router {
        super::router(state, Console::default())
    }

    #[tokio::test]
    async fn an_unknown_address_or_method_is_an_error_like_any_other() {
        let app = TestApp::with(router).await;
        let user = app.admin().await;
        assert_eq!(user.get("/v1/nothing").await.error(), (404, "not_found"));
        let deleted = user.delete("/health").await;
        assert_eq!(deleted.error(), (405, "method_not_allowed"));
    }

    #[tokio::test]
    async fn it_is_ready_when_the_store_answers() {
        let app = TestApp::with(router).await;
        assert_eq!(app.stranger().get("/ready").await.status, 200);
        assert_eq!(app.stranger().get("/health").await.status, 200);
    }

    /// Takes the connection and says nothing. The clock is a pretended one, so nobody waits.
    #[tokio::test(start_paused = true)]
    async fn a_store_that_hangs_is_a_timeout() {
        let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = [format!("http://{}", silent.local_addr().unwrap())];
        let store = Store::connect(&address, "test/").await.unwrap();
        let error = store.ping().await.unwrap_err();
        assert_eq!(error.code(), ErrorCode::Timeout);
    }

    #[tokio::test]
    async fn it_is_not_ready_when_the_store_does_not_answer() {
        let nobody = ["http://127.0.0.1:1".to_owned()];
        let state = AppState {
            store: Store::connect(&nobody, "test/").await.unwrap(),
            clock: Clock::default(),
        };
        let request = Request::get("/ready").body(Body::empty()).unwrap();
        let answer = router(state).oneshot(request).await.unwrap();
        assert_eq!(answer.status(), 503);
        assert!(answer.headers().contains_key("x-request-id"));
    }
}
