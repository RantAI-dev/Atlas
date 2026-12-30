//! One folder per feature. There is none yet; `crates/platform/tests/notes/` shows what one looks like.

use platform::AppState;
use utoipa_axum::router::OpenApiRouter;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
}
