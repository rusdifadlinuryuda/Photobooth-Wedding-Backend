use domain::entities::{AssetKind, CaptureMode, TemplatePreset, VenueTheme};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GuestAssetLink {
    pub kind: AssetKind,
    pub secure_url: String,
    pub wall_thumb_url: String,
    pub download_url: String,
    pub format: String,
    pub width: i32,
    pub height: i32,
    pub byte_size: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GuestGalleryView {
    pub session_id: Uuid,
    pub short_code: String,
    pub guest_name: Option<String>,
    pub voice_note_url: Option<String>,
    pub couple_names: String,
    pub hashtag: String,
    pub capture_mode: CaptureMode,
    pub guest_wish_text: Option<String>,
    pub signature_svg_path: Option<String>,
    pub public_share_url: String,
    pub whatsapp_share_url: String,
    pub assets: Vec<GuestAssetLink>,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EventConfigResponse {
    pub id: Uuid,
    pub slug: String,
    pub couple_names: String,
    pub event_date: Date,
    pub venue_name: String,
    pub hashtag: String,
    pub active_theme: VenueTheme,
    pub max_print_copies: i16,
    pub live_wall_enabled: bool,
    pub config_json: serde_json::Value,
    pub templates: Vec<TemplatePreset>,
}
