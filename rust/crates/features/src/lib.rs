//! One folder per feature. `crates/platform/tests/notes/` is the example to copy.

mod images;
mod sessions;
mod vms;

use platform::AppState;
use utoipa_axum::router::OpenApiRouter;

pub use images::add_image;
pub use vms::agents;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .merge(images::router())
        .merge(sessions::router())
        .merge(vms::router())
}
