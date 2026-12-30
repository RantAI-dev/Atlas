use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use platform::{
    ApiResult, AppError, AppState, Caller, ErrorBody, JsonBody, Page, PageQuery, PathId,
    QueryParams, Role, transact,
};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::types::{Note, NoteInput, NoteView};

pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list, create))
        .routes(routes!(get, update, remove))
        .routes(routes!(lock))
}

/// Newest first.
#[utoipa::path(get, path = "/v1/notes", operation_id = "listNotes", params(PageQuery),
    responses((status = 200, body = Page<NoteView>), (status = "4XX", body = ErrorBody)))]
async fn list(
    State(state): State<AppState>,
    caller: Caller,
    QueryParams(query): QueryParams<PageQuery>,
) -> ApiResult<Json<Page<NoteView>>> {
    let notes = state.store.list::<Note>(caller.project, query.check()?);
    Ok(Json(notes.await?.map(NoteView::from)))
}

#[utoipa::path(get, path = "/v1/notes/{id}", operation_id = "getNote", params(("id" = Uuid, Path)),
    responses((status = 200, body = NoteView), (status = "4XX", body = ErrorBody)))]
async fn get(
    State(state): State<AppState>,
    caller: Caller,
    PathId(id): PathId,
) -> ApiResult<Json<NoteView>> {
    let note = state.store.get::<Note>(caller.project, id).await?;
    Ok(Json(note.into()))
}

/// The name is unique in the project; a second one is a 409.
#[utoipa::path(post, path = "/v1/notes", operation_id = "createNote", request_body = NoteInput,
    responses((status = 201, body = NoteView), (status = "4XX", body = ErrorBody)))]
async fn create(
    State(state): State<AppState>,
    caller: Caller,
    JsonBody(input): JsonBody<NoteInput>,
) -> ApiResult<(StatusCode, Json<NoteView>)> {
    caller.require(Role::Developer)?;
    let input = input.check()?;
    let now = state.clock.now();
    let note = Note {
        id: Uuid::now_v7(),
        project: caller.project,
        name: input.name,
        is_locked: false,
        created_at: now,
        updated_at: now,
    };
    transact!(state.store, async |tx| { tx.insert(&note).await })?;
    Ok((StatusCode::CREATED, Json(note.into())))
}

/// A locked note cannot be changed.
#[utoipa::path(patch, path = "/v1/notes/{id}", operation_id = "updateNote", params(("id" = Uuid, Path)),
    request_body = NoteInput,
    responses((status = 200, body = NoteView), (status = "4XX", body = ErrorBody)))]
async fn update(
    State(state): State<AppState>,
    caller: Caller,
    PathId(id): PathId,
    JsonBody(input): JsonBody<NoteInput>,
) -> ApiResult<Json<NoteView>> {
    caller.require(Role::Developer)?;
    let input = input.check()?;
    let changed = transact!(state.store, async |tx| {
        let mut note = tx.get::<Note>(caller.project, id).await?;
        if note.is_locked {
            return Err(AppError::conflict("This note is locked."));
        }
        note.name.clone_from(&input.name);
        note.updated_at = state.clock.now();
        tx.update(&note).await?;
        Ok(note.into_inner())
    })?;
    Ok(Json(changed.into()))
}

/// Admins only. Locking twice is not an error.
#[utoipa::path(post, path = "/v1/notes/{id}/lock", operation_id = "lockNote", params(("id" = Uuid, Path)),
    responses((status = 200, body = NoteView), (status = "4XX", body = ErrorBody)))]
async fn lock(
    State(state): State<AppState>,
    caller: Caller,
    PathId(id): PathId,
) -> ApiResult<Json<NoteView>> {
    caller.require(Role::Admin)?;
    let changed = transact!(state.store, async |tx| {
        let mut note = tx.get::<Note>(caller.project, id).await?;
        note.is_locked = true;
        note.updated_at = state.clock.now();
        tx.update(&note).await?;
        Ok(note.into_inner())
    })?;
    Ok(Json(changed.into()))
}

/// Its name is free again at once.
#[utoipa::path(delete, path = "/v1/notes/{id}", operation_id = "deleteNote", params(("id" = Uuid, Path)),
    responses((status = 204), (status = "4XX", body = ErrorBody)))]
async fn remove(
    State(state): State<AppState>,
    caller: Caller,
    PathId(id): PathId,
) -> ApiResult<StatusCode> {
    caller.require(Role::Developer)?;
    transact!(state.store, async |tx| {
        let note = tx.get::<Note>(caller.project, id).await?;
        tx.remove(note);
        Ok(())
    })?;
    Ok(StatusCode::NO_CONTENT)
}
