use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::{ApiError, ProblemDetails};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReadinessResponse {
    pub status: String,
}

#[utoipa::path(
    get,
    path = "/healthz",
    tag = "System",
    responses(
        (status = 200, description = "Liveness OK (zero DB call)", body = HealthResponse)
    )
)]
pub async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_owned(),
        service: "rusdi-risa-photobooth-be".to_owned(),
    })
}

#[utoipa::path(
    get,
    path = "/readyz",
    tag = "System",
    responses(
        (status = 200, description = "Database & config ready", body = ReadinessResponse),
        (status = 503, description = "Dependency unavailable", body = ProblemDetails)
    )
)]
pub async fn readyz(State(state): State<AppState>) -> Result<Json<ReadinessResponse>, ApiError> {
    state
        .readiness
        .check_ready()
        .await
        .map_err(ApiError::service_unavailable)?;

    Ok(Json(ReadinessResponse {
        status: "ready".to_owned(),
    }))
}
