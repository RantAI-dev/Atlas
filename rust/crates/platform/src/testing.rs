//! Calls a feature over HTTP in a test, as somebody with an API key, against a real store.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::expect_used,
    reason = "test support: a failure here is a failed test"
)]

pub mod sweep;

use std::sync::atomic::Ordering;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::middleware::from_fn;
use futures_util::future::join_all;
use http_body_util::BodyExt as _;
use serde_json::Value;
use tower::ServiceExt as _;
use utoipa_axum::router::OpenApiRouter;
use uuid::Uuid;

use crate::{AppState, Clock, ProjectId, Role, Store, around_request, issue_api_key};

pub struct TestApp {
    router: Router,
    /// For what a test cannot do over HTTP: `app.state.clock.advance(…)`.
    pub state: AppState,
}

pub struct TestUser {
    router: Router,
    key: String,
    project: Option<ProjectId>,
}

#[derive(Debug)]
pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    /// The JSON body, or null when there is none.
    pub body: Value,
}

/// A store with nothing in it, on the etcd that `scripts/dev-etcd.sh` starts.
pub async fn empty_store() -> Store {
    #[allow(
        clippy::disallowed_methods,
        reason = "tests have no Config, and this is the only setting they need"
    )]
    let endpoints = std::env::var("ATLAS_ETCD_ENDPOINTS")
        .expect("run the tests with ATLAS_ETCD_ENDPOINTS=\"$(scripts/dev-etcd.sh)\"");
    let endpoints: Vec<String> = endpoints.split(',').map(ToOwned::to_owned).collect();
    let root = format!("test/{}/", Uuid::now_v7());
    Store::connect(&endpoints, &root).await.unwrap()
}

impl TestApp {
    /// The endpoints of one feature, or of a few.
    pub async fn new(router: OpenApiRouter<AppState>) -> Self {
        let (router, _) = router.split_for_parts();
        let router = router.layer(from_fn(around_request));
        Self::with(|state| router.with_state(state)).await
    }

    /// A service that is put together somewhere else.
    pub async fn with(service: impl FnOnce(AppState) -> Router) -> Self {
        let state = AppState {
            store: empty_store().await,
            clock: Clock::default(),
        };
        Self {
            router: service(state.clone()),
            state,
        }
    }

    /// An admin of a new project.
    pub async fn admin(&self) -> TestUser {
        self.user(ProjectId::new(), Role::Admin).await
    }

    /// Somebody else in the project of `other`.
    pub async fn with_role(&self, role: Role, other: &TestUser) -> TestUser {
        self.user(other.project(), role).await
    }

    /// Somebody without an API key.
    #[must_use]
    pub fn stranger(&self) -> TestUser {
        TestUser {
            router: self.router.clone(),
            key: String::new(),
            project: None,
        }
    }

    /// How many requests the store has had so far.
    #[must_use]
    pub fn store_requests(&self) -> usize {
        self.state.store.requests.load(Ordering::Relaxed)
    }

    /// How many keys the store has given out so far.
    #[must_use]
    pub fn store_keys_read(&self) -> usize {
        self.state.store.keys_read.load(Ordering::Relaxed)
    }

    /// How often something was written to the store so far.
    #[must_use]
    pub fn store_writes(&self) -> usize {
        self.state.store.writes.load(Ordering::Relaxed)
    }

    async fn user(&self, project: ProjectId, role: Role) -> TestUser {
        let key = issue_api_key(&self.state, project, role, "test").await;
        TestUser {
            router: self.router.clone(),
            key: key.unwrap(),
            project: Some(project),
        }
    }
}

impl TestUser {
    /// For a record that no request can make.
    #[must_use]
    pub fn project(&self) -> ProjectId {
        self.project.expect("a stranger has no project")
    }

    pub async fn get(&self, path: &str) -> TestResponse {
        self.send("GET", path, None).await
    }

    pub async fn post(&self, path: &str, body: Value) -> TestResponse {
        self.send("POST", path, Some(body)).await
    }

    /// The same request `times` times at the same moment, for a rule that two callers can race for.
    pub async fn post_at_once(&self, path: &str, body: Value, times: usize) -> Vec<TestResponse> {
        join_all((0..times).map(|_| self.post(path, body.clone()))).await
    }

    pub async fn patch(&self, path: &str, body: Value) -> TestResponse {
        self.send("PATCH", path, Some(body)).await
    }

    pub async fn delete(&self, path: &str) -> TestResponse {
        self.send("DELETE", path, None).await
    }

    pub async fn send(&self, method: &str, path: &str, body: Option<Value>) -> TestResponse {
        self.send_with(method, path, body, &[]).await
    }

    /// With headers of your own.
    pub async fn send_with(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        headers: &[(&str, &str)],
    ) -> TestResponse {
        let mut request = Request::builder().method(method).uri(path);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        if !self.key.is_empty() {
            request = request.header(header::AUTHORIZATION, format!("Bearer {}", self.key));
        }
        let body = body.map_or_else(Body::empty, |json| Body::from(json.to_string()));
        let request = request
            .header(header::CONTENT_TYPE, "application/json")
            .body(body)
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let (status, headers) = (response.status(), response.headers().clone());
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        TestResponse {
            status,
            headers,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        }
    }
}

impl TestResponse {
    /// The status and the error code, which is what a client branches on: `(409, "conflict")`.
    #[must_use]
    pub fn error(&self) -> (u16, &str) {
        let code = self.body.pointer("/error/code").and_then(Value::as_str);
        (self.status.as_u16(), code.unwrap_or("no error code"))
    }

    /// The fields an `invalid_request` names, in order: `["/name"]`.
    #[must_use]
    pub fn bad_fields(&self) -> Vec<&str> {
        let errors = self.body.pointer("/error/errors").and_then(Value::as_array);
        errors
            .into_iter()
            .flatten()
            .filter_map(|error| error.get("field").and_then(Value::as_str))
            .collect()
    }

    /// The `id` of a created record.
    #[must_use]
    pub fn id(&self) -> &str {
        self.body.get("id").and_then(Value::as_str).unwrap()
    }
}
