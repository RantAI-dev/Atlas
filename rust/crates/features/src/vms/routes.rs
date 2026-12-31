use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use platform::{
    ApiResult, AppState, Caller, ErrorBody, ErrorCode, JsonBody, Page, PageQuery, PathId,
    QueryParams, Role, transact,
};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::agents::is_reporting;
use super::password::hash;
use super::types::{Vm, VmInput, VmView};
use crate::images::Image;

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, create))
        .routes(routes!(get))
}

/// Newest first.
#[utoipa::path(get, path = "/v1/vms", operation_id = "listVms", params(PageQuery),
    responses((status = 200, body = Page<VmView>), (status = "4XX", body = ErrorBody)))]
async fn list(
    State(state): State<AppState>,
    caller: Caller,
    QueryParams(query): QueryParams<PageQuery>,
) -> ApiResult<Json<Page<VmView>>> {
    let vms = state
        .store
        .list::<Vm>(caller.project, query.check()?)
        .await?;
    let is_known = is_reporting(&state).await?;
    Ok(Json(vms.map(|vm| VmView::of(vm, is_known))))
}

#[utoipa::path(get, path = "/v1/vms/{id}", operation_id = "getVm", params(("id" = Uuid, Path)),
    responses((status = 200, body = VmView), (status = "4XX", body = ErrorBody)))]
async fn get(
    State(state): State<AppState>,
    caller: Caller,
    PathId(id): PathId,
) -> ApiResult<Json<VmView>> {
    let vm = state.store.get::<Vm>(caller.project, id).await?;
    Ok(Json(VmView::of(vm, is_reporting(&state).await?)))
}

/// The VM is Creating when this returns, and then goes to Running by itself.
#[utoipa::path(post, path = "/v1/vms", operation_id = "createVm", request_body = VmInput,
    responses((status = 201, body = VmView), (status = "4XX", body = ErrorBody)))]
async fn create(
    State(state): State<AppState>,
    caller: Caller,
    JsonBody(input): JsonBody<VmInput>,
) -> ApiResult<(StatusCode, Json<VmView>)> {
    caller.require(Role::Developer)?;
    let image = state.store.get::<Image>(caller.project, input.image_id);
    let image = match image.await {
        Err(error) if error.code() == ErrorCode::NotFound => None,
        found => Some(found?),
    };
    input.check(image.as_ref())?;
    let vm = Vm {
        id: Uuid::now_v7(),
        project: caller.project,
        name: input.name,
        image_id: input.image_id,
        image_name: image.map(|image| image.name).unwrap_or_default(),
        cpus: input.cpus,
        memory_mib: input.memory_mib,
        disk_gib: input.disk_gib,
        user_name: input.user_name,
        password_hash: hash(input.password).await?,
        generation: 1,
        observed: None,
        created_by: caller.name,
        created_at: state.clock.now(),
    };
    transact!(state.store, async |tx| { tx.insert(&vm).await })?;
    Ok((StatusCode::CREATED, Json(VmView::of(vm, true))))
}
