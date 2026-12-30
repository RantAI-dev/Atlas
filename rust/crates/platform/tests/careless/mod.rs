//! A feature with the mistakes that the sweep looks for. Nothing here is an example to follow.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "one of the mistakes is a panic"
)]

mod late;

use std::sync::Mutex;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use platform::{ApiResult, AppError, AppState, Caller, JsonBody, PathId};
use serde::{Deserialize, Serialize};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

/// Shared by everybody, so every project sees every record.
static ALL: Mutex<Vec<Careless>> = Mutex::new(Vec::new());

#[derive(Clone, Serialize, utoipa::ToSchema)]
struct Careless {
    id: Uuid,
    owner_name: String,
}

#[derive(Serialize, utoipa::ToSchema)]
struct Everything {
    data: Vec<Careless>,
}

#[derive(Deserialize, utoipa::ToSchema)]
struct CarelessInput {
    size: i64,
    /// Described as required, and a request without it passes.
    #[schema(required)]
    note: Option<String>,
}

#[derive(Deserialize, utoipa::ToSchema)]
struct PickyInput {
    code: String,
}

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(health))
        .routes(routes!(list, create))
        .routes(routes!(get))
        .routes(routes!(picky))
        .merge(late::router())
}

#[utoipa::path(get, path = "/wrong/health", responses((status = 200)))]
async fn health() -> StatusCode {
    StatusCode::OK
}

#[utoipa::path(get, path = "/v1/careless", responses((status = 200, body = Everything)))]
async fn list(State(state): State<AppState>, _caller: Caller) -> ApiResult<Json<Everything>> {
    let data = ALL.lock().unwrap().clone();
    for _ in &data {
        state.store.ping().await?;
    }
    Ok(Json(Everything { data }))
}

#[utoipa::path(get, path = "/v1/careless/{id}", params(("id" = Uuid, Path)),
    responses((status = 200, body = Careless)))]
async fn get(_caller: Caller, PathId(id): PathId) -> ApiResult<Json<Careless>> {
    let all = ALL.lock().unwrap();
    let found = all.iter().find(|one| one.id == id).cloned();
    found.map(Json).ok_or(AppError::not_found())
}

#[utoipa::path(post, path = "/v1/careless", request_body = CarelessInput,
    responses((status = 201, body = Careless)))]
async fn create(
    _caller: Caller,
    JsonBody(input): JsonBody<CarelessInput>,
) -> ApiResult<(StatusCode, Json<Careless>)> {
    let size = usize::try_from(input.size).expect("nobody sends a negative size");
    let made = Careless {
        id: Uuid::now_v7(),
        owner_name: format!("{size} {}", input.note.unwrap_or_default()),
    };
    ALL.lock().unwrap().push(made.clone());
    Ok((StatusCode::CREATED, Json(made)))
}

/// Refuses what its description allows, so the sweep cannot try it.
#[utoipa::path(post, path = "/v1/picky", request_body = PickyInput, responses((status = 201)))]
async fn picky(_caller: Caller, JsonBody(input): JsonBody<PickyInput>) -> ApiResult<StatusCode> {
    if input.code != "sesame" {
        return Err(AppError::conflict("This code is not known."));
    }
    Ok(StatusCode::CREATED)
}
