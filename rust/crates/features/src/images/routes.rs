use axum::Json;
use axum::extract::State;
use platform::{ApiResult, AppState, Caller, ErrorBody, Page, PageQuery, QueryParams};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::types::{Image, ImageView};

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(list))
}

/// What a VM can start from. Newest first.
#[utoipa::path(get, path = "/v1/images", operation_id = "listImages", params(PageQuery),
    responses((status = 200, body = Page<ImageView>), (status = "4XX", body = ErrorBody)))]
async fn list(
    State(state): State<AppState>,
    caller: Caller,
    QueryParams(query): QueryParams<PageQuery>,
) -> ApiResult<Json<Page<ImageView>>> {
    let images = state.store.list::<Image>(caller.project, query.check()?);
    Ok(Json(images.await?.map(ImageView::from)))
}
