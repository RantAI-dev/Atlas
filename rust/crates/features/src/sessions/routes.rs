use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::http::header::SET_COOKIE;
use axum::response::AppendHeaders;
use platform::{ApiResult, AppState, Caller, ErrorBody, JsonBody, sign_in, sign_out};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::types::{SessionView, SignInInput};

type SetCookie = AppendHeaders<[(axum::http::HeaderName, String); 1]>;

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(get, start, end))
}

/// Who is calling.
#[utoipa::path(get, path = "/v1/session", operation_id = "getSession",
    responses((status = 200, body = SessionView), (status = "4XX", body = ErrorBody)))]
async fn get(caller: Caller) -> Json<SessionView> {
    Json(caller.into())
}

/// Signs in with an account of the console. The session is in a cookie and ends after 12 hours.
#[utoipa::path(post, path = "/v1/session", operation_id = "signIn", request_body = SignInInput,
    responses((status = 201, body = SessionView), (status = "4XX", body = ErrorBody)))]
// shape-allow caller: this is how somebody becomes a caller; it checks the password itself
async fn start(
    State(state): State<AppState>,
    JsonBody(input): JsonBody<SignInInput>,
) -> ApiResult<(StatusCode, SetCookie, Json<SessionView>)> {
    let input = input.check()?;
    let (caller, cookie) = sign_in(&state, &input.name, input.password).await?;
    let cookie = AppendHeaders([(SET_COOKIE, cookie)]);
    Ok((StatusCode::CREATED, cookie, Json(caller.into())))
}

/// Signs out. The cookie is worth nothing afterwards, also to somebody who copied it.
#[utoipa::path(delete, path = "/v1/session", operation_id = "signOut",
    responses((status = 204), (status = "4XX", body = ErrorBody)))]
async fn end(State(state): State<AppState>, caller: Caller) -> ApiResult<(StatusCode, SetCookie)> {
    let cookie = sign_out(&state, caller).await?;
    Ok((
        StatusCode::NO_CONTENT,
        AppendHeaders([(SET_COOKIE, cookie)]),
    ))
}
