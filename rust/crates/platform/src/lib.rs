//! What every feature needs and no feature owns: who is calling, the store, errors, request parsing, lists,
//! validation, time. It knows nothing about any feature. Features import from the root of this crate.

mod account;
mod api_error;
mod caller;
mod check;
mod clock;
mod cluster;
mod error;
mod error_codes;
mod extract;
mod keys;
mod nullable;
mod page;
mod project;
mod request;
mod secret;
mod session;
mod state;
mod store;
#[cfg(feature = "testing")]
pub mod testing;
mod transaction;

pub use account::add_account;
pub use api_error::{ApiError, ErrorBody, FieldError};
pub use caller::{Caller, Role, built_in_project, issue_api_key};
pub use check::Check;
pub use clock::{Clock, Instant};
pub use cluster::{Changes, ClusterValue};
pub use error::{ApiResult, AppError};
pub use error_codes::ErrorCode;
pub use extract::{JsonBody, PathId, QueryParams};
pub use nullable::Nullable;
pub use page::{Page, PageQuery, PageRequest};
pub use project::ProjectId;
pub use request::around_request;
pub use secret::Secret;
pub use session::{SESSION_SECONDS, sign_in, sign_out};
pub use state::AppState;
pub use store::{Record, Store, Stored};
pub use transaction::{Attempts, Transaction};
