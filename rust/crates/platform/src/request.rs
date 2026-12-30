use std::panic::AssertUnwindSafe;

use axum::extract::{MatchedPath, Request};
use axum::http::HeaderValue;
use axum::middleware::Next;
use axum::response::{IntoResponse as _, Response};
use futures_util::FutureExt as _;
use uuid::Uuid;

use crate::AppError;
use crate::api_error::sent_request_id;

tokio::task_local! {
    static REQUEST_ID: String;
}

/// The outermost layer: gives the request an id and puts it on the response, turns a panic into a 500, and
/// writes one log line.
pub async fn around_request(request: Request, next: Next) -> Response {
    let id = sent_request_id(request.headers())
        .map_or_else(|| Uuid::now_v7().to_string(), ToOwned::to_owned);
    let method = request.method().clone();
    // The template, `/v1/vms/{id}`, so that equal requests count together and no address is logged.
    let matched = request.extensions().get::<MatchedPath>();
    let route = matched.map_or("none", MatchedPath::as_str).to_owned();
    let started = std::time::Instant::now();
    let mut response = REQUEST_ID
        .scope(id.clone(), async {
            let answer = AssertUnwindSafe(next.run(request)).catch_unwind().await;
            answer.unwrap_or_else(|_| AppError::internal("a handler panicked").into_response())
        })
        .await;
    if let Ok(value) = HeaderValue::from_str(&id) {
        response.headers_mut().insert("x-request-id", value);
    }
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let status = response.status().as_u16();
    tracing::info!(request_id = id, %method, route, status, duration_ms, "request");
    response
}

pub(crate) fn current_request_id() -> String {
    REQUEST_ID
        .try_with(Clone::clone)
        .unwrap_or_else(|_| Uuid::now_v7().to_string())
}
