use axum::extract::FromRequest;

use crate::error::AppError;

/// `axum::Json`, but malformed bodies produce our JSON error shape (400)
/// instead of axum's plain-text rejection.
#[derive(Debug, FromRequest)]
#[from_request(via(axum::Json), rejection(AppError))]
pub struct AppJson<T>(pub T);
