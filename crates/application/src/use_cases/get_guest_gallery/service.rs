use std::sync::Arc;

use domain::entities::{AssetKind, ModerationStatus, SessionStatus};
use domain::errors::DomainError;
use domain::ports::{
    CachePort, EventRepository, MediaStoragePort, SessionRepository, TemplateRepository,
    slugify_guest_name,
};
use domain::value_objects::{AccessToken, ShortCode};
use subtle::ConstantTimeEq;

use crate::dto::{EventConfigResponse, GuestAssetLink, GuestGalleryView};

pub struct GetGuestGalleryUseCase {
    pub event_repo: Arc<dyn EventRepository>,
    pub template_repo: Arc<dyn TemplateRepository>,
    pub session_repo: Arc<dyn SessionRepository>,
    pub media_storage: Arc<dyn MediaStoragePort>,
    pub cache: Arc<dyn CachePort>,
    pub public_base_url: String,
    pub default_event_slug: String,
}

impl GetGuestGalleryUseCase {
    pub async fn get_gallery(
        &self,
        raw_short_code: &str,
        provided_token: Option<&str>,
    ) -> Result<GuestGalleryView, DomainError> {
        let short_code = ShortCode::parse(raw_short_code)?;
        let cache_key = format!("gallery:{short_code}");

        // Anti-enumeration token is only checked if caller provides one on cached hits;
        // DB miss enforces exact match when a token query param is required.
        if provided_token.is_none()
            && let Some(cached_json) = self.cache.get_string(&cache_key).await
            && let Ok(view) = serde_json::from_str::<GuestGalleryView>(&cached_json)
        {
            return Ok(view);
        }

        let record = self
            .session_repo
            .find_by_short_code(&short_code)
            .await?
            .ok_or_else(|| DomainError::SessionNotFound(short_code.to_string()))?;

        if let Some(tok) = provided_token {
            let parsed = AccessToken::parse(tok)?;
            if !bool::from(
                parsed
                    .as_str()
                    .as_bytes()
                    .ct_eq(record.session.access_token.as_str().as_bytes()),
            ) {
                return Err(DomainError::Unauthorized(
                    "Invalid gallery access token".to_owned(),
                ));
            }
        }

        if record.session.moderation_status == ModerationStatus::HiddenByAdmin {
            return Err(DomainError::SessionNotFound(short_code.to_string()));
        }

        if record.session.status != SessionStatus::Ready || record.assets.is_empty() {
            return Err(DomainError::SessionNotReady(short_code.to_string()));
        }

        let event = self
            .event_repo
            .find_by_slug(&self.default_event_slug)
            .await?;
        let couple_names = event
            .as_ref()
            .map(|e| e.couple_names.clone())
            .unwrap_or_else(|| "Rusdi & Risa".to_owned());
        let hashtag = event
            .as_ref()
            .map(|e| e.hashtag.clone())
            .unwrap_or_else(|| "#RusdiRisaForever".to_owned());

        let public_share_url = format!(
            "{}/p/{}",
            self.public_base_url.trim_end_matches('/'),
            record.session.short_code
        );
        let whatsapp_share_url = format!(
            "https://wa.me/?text=Kenangan%20di%20pernikahan%20{}%20{}",
            url_encode_simple(&couple_names),
            url_encode_simple(&public_share_url)
        );

        let guest_slug = record
            .session
            .guest_name
            .as_deref()
            .map(slugify_guest_name)
            .unwrap_or_default();

        let assets: Vec<GuestAssetLink> = record
            .assets
            .into_iter()
            .map(|a| {
                let filename = if !guest_slug.is_empty() {
                    format!(
                        "Rusdi-Risa-{guest_slug}-{}.{}",
                        record.session.short_code, a.format
                    )
                } else {
                    format!("Rusdi-Risa-{}.{}", record.session.short_code, a.format)
                };
                GuestAssetLink {
                    wall_thumb_url: self.media_storage.build_wall_thumbnail_url(&a.secure_url),
                    download_url: self
                        .media_storage
                        .build_attachment_download_url(&a.secure_url, &filename),
                    kind: a.kind,
                    secure_url: a.secure_url,
                    format: a.format,
                    width: a.width,
                    height: a.height,
                    byte_size: a.byte_size,
                }
            })
            .collect();

        let voice_note_url = assets
            .iter()
            .find(|a| a.kind == AssetKind::VoiceNoteAudio)
            .map(|a| a.wall_thumb_url.clone());

        let view = GuestGalleryView {
            session_id: record.session.id,
            short_code: record.session.short_code.to_string(),
            guest_name: record.session.guest_name,
            voice_note_url,
            couple_names,
            hashtag,
            capture_mode: record.session.capture_mode,
            guest_wish_text: record.session.guest_wish_text,
            signature_svg_path: record
                .session
                .signature_svg_path
                .map(|p| p.as_str().to_owned()),
            public_share_url,
            whatsapp_share_url,
            assets,
            captured_at: record.session.captured_at,
        };

        if let Ok(serialized) = serde_json::to_string(&view) {
            self.cache.set_string(&cache_key, serialized).await;
        }
        let _ = self
            .session_repo
            .increment_download_count(record.session.id)
            .await;

        Ok(view)
    }

    pub async fn get_event_config(&self, slug: &str) -> Result<EventConfigResponse, DomainError> {
        let cache_key = format!("event_config:{slug}");
        if let Some(cached) = self.cache.get_string(&cache_key).await
            && let Ok(cfg) = serde_json::from_str::<EventConfigResponse>(&cached)
        {
            return Ok(cfg);
        }

        let event = self
            .event_repo
            .find_by_slug(slug)
            .await?
            .ok_or_else(|| DomainError::EventNotFound(slug.to_owned()))?;
        let templates = self.template_repo.list_by_event(event.id).await?;

        let response = EventConfigResponse {
            id: event.id,
            slug: event.slug,
            couple_names: event.couple_names,
            event_date: event.event_date,
            venue_name: event.venue_name,
            hashtag: event.hashtag,
            active_theme: event.active_theme,
            max_print_copies: event.max_print_copies,
            live_wall_enabled: event.live_wall_enabled,
            config_json: event.config_json,
            templates,
        };

        if let Ok(serialized) = serde_json::to_string(&response) {
            self.cache.set_string(&cache_key, serialized).await;
        }

        Ok(response)
    }
}

fn url_encode_simple(input: &str) -> String {
    input
        .replace('%', "%25")
        .replace(' ', "%20")
        .replace('&', "%26")
        .replace(':', "%3A")
        .replace('/', "%2F")
}
