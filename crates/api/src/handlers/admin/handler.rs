use application::dto::{
    ExportManifestResponse, ModerateSessionCommand, PinLoginCommand, PinLoginResponse,
    UpdateEventSettingsCommand,
};
use application::use_cases::AuthService;
use axum::Json;
use axum::extract::{Path, Query, State};
use domain::entities::{PhotoSession, WeddingEvent};
use domain::errors::DomainError;
use domain::ports::DashboardAnalytics;
use serde::Deserialize;
use uuid::Uuid;

use crate::error::{ApiError, ProblemDetails};
use crate::extractors::{AdminAuth, ValidatedJson};
use crate::state::AppState;

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardQuery {
    pub event_slug: Option<String>,
}

#[utoipa::path(
    post,
    path = "/v1/admin/auth/pin",
    tag = "Admin",
    request_body = PinLoginCommand,
    responses(
        (status = 200, description = "Admin JWT issued (12h TTL)", body = PinLoginResponse),
        (status = 401, description = "Invalid PIN", body = ProblemDetails),
        (status = 429, description = "Too many login attempts")
    )
)]
pub async fn admin_pin_login(
    State(state): State<AppState>,
    ValidatedJson(cmd): ValidatedJson<PinLoginCommand>,
) -> Result<Json<PinLoginResponse>, ApiError> {
    let event = state
        .event_repo
        .find_by_slug(&cmd.event_slug)
        .await?
        .ok_or_else(|| DomainError::Unauthorized("Invalid credentials".to_owned()))?;

    if !AuthService::verify_pin(&cmd.pin, &event.admin_pin_hash) {
        return Err(ApiError::from(DomainError::Unauthorized(
            "Invalid credentials".to_owned(),
        )));
    }

    let (access_token, expires_in_secs) =
        state.auth_service.issue_admin_jwt(event.id, &event.slug)?;

    Ok(Json(PinLoginResponse {
        access_token,
        token_type: "Bearer".to_owned(),
        expires_in_secs,
    }))
}

#[utoipa::path(
    get,
    path = "/v1/admin/dashboard",
    tag = "Admin",
    security(("admin_jwt" = [])),
    params(("eventSlug" = Option<String>, Query, description = "Defaults to JWT event slug")),
    responses(
        (status = 200, description = "Real-time dashboard metrics", body = DashboardAnalytics),
        (status = 401, description = "Unauthorized", body = ProblemDetails)
    )
)]
pub async fn admin_dashboard(
    State(state): State<AppState>,
    AdminAuth(claims): AdminAuth,
    Query(query): Query<DashboardQuery>,
) -> Result<Json<DashboardAnalytics>, ApiError> {
    let slug = query.event_slug.as_deref().unwrap_or(&claims.event_slug);
    let metrics = state.admin_analytics.get_dashboard(slug).await?;
    Ok(Json(metrics))
}

#[utoipa::path(
    patch,
    path = "/v1/admin/sessions/{id}/moderation",
    tag = "Admin",
    security(("admin_jwt" = [])),
    params(("id" = Uuid, Path, description = "Photo session UUIDv7")),
    request_body = ModerateSessionCommand,
    responses(
        (status = 200, description = "Moderation updated & broadcast", body = PhotoSession),
        (status = 401, description = "Unauthorized", body = ProblemDetails),
        (status = 404, description = "Session not found", body = ProblemDetails)
    )
)]
pub async fn moderate_session(
    State(state): State<AppState>,
    AdminAuth(_claims): AdminAuth,
    Path(id): Path<Uuid>,
    Json(cmd): Json<ModerateSessionCommand>,
) -> Result<Json<PhotoSession>, ApiError> {
    let updated = state
        .moderate_session
        .set_moderation(&cmd.event_slug, id, cmd.status)
        .await?;
    Ok(Json(updated))
}

#[utoipa::path(
    patch,
    path = "/v1/admin/events/{slug}/settings",
    tag = "Admin",
    security(("admin_jwt" = [])),
    params(("slug" = String, Path, description = "Event slug")),
    request_body = UpdateEventSettingsCommand,
    responses(
        (status = 200, description = "Event settings updated & theme broadcast", body = WeddingEvent),
        (status = 401, description = "Unauthorized", body = ProblemDetails)
    )
)]
pub async fn update_event_settings(
    State(state): State<AppState>,
    AdminAuth(_claims): AdminAuth,
    Path(slug): Path<String>,
    ValidatedJson(cmd): ValidatedJson<UpdateEventSettingsCommand>,
) -> Result<Json<WeddingEvent>, ApiError> {
    let updated = state
        .moderate_session
        .update_event_settings(&slug, cmd)
        .await?;
    Ok(Json(updated))
}

#[utoipa::path(
    get,
    path = "/v1/admin/events/{slug}/export-manifest",
    tag = "Admin",
    security(("admin_jwt" = [])),
    params(("slug" = String, Path, description = "Event slug")),
    responses(
        (status = 200, description = "Full post-event archive manifest", body = ExportManifestResponse),
        (status = 401, description = "Unauthorized", body = ProblemDetails)
    )
)]
pub async fn export_manifest(
    State(state): State<AppState>,
    AdminAuth(_claims): AdminAuth,
    Path(slug): Path<String>,
) -> Result<Json<ExportManifestResponse>, ApiError> {
    let manifest = state.admin_analytics.build_export_manifest(&slug).await?;
    Ok(Json(manifest))
}
