use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use domain::entities::AssetKind;
use domain::errors::DomainError;
use serde::Deserialize;

use crate::error::ApiError;
use crate::state::AppState;
use crate::templates::{GuestGalleryPendingTemplate, GuestGalleryTemplate};

#[derive(Debug, Default, Deserialize)]
pub struct GalleryQuery {
    pub t: Option<String>,
}

fn privacy_headers(cache_control: &'static str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(cache_control),
    );
    headers
}

#[utoipa::path(
    get,
    path = "/p/{short_code}",
    tag = "Guest Gallery",
    params(
        ("short_code" = String, Path, description = "Human-readable session code (e.g. RR-482A)"),
        ("t" = Option<String>, Query, description = "Optional anti-enumeration access token")
    ),
    responses(
        (status = 200, description = "Askama SSR Ivory Atelier guest gallery HTML (< 8 KB)", content_type = "text/html"),
        (status = 202, description = "Pending sync HTML with auto-refresh", content_type = "text/html"),
        (status = 404, description = "Session not found")
    )
)]
pub async fn guest_gallery_ssr(
    State(state): State<AppState>,
    Path(short_code): Path<String>,
    Query(query): Query<GalleryQuery>,
) -> Result<Response, ApiError> {
    match state
        .get_guest_gallery
        .get_gallery(&short_code, query.t.as_deref())
        .await
    {
        Ok(view) => {
            let primary = view
                .assets
                .iter()
                .find(|a| a.kind == AssetKind::CompositeSocialWebp)
                .or_else(|| view.assets.iter().find(|a| a.kind != AssetKind::VoiceNoteAudio));

            let (primary_image_url, primary_download_url) = primary
                .map(|a| (a.secure_url.clone(), a.download_url.clone()))
                .unwrap_or_default();

            let tpl = GuestGalleryTemplate {
                couple_names: view.couple_names,
                hashtag: view.hashtag,
                short_code: view.short_code,
                guest_name: view.guest_name,
                voice_note_url: view.voice_note_url,
                primary_image_url,
                primary_download_url,
                whatsapp_share_url: view.whatsapp_share_url,
                guest_wish_text: view.guest_wish_text,
                signature_svg_path: view.signature_svg_path,
            };

            let html = tpl
                .render()
                .map_err(|e| ApiError::from(DomainError::RepositoryError(e.to_string())))?;
            Ok((
                StatusCode::OK,
                privacy_headers("private, max-age=60"),
                Html(html),
            )
                .into_response())
        }
        Err(DomainError::SessionNotReady(code)) => {
            let tpl = GuestGalleryPendingTemplate {
                couple_names: state.config.default_couple_names.clone(),
                hashtag: state.config.default_hashtag.clone(),
                short_code: code,
            };
            let html = tpl
                .render()
                .map_err(|e| ApiError::from(DomainError::RepositoryError(e.to_string())))?;
            Ok((
                StatusCode::ACCEPTED,
                privacy_headers("no-store"),
                Html(html),
            )
                .into_response())
        }
        Err(err) => Err(ApiError::from(err)),
    }
}
