use application::dto::EventConfigResponse;
use axum::Json;
use axum::extract::{Path, State};
use domain::entities::TemplatePreset;

use crate::error::{ApiError, ProblemDetails};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/v1/events/{slug}/config",
    tag = "Events",
    params(("slug" = String, Path, description = "Event slug")),
    responses(
        (status = 200, description = "Cached event config & active templates", body = EventConfigResponse),
        (status = 404, description = "Event not found", body = ProblemDetails)
    )
)]
pub async fn get_event_config(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<EventConfigResponse>, ApiError> {
    let config = state.get_guest_gallery.get_event_config(&slug).await?;
    Ok(Json(config))
}

#[utoipa::path(
    get,
    path = "/v1/events/{slug}/templates",
    tag = "Events",
    params(("slug" = String, Path, description = "Event slug")),
    responses(
        (status = 200, description = "Active photobooth templates", body = Vec<TemplatePreset>),
        (status = 404, description = "Event not found", body = ProblemDetails)
    )
)]
pub async fn list_event_templates(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<Vec<TemplatePreset>>, ApiError> {
    let config = state.get_guest_gallery.get_event_config(&slug).await?;
    Ok(Json(config.templates))
}
