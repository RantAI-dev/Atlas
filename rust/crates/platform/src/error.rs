use axum::response::{IntoResponse, Response};

use crate::request::current_request_id;
use crate::{ApiError, ErrorCode, FieldError};

pub type ApiResult<T> = Result<T, AppError>;

/// Why a request failed. A handler returns it with `?`; the response body is built here only.
#[derive(Debug)]
pub struct AppError(ApiError);

impl AppError {
    #[must_use]
    pub const fn new(code: ErrorCode) -> Self {
        Self(ApiError::new(code))
    }

    /// It does not exist, or it belongs to another project. The caller cannot tell which.
    #[must_use]
    pub const fn not_found() -> Self {
        Self::new(ErrorCode::NotFound)
    }

    /// A duplicate, or the wrong state for this action. The message is for a person.
    #[must_use]
    pub fn conflict(message: &str) -> Self {
        Self(ApiError::new(ErrorCode::Conflict).message(message))
    }

    /// A sign-in that failed. It does not say whether the account exists.
    #[must_use]
    pub(crate) fn wrong_sign_in() -> Self {
        Self(
            ApiError::new(ErrorCode::Unauthenticated)
                .message("The account or the password is not right."),
        )
    }

    /// One bad query or path parameter. For a body, use [`crate::Check`].
    #[must_use]
    pub fn field(name: &str, message: &str) -> Self {
        Self::fields(vec![FieldError::new(name.to_owned(), message.to_owned())])
    }

    #[must_use]
    pub(crate) fn fields(errors: Vec<FieldError>) -> Self {
        Self(ApiError::invalid(errors))
    }

    #[must_use]
    pub(crate) fn invalid(message: &str) -> Self {
        Self(ApiError::new(ErrorCode::InvalidRequest).message(message))
    }

    /// A bug on our side. The cause goes to the log and never to the caller.
    pub fn internal(cause: impl std::fmt::Display) -> Self {
        let request_id = current_request_id();
        tracing::error!(error = %cause, request_id, "request failed");
        Self::new(ErrorCode::Internal)
    }

    /// The store does not answer. The caller can try again; the cause goes to the log only.
    pub fn unavailable(cause: impl std::fmt::Display) -> Self {
        let request_id = current_request_id();
        tracing::warn!(error = %cause, request_id, "the store does not answer");
        Self(ApiError::new(ErrorCode::Unavailable).retry_after(1))
    }

    /// The store took too long, and may have done it or not. The cause goes to the log only.
    pub(crate) fn timeout(cause: impl std::fmt::Display) -> Self {
        let request_id = current_request_id();
        tracing::warn!(error = %cause, request_id, "the store takes too long");
        Self(ApiError::new(ErrorCode::Timeout).retry_after(1))
    }

    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        self.0.code
    }
}

/// For the person at a command line: what the response says, on one line.
impl std::fmt::Display for AppError {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(to)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        self.0.into_response(&current_request_id())
    }
}
