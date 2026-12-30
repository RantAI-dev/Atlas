//! Refuses after it has written, and reads everything to show one row.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use platform::{
    ApiResult, AppState, Caller, JsonBody, Page, PageQuery, ProjectId, QueryParams, Record, Role,
    transact,
};
use serde::{Deserialize, Serialize};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

#[derive(Serialize, Deserialize, utoipa::ToSchema)]
struct Late {
    id: Uuid,
    #[schema(value_type = String)]
    project: ProjectId,
}

impl Record for Late {
    const KIND: &'static str = "late";

    fn id(&self) -> Uuid {
        self.id
    }

    fn project(&self) -> ProjectId {
        self.project
    }
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
struct LateInput {}

pub(super) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(list, create))
}

#[utoipa::path(get, path = "/v1/late", responses((status = 200, body = Page<Late>)))]
async fn list(
    State(state): State<AppState>,
    caller: Caller,
    QueryParams(query): QueryParams<PageQuery>,
) -> ApiResult<Json<Page<Late>>> {
    let limit = query.limit.and_then(|limit| usize::try_from(limit).ok());
    let everything = PageQuery::default().check()?;
    let mut page = state.store.list::<Late>(caller.project, everything).await?;
    page.data.truncate(limit.unwrap_or(50));
    Ok(Json(page))
}

#[utoipa::path(post, path = "/v1/late", request_body = LateInput, responses((status = 201, body = Late)))]
async fn create(
    State(state): State<AppState>,
    caller: Caller,
    JsonBody(_input): JsonBody<LateInput>,
) -> ApiResult<(StatusCode, Json<Late>)> {
    let late = Late {
        id: Uuid::now_v7(),
        project: caller.project,
    };
    transact!(state.store, async |tx| { tx.insert(&late).await })?;
    caller.require(Role::Developer)?;
    Ok((StatusCode::CREATED, Json(late)))
}
