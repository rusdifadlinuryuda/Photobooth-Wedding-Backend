use application::use_cases::AdminClaims;
use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use domain::errors::DomainError;

use crate::error::ApiError;
use crate::state::AppState;

/// Authenticated Wedding Organizer / Admin extractor backed by HS256 JWT.
#[derive(Debug, Clone)]
pub struct AdminAuth(pub AdminClaims);

impl FromRequestParts<AppState> for AdminAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header_val = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                ApiError::from(DomainError::Unauthorized(
                    "Missing Authorization bearer header".to_owned(),
                ))
            })?;

        let token = header_val
            .strip_prefix("Bearer ")
            .or_else(|| header_val.strip_prefix("bearer "))
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| {
                ApiError::from(DomainError::Unauthorized(
                    "Expected Authorization: Bearer <token>".to_owned(),
                ))
            })?;

        let claims = state.auth_service.verify_admin_jwt(token)?;
        Ok(Self(claims))
    }
}
