use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum VenueTheme {
    IvoryAtelier,
    BallroomNocturne,
}

impl VenueTheme {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::IvoryAtelier => "ivory-atelier",
            Self::BallroomNocturne => "ballroom-nocturne",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WeddingEvent {
    pub id: Uuid,
    pub slug: String,
    pub couple_names: String,
    pub event_date: Date,
    pub venue_name: String,
    pub hashtag: String,
    pub active_theme: VenueTheme,
    pub max_print_copies: i16,
    pub live_wall_enabled: bool,
    #[serde(skip_serializing)]
    pub admin_pin_hash: String,
    #[serde(skip_serializing)]
    pub kiosk_secret_hash: String,
    pub retention_days: i16,
    pub config_json: serde_json::Value,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EventSettingsPatch {
    pub active_theme: Option<VenueTheme>,
    pub max_print_copies: Option<i16>,
    pub live_wall_enabled: Option<bool>,
    pub config_json: Option<serde_json::Value>,
}
