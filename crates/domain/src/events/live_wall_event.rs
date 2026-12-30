use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::entities::VenueTheme;

/// Zero-copy broadcast event emitted to Live Wedding Wall SSE/WebSocket clients.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum LiveWallEvent {
    SessionPublished {
        session_id: Uuid,
        short_code: String,
        guest_name: Option<String>,
        thumb_url: String,
        voice_note_url: Option<String>,
        aspect_ratio: f32,
        guest_wish_text: Option<String>,
        signature_svg_path: Option<String>,
        #[serde(with = "time::serde::rfc3339")]
        captured_at: OffsetDateTime,
    },
    ModerationRevoked {
        session_id: Uuid,
    },
    ThemeChanged {
        active_theme: VenueTheme,
    },
    Heartbeat {
        #[serde(with = "time::serde::rfc3339")]
        server_time: OffsetDateTime,
    },
}

impl LiveWallEvent {
    pub fn event_name(&self) -> &'static str {
        match self {
            Self::SessionPublished { .. } => "session_published",
            Self::ModerationRevoked { .. } => "moderation_revoked",
            Self::ThemeChanged { .. } => "theme_changed",
            Self::Heartbeat { .. } => "heartbeat",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveWallEnvelope {
    pub event_id: u64,
    pub event_slug: String,
    pub payload: LiveWallEvent,
}
