use domain::entities::{MediaAsset, PhotoSession};
use domain::errors::DomainError;
use domain::value_objects::{AccessToken, SanitizedSvgPath, ShortCode};
use time::OffsetDateTime;
use uuid::Uuid;

use super::enums::{
    parse_asset_kind, parse_capture_mode, parse_moderation_status, parse_session_status,
};

#[derive(Debug, sqlx::FromRow)]
pub struct PhotoSessionRow {
    pub id: Uuid,
    pub event_id: Uuid,
    pub kiosk_device_id: String,
    pub short_code: String,
    pub access_token: String,
    pub guest_name: Option<String>,
    pub capture_mode: String,
    pub template_id: Option<String>,
    pub filter_id: String,
    pub status: String,
    pub moderation_status: String,
    pub allow_live_wall: bool,
    pub print_copies_requested: i16,
    pub print_status: String,
    pub guest_wish_text: Option<String>,
    pub signature_svg_path: Option<String>,
    pub captured_at: OffsetDateTime,
    pub synced_at: OffsetDateTime,
    pub download_count: i32,
}

impl TryFrom<PhotoSessionRow> for PhotoSession {
    type Error = DomainError;
    fn try_from(r: PhotoSessionRow) -> Result<Self, Self::Error> {
        let signature_svg_path = r
            .signature_svg_path
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(SanitizedSvgPath::parse)
            .transpose()?;
        Ok(Self {
            id: r.id,
            event_id: r.event_id,
            kiosk_device_id: r.kiosk_device_id,
            short_code: ShortCode::parse(&r.short_code)?,
            access_token: AccessToken::parse(&r.access_token)?,
            guest_name: r.guest_name,
            capture_mode: parse_capture_mode(&r.capture_mode)?,
            template_id: r.template_id,
            filter_id: r.filter_id,
            status: parse_session_status(&r.status)?,
            moderation_status: parse_moderation_status(&r.moderation_status)?,
            allow_live_wall: r.allow_live_wall,
            print_copies_requested: r.print_copies_requested,
            print_status: r.print_status,
            guest_wish_text: r.guest_wish_text,
            signature_svg_path,
            captured_at: r.captured_at,
            synced_at: r.synced_at,
            download_count: r.download_count,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct MediaAssetRow {
    pub id: Uuid,
    pub session_id: Uuid,
    pub kind: String,
    pub cloudinary_public_id: String,
    pub cloudinary_asset_id: Option<String>,
    pub secure_url: String,
    pub resource_type: String,
    pub format: String,
    pub width: i32,
    pub height: i32,
    pub byte_size: i32,
    pub checksum_sha256: Option<String>,
    pub uploaded_at: OffsetDateTime,
}

impl TryFrom<MediaAssetRow> for MediaAsset {
    type Error = DomainError;
    fn try_from(r: MediaAssetRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            session_id: r.session_id,
            kind: parse_asset_kind(&r.kind)?,
            cloudinary_public_id: r.cloudinary_public_id,
            cloudinary_asset_id: r.cloudinary_asset_id,
            secure_url: r.secure_url,
            resource_type: r.resource_type,
            format: r.format,
            width: r.width,
            height: r.height,
            byte_size: r.byte_size,
            checksum_sha256: r.checksum_sha256,
            uploaded_at: r.uploaded_at,
        })
    }
}
