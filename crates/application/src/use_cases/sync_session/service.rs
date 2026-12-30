use std::sync::Arc;

use domain::entities::{
    AssetKind, GuestWish, MediaAsset, ModerationStatus, PhotoSession, SessionStatus,
};
use domain::errors::DomainError;
use domain::events::LiveWallEvent;
use domain::ports::{
    CachePort, EventBusPort, EventRepository, MediaStoragePort, SessionRepository,
    TemplateRepository,
};
use domain::value_objects::{AccessToken, SanitizedSvgPath, ShortCode};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::dto::{SyncSessionCommand, SyncSessionResponse};

pub struct SyncSessionUseCase {
    pub event_repo: Arc<dyn EventRepository>,
    pub session_repo: Arc<dyn SessionRepository>,
    pub template_repo: Arc<dyn TemplateRepository>,
    pub media_storage: Arc<dyn MediaStoragePort>,
    pub cache: Arc<dyn CachePort>,
    pub event_bus: Arc<dyn EventBusPort>,
    pub public_base_url: String,
}

impl SyncSessionUseCase {
    pub async fn execute(
        &self,
        cmd: SyncSessionCommand,
    ) -> Result<SyncSessionResponse, DomainError> {
        let short_code = ShortCode::parse(&cmd.short_code)?;
        let sanitized_svg = match cmd.signature_svg_path.as_deref() {
            Some(raw) if !raw.trim().is_empty() => Some(SanitizedSvgPath::parse(raw)?),
            _ => None,
        };
        let sanitized_wish = cmd
            .guest_wish_text
            .as_deref()
            .and_then(|text| GuestWish::sanitize_text(text, 280));
        let sanitized_guest_name = cmd
            .guest_name
            .as_deref()
            .and_then(|name| GuestWish::sanitize_text(name, 120));

        let event = self
            .event_repo
            .find_by_slug(&cmd.event_slug)
            .await?
            .ok_or_else(|| DomainError::EventNotFound(cmd.event_slug.clone()))?;

        let now = OffsetDateTime::now_utc();
        let access_token = AccessToken::generate();
        let has_assets = !cmd.assets.is_empty();
        let status = if has_assets {
            SessionStatus::Ready
        } else {
            SessionStatus::PendingUpload
        };

        let session = PhotoSession {
            id: cmd.id,
            event_id: event.id,
            kiosk_device_id: cmd.kiosk_device_id,
            short_code: short_code.clone(),
            access_token,
            guest_name: sanitized_guest_name,
            capture_mode: cmd.capture_mode,
            template_id: cmd.template_id.clone(),
            filter_id: cmd.filter_id,
            status,
            moderation_status: if cmd.allow_live_wall {
                ModerationStatus::Approved
            } else {
                ModerationStatus::HiddenByGuest
            },
            allow_live_wall: cmd.allow_live_wall,
            print_copies_requested: cmd.print_copies_requested,
            print_status: cmd.print_status,
            guest_wish_text: sanitized_wish,
            signature_svg_path: sanitized_svg,
            captured_at: cmd.captured_at,
            synced_at: now,
            download_count: 0,
        };

        let assets: Vec<MediaAsset> = cmd
            .assets
            .into_iter()
            .map(|a| MediaAsset {
                id: Uuid::now_v7(),
                session_id: cmd.id,
                resource_type: a.kind.resource_type().to_owned(),
                kind: a.kind,
                cloudinary_public_id: a.cloudinary_public_id,
                cloudinary_asset_id: a.cloudinary_asset_id,
                secure_url: a.secure_url,
                format: a.format,
                width: a.width,
                height: a.height,
                byte_size: a.byte_size,
                checksum_sha256: a.checksum_sha256,
                uploaded_at: now,
            })
            .collect();

        let saved = self
            .session_repo
            .upsert_session_with_assets(&session, &assets)
            .await?;

        if let Some(tpl_id) = cmd.template_id.as_deref() {
            let _ = self.template_repo.increment_usage(tpl_id).await;
        }

        // Purge stale gallery cache so guest QR scan gets latest READY state.
        self.cache
            .invalidate(&format!("gallery:{}", saved.session.short_code))
            .await;

        let mut live_wall_broadcasted = false;
        if saved.session.is_visible_on_live_wall() && event.live_wall_enabled {
            let primary_asset = saved
                .assets
                .iter()
                .find(|a| a.kind == AssetKind::CompositeSocialWebp)
                .or_else(|| {
                    saved
                        .assets
                        .iter()
                        .find(|a| a.kind != AssetKind::VoiceNoteAudio)
                });
            let voice_note_url = saved
                .assets
                .iter()
                .find(|a| a.kind == AssetKind::VoiceNoteAudio)
                .map(|vn| self.media_storage.build_wall_thumbnail_url(&vn.secure_url));

            if let Some(asset) = primary_asset {
                let aspect_ratio = if asset.height > 0 {
                    asset.width as f32 / asset.height as f32
                } else {
                    0.667
                };
                self.event_bus.publish(
                    &event.slug,
                    LiveWallEvent::SessionPublished {
                        session_id: saved.session.id,
                        short_code: saved.session.short_code.to_string(),
                        guest_name: saved.session.guest_name.clone(),
                        thumb_url: self
                            .media_storage
                            .build_wall_thumbnail_url(&asset.secure_url),
                        voice_note_url,
                        aspect_ratio,
                        guest_wish_text: saved.session.guest_wish_text.clone(),
                        signature_svg_path: saved
                            .session
                            .signature_svg_path
                            .as_ref()
                            .map(|p| p.as_str().to_owned()),
                        captured_at: saved.session.captured_at,
                    },
                );
                live_wall_broadcasted = true;
            }
        }

        let public_share_url = format!(
            "{}/p/{}?t={}",
            self.public_base_url.trim_end_matches('/'),
            saved.session.short_code,
            saved.session.access_token
        );

        Ok(SyncSessionResponse {
            session_id: saved.session.id,
            short_code: saved.session.short_code.to_string(),
            status: saved.session.status,
            public_share_url,
            live_wall_broadcasted,
            synced_at: saved.session.synced_at,
        })
    }
}
