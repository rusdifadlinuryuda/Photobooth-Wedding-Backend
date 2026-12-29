use axum::Json;
use axum::extract::{FromRequest, Request};
use domain::errors::DomainError;
use garde::Validate;
use serde::de::DeserializeOwned;

use crate::error::ApiError;

/// Custom Axum extractor combining JSON parsing with strict `garde` validation.
pub struct ValidatedJson<T>(pub T);

impl<S, T> FromRequest<S> for ValidatedJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate<Context = ()> + Send,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(|e| ApiError::bad_request(format!("Malformed JSON body: {e}")))?;

        value
            .validate()
            .map_err(|e| ApiError::from(DomainError::ValidationError(e.to_string())))?;

        Ok(Self(value))
    }
}
