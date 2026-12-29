use application::dto::{DeliveryQueuedResponse, DispatchEmailCommand, GuestGalleryView};
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use garde::Validate;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::error::{ApiError, ProblemDetails};
use crate::extractors::ValidatedJson;
use crate::handlers::gallery_ssr::GalleryQuery;
use crate::state::AppState;

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GalleryEmailBody {
    #[garde(email)]
    pub email: String,
}

#[utoipa::path(
    get,
    path = "/v1/gallery/{short_code}",
    tag = "Guest Gallery",
    params(
        ("short_code" = String, Path, description = "Human-readable session code"),
        ("t" = Option<String>, Query, description = "Optional access token")
    ),
    responses(
        (status = 200, description = "Guest gallery metadata & download links", body = GuestGalleryView),
        (status = 202, description = "Session still syncing", body = ProblemDetails),
        (status = 404, description = "Session not found", body = ProblemDetails)
    )
)]
pub async fn get_gallery_json(
    State(state): State<AppState>,
    Path(short_code): Path<String>,
    Query(query): Query<GalleryQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let view = state
        .get_guest_gallery
        .get_gallery(&short_code, query.t.as_deref())
        .await?;

    let mut headers = HeaderMap::new();
    headers.insert(
        axum::http::header::HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow"),
    );

    Ok((StatusCode::OK, headers, Json(view)))
}

#[utoipa::path(
    post,
    path = "/v1/gallery/{short_code}/email",
    tag = "Guest Gallery",
    params(("short_code" = String, Path, description = "Human-readable session code")),
    request_body = GalleryEmailBody,
    responses(
        (status = 202, description = "Email queued in transactional outbox", body = DeliveryQueuedResponse),
        (status = 404, description = "Session not found", body = ProblemDetails),
        (status = 422, description = "Invalid email address", body = ProblemDetails)
    )
)]
pub async fn queue_gallery_email(
    State(state): State<AppState>,
    Path(short_code): Path<String>,
    ValidatedJson(body): ValidatedJson<GalleryEmailBody>,
) -> Result<(StatusCode, Json<DeliveryQueuedResponse>), ApiError> {
    let response = state
        .dispatch_delivery
        .execute(DispatchEmailCommand {
            short_code,
            email: body.email,
        })
        .await?;
    Ok((StatusCode::ACCEPTED, Json(response)))
}
