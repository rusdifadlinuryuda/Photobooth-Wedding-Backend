use application::dto::{SyncSessionCommand, SyncSessionResponse};
use axum::Json;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use domain::entities::AssetKind;
use domain::errors::DomainError;
use domain::ports::{build_guest_object_key, normalize_media_extension, slugify_guest_name};
use domain::value_objects::ShortCode;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::{ApiError, ProblemDetails};
use crate::extractors::ValidatedJson;
use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestMediaUploadQuery {
    pub event_slug: Option<String>,
    pub short_code: String,
    pub guest_name: Option<String>,
    pub kind: AssetKind,
    pub format: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GuestMediaUploadResponse {
    pub kind: AssetKind,
    pub object_key: String,
    pub secure_url: String,
    pub preview_url: String,
    pub download_url: String,
    pub format: String,
    pub byte_size: i32,
}

fn resolve_content_type(headers: &HeaderMap, kind: AssetKind, ext: &str) -> String {
    if let Some(raw) = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        let clean = raw.split(';').next().unwrap_or("").trim();
        if !clean.is_empty() && clean != "application/octet-stream" {
            return clean.to_owned();
        }
    }

    match (kind, ext) {
        (_, "webp") => "image/webp",
        (_, "jpg") | (_, "jpeg") => "image/jpeg",
        (_, "png") => "image/png",
        (_, "gif") => "image/gif",
        (_, "mp4") => "video/mp4",
        (AssetKind::VoiceNoteAudio, "webm") => "audio/webm",
        (AssetKind::VoiceNoteAudio, "m4a") => "audio/mp4",
        (AssetKind::VoiceNoteAudio, "ogg") => "audio/ogg",
        (AssetKind::VoiceNoteAudio, "mp3") => "audio/mpeg",
        (AssetKind::VoiceNoteAudio, "wav") => "audio/wav",
        (_, "webm") => "video/webm",
        _ => "application/octet-stream",
    }
    .to_owned()
}

/// Uploads guest photo or voice note directly into Neon Object Storage under the guest's name folder.
#[utoipa::path(
    post,
    path = "/v1/guest/media/upload",
    tag = "Guest Upload",
    params(
        ("eventSlug" = Option<String>, Query, description = "Wedding event slug"),
        ("shortCode" = String, Query, description = "Human-readable session code"),
        ("guestName" = Option<String>, Query, description = "Guest display name"),
        ("kind" = AssetKind, Query, description = "Asset kind (photo or VOICE_NOTE_AUDIO)"),
        ("format" = Option<String>, Query, description = "Optional extension (jpg, webp, webm, m4a, ogg)")
    ),
    request_body(content = Vec<u8>, content_type = "application/octet-stream", description = "Raw image or audio binary bytes"),
    responses(
        (status = 201, description = "Uploaded to Neon Object Storage", body = GuestMediaUploadResponse),
        (status = 422, description = "Invalid short code or payload", body = ProblemDetails),
        (status = 429, description = "File size limit exceeded", body = ProblemDetails)
    )
)]
pub async fn upload_guest_media(
    State(state): State<AppState>,
    Query(query): Query<GuestMediaUploadQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<GuestMediaUploadResponse>), ApiError> {
    let short_code = ShortCode::parse(&query.short_code)?;
    let byte_len = body.len() as i64;
    if byte_len == 0 {
        return Err(ApiError::from(DomainError::ValidationError(
            "Uploaded media body cannot be empty".to_owned(),
        )));
    }
    let max_bytes = query.kind.max_allowed_bytes();
    if byte_len > max_bytes {
        return Err(ApiError::from(DomainError::QuotaExceeded(format!(
            "Asset size {byte_len} exceeds limit {max_bytes} bytes"
        ))));
    }

    let event_slug = query
        .event_slug
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&state.config.default_event_slug);

    let ext = normalize_media_extension(query.kind, query.format.as_deref());
    let (_, object_key) = build_guest_object_key(
        event_slug,
        short_code.as_str(),
        query.guest_name.as_deref(),
        query.kind,
        Some(ext),
    );
    let content_type = resolve_content_type(&headers, query.kind, ext);

    let secure_url = state
        .media_storage
        .put_object(&object_key, body.to_vec(), &content_type)
        .await?;

    let guest_slug = query
        .guest_name
        .as_deref()
        .map(slugify_guest_name)
        .unwrap_or_default();
    let filename = if !guest_slug.is_empty() {
        format!("Rusdi-Risa-{guest_slug}-{short_code}.{ext}")
    } else {
        format!("Rusdi-Risa-{short_code}.{ext}")
    };

    let preview_url = state.media_storage.build_wall_thumbnail_url(&secure_url);
    let download_url = state
        .media_storage
        .build_attachment_download_url(&secure_url, &filename);

    Ok((
        StatusCode::CREATED,
        Json(GuestMediaUploadResponse {
            kind: query.kind,
            object_key,
            secure_url,
            preview_url,
            download_url,
            format: ext.to_owned(),
            byte_size: byte_len as i32,
        }),
    ))
}

/// Commits a guest photobooth session + linked photo & voice note assets into NeonDB.
#[utoipa::path(
    post,
    path = "/v1/guest/sessions/sync",
    tag = "Guest Upload",
    request_body = SyncSessionCommand,
    responses(
        (status = 200, description = "Guest session synced", body = SyncSessionResponse),
        (status = 422, description = "Validation error", body = ProblemDetails)
    )
)]
pub async fn sync_guest_session(
    State(state): State<AppState>,
    ValidatedJson(payload): ValidatedJson<SyncSessionCommand>,
) -> Result<Json<SyncSessionResponse>, ApiError> {
    let response = state.sync_session.execute(payload).await?;
    Ok(Json(response))
}
