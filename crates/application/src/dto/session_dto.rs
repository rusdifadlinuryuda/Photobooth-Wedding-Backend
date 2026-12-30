use domain::entities::{AssetKind, CaptureMode, SessionStatus};
use garde::Validate;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncAssetInput {
    #[garde(skip)]
    pub kind: AssetKind,
    #[garde(length(min = 3, max = 255))]
    pub cloudinary_public_id: String,
    #[garde(skip)]
    pub cloudinary_asset_id: Option<String>,
    #[garde(url)]
    pub secure_url: String,
    #[garde(length(min = 2, max = 16))]
    pub format: String,
    #[garde(range(min = 0, max = 10_000))]
    pub width: i32,
    #[garde(range(min = 0, max = 10_000))]
    pub height: i32,
    #[garde(range(min = 1, max = 30_000_000))]
    pub byte_size: i32,
    #[garde(skip)]
    pub checksum_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncSessionCommand {
    #[garde(skip)]
    pub id: Uuid,
    #[garde(length(min = 2, max = 64))]
    pub event_slug: String,
    #[garde(length(min = 2, max = 64))]
    pub kiosk_device_id: String,
    #[garde(length(min = 4, max = 12))]
    pub short_code: String,
    #[garde(length(max = 120))]
    #[serde(default)]
    pub guest_name: Option<String>,
    #[garde(skip)]
    pub capture_mode: CaptureMode,
    #[garde(skip)]
    pub template_id: Option<String>,
    #[garde(length(min = 1, max = 48))]
    pub filter_id: String,
    #[garde(skip)]
    pub allow_live_wall: bool,
    #[garde(range(min = 0, max = 10))]
    pub print_copies_requested: i16,
    #[garde(length(min = 1, max = 24))]
    pub print_status: String,
    #[garde(length(max = 280))]
    pub guest_wish_text: Option<String>,
    #[garde(skip)]
    pub signature_svg_path: Option<String>,
    #[garde(skip)]
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
    #[garde(dive)]
    pub assets: Vec<SyncAssetInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SyncSessionResponse {
    pub session_id: Uuid,
    pub short_code: String,
    pub status: SessionStatus,
    pub public_share_url: String,
    pub live_wall_broadcasted: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub synced_at: OffsetDateTime,
}
