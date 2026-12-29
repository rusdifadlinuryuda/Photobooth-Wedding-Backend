use axum::body::Bytes;
use axum::extract::{FromRequest, Request};
use domain::errors::DomainError;
use garde::Validate;
use serde::de::DeserializeOwned;

use crate::error::ApiError;
use crate::state::AppState;

/// Verifies `X-Kiosk-Id`, `X-Kiosk-Timestamp`, and HMAC-SHA256 `X-Kiosk-Signature`
/// over the raw request body, then deserializes JSON and runs `garde` validation.
pub struct KioskSignedJson<T> {
    pub kiosk_id: String,
    pub payload: T,
}

impl<T> FromRequest<AppState> for KioskSignedJson<T>
where
    T: DeserializeOwned + Validate<Context = ()> + Send,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &AppState) -> Result<Self, Self::Rejection> {
        let headers = req.headers();
        let kiosk_id = headers
            .get("x-kiosk-id")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ApiError::from(DomainError::Unauthorized(
                    "Missing X-Kiosk-Id header".to_owned(),
                ))
            })?
            .to_owned();

        let timestamp = headers
            .get("x-kiosk-timestamp")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                ApiError::from(DomainError::Unauthorized(
                    "Missing X-Kiosk-Timestamp header".to_owned(),
                ))
            })?
            .trim()
            .parse::<i64>()
            .map_err(|_| {
                ApiError::from(DomainError::Unauthorized(
                    "Invalid X-Kiosk-Timestamp header".to_owned(),
                ))
            })?;

        let signature = headers
            .get("x-kiosk-signature")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                ApiError::from(DomainError::Unauthorized(
                    "Missing X-Kiosk-Signature header".to_owned(),
                ))
            })?
            .to_owned();

        let bytes = Bytes::from_request(req, state)
            .await
            .map_err(|e| ApiError::bad_request(format!("Failed to read request body: {e}")))?;

        state
            .auth_service
            .verify_kiosk_hmac(&kiosk_id, timestamp, &bytes, &signature)?;

        let payload: T = serde_json::from_slice(&bytes)
            .map_err(|e| ApiError::bad_request(format!("Malformed JSON payload: {e}")))?;
        payload
            .validate()
            .map_err(|e| ApiError::from(DomainError::ValidationError(e.to_string())))?;

        Ok(Self { kiosk_id, payload })
    }
}
