use application::dto::{
    HeartbeatAckResponse, KioskHeartbeatCommand, SyncSessionCommand, SyncSessionResponse,
};
use axum::Json;
use axum::extract::State;

use crate::error::{ApiError, ProblemDetails};
use crate::extractors::KioskSignedJson;
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/v1/kiosk/sessions/sync",
    tag = "Kiosk",
    security(("kiosk_hmac" = [])),
    request_body = SyncSessionCommand,
    responses(
        (status = 200, description = "Idempotent session sync committed", body = SyncSessionResponse),
        (status = 401, description = "Invalid kiosk HMAC", body = ProblemDetails),
        (status = 422, description = "Validation error", body = ProblemDetails)
    )
)]
pub async fn sync_session(
    State(state): State<AppState>,
    KioskSignedJson { payload, .. }: KioskSignedJson<SyncSessionCommand>,
) -> Result<Json<SyncSessionResponse>, ApiError> {
    let response = state.sync_session.execute(payload).await?;
    Ok(Json(response))
}

#[utoipa::path(
    post,
    path = "/v1/kiosk/heartbeat",
    tag = "Kiosk",
    security(("kiosk_hmac" = [])),
    request_body = KioskHeartbeatCommand,
    responses(
        (status = 200, description = "Heartbeat recorded", body = HeartbeatAckResponse),
        (status = 401, description = "Invalid kiosk HMAC", body = ProblemDetails)
    )
)]
pub async fn kiosk_heartbeat(
    State(state): State<AppState>,
    KioskSignedJson { payload, .. }: KioskSignedJson<KioskHeartbeatCommand>,
) -> Result<Json<HeartbeatAckResponse>, ApiError> {
    let response = state.heartbeat_service.execute(payload).await?;
    Ok(Json(response))
}
