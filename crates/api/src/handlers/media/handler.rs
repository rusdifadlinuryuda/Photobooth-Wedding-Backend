use application::dto::{SignUploadCommand, WebhookAckResponse};
use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use domain::ports::SignedUploadParams;

use crate::error::{ApiError, ProblemDetails};
use crate::extractors::KioskSignedJson;
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/v1/media/sign-upload",
    tag = "Media",
    security(("kiosk_hmac" = [])),
    request_body = SignUploadCommand,
    responses(
        (status = 200, description = "Cloudinary SHA-256 signed upload parameters", body = SignedUploadParams),
        (status = 401, description = "Invalid kiosk HMAC", body = ProblemDetails),
        (status = 429, description = "Asset exceeds size limit", body = ProblemDetails)
    )
)]
pub async fn sign_upload(
    State(state): State<AppState>,
    KioskSignedJson { payload, .. }: KioskSignedJson<SignUploadCommand>,
) -> Result<Json<SignedUploadParams>, ApiError> {
    let signed = state.sign_media_upload.execute(payload)?;
    Ok(Json(signed))
}

#[utoipa::path(
    post,
    path = "/v1/webhooks/cloudinary",
    tag = "Media",
    request_body = application::dto::CloudinaryWebhookPayload,
    responses(
        (status = 200, description = "Webhook acknowledged", body = WebhookAckResponse),
        (status = 401, description = "Invalid Cloudinary webhook signature", body = ProblemDetails)
    )
)]
pub async fn cloudinary_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<WebhookAckResponse>, ApiError> {
    let timestamp = headers
        .get("x-cld-timestamp")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let signature = headers
        .get("x-cld-signature")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let ack = state
        .handle_media_webhook
        .execute(&body, timestamp, signature)
        .await?;
    Ok(Json(ack))
}
