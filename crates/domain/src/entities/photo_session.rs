use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::value_objects::{AccessToken, SanitizedSvgPath, ShortCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CaptureMode {
    #[serde(rename = "strip_2x6")]
    Strip2x6,
    #[serde(rename = "postcard_4r")]
    Postcard4r,
    BoomerangGif,
    VideoGreeting,
}

impl CaptureMode {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::Strip2x6 => "strip_2x6",
            Self::Postcard4r => "postcard_4r",
            Self::BoomerangGif => "boomerang_gif",
            Self::VideoGreeting => "video_greeting",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SessionStatus {
    PendingUpload,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ModerationStatus {
    Approved,
    HiddenByGuest,
    HiddenByAdmin,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PhotoSession {
    pub id: Uuid,
    pub event_id: Uuid,
    pub kiosk_device_id: String,
    pub short_code: ShortCode,
    #[serde(skip_serializing)]
    pub access_token: AccessToken,
    pub guest_name: Option<String>,
    pub capture_mode: CaptureMode,
    pub template_id: Option<String>,
    pub filter_id: String,
    pub status: SessionStatus,
    pub moderation_status: ModerationStatus,
    pub allow_live_wall: bool,
    pub print_copies_requested: i16,
    pub print_status: String,
    pub guest_wish_text: Option<String>,
    pub signature_svg_path: Option<SanitizedSvgPath>,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub synced_at: OffsetDateTime,
    pub download_count: i32,
}

impl PhotoSession {
    /// Returns true only when ready, guest opted in, and approved by moderation.
    pub fn is_visible_on_live_wall(&self) -> bool {
        self.status == SessionStatus::Ready
            && self.allow_live_wall
            && self.moderation_status == ModerationStatus::Approved
    }
}
