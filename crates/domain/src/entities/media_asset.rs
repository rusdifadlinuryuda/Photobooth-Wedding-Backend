use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
pub enum AssetKind {
    #[serde(rename = "COMPOSITE_SOCIAL_WEBP")]
    CompositeSocialWebp,
    #[serde(rename = "COMPOSITE_PRINT_300DPI")]
    CompositePrint300Dpi,
    #[serde(rename = "BOOMERANG_GIF")]
    BoomerangGif,
    #[serde(rename = "VIDEO_GREETING")]
    VideoGreeting,
    #[serde(rename = "VOICE_NOTE_AUDIO")]
    VoiceNoteAudio,
}

impl AssetKind {
    pub fn cloudinary_suffix(&self) -> &'static str {
        match self {
            Self::CompositeSocialWebp => "social",
            Self::CompositePrint300Dpi => "print",
            Self::BoomerangGif => "boomerang",
            Self::VideoGreeting => "greeting",
            Self::VoiceNoteAudio => "voice-note",
        }
    }

    pub fn resource_type(&self) -> &'static str {
        match self {
            Self::VideoGreeting => "video",
            Self::VoiceNoteAudio => "audio",
            _ => "image",
        }
    }

    pub fn default_extension(&self) -> &'static str {
        match self {
            Self::CompositeSocialWebp => "webp",
            Self::CompositePrint300Dpi => "jpg",
            Self::BoomerangGif => "gif",
            Self::VideoGreeting => "mp4",
            Self::VoiceNoteAudio => "webm",
        }
    }

    pub fn max_allowed_bytes(&self) -> i64 {
        match self {
            Self::VideoGreeting => 25 * 1024 * 1024,
            Self::VoiceNoteAudio => 12 * 1024 * 1024,
            _ => 10 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MediaAsset {
    pub id: Uuid,
    pub session_id: Uuid,
    pub kind: AssetKind,
    pub cloudinary_public_id: String,
    pub cloudinary_asset_id: Option<String>,
    pub secure_url: String,
    pub resource_type: String,
    pub format: String,
    pub width: i32,
    pub height: i32,
    pub byte_size: i32,
    pub checksum_sha256: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub uploaded_at: OffsetDateTime,
}
