use domain::entities::{ModerationStatus, VenueTheme};
use garde::Validate;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PinLoginCommand {
    #[garde(length(min = 2, max = 64))]
    pub event_slug: String,
    #[garde(length(min = 4, max = 8))]
    pub pin: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PinLoginResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in_secs: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ModerateSessionCommand {
    pub event_slug: String,
    pub status: ModerationStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEventSettingsCommand {
    #[garde(skip)]
    pub active_theme: Option<VenueTheme>,
    #[garde(range(min = 1, max = 10))]
    pub max_print_copies: Option<i16>,
    #[garde(skip)]
    pub live_wall_enabled: Option<bool>,
    #[garde(skip)]
    pub config_json: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportManifestItem {
    pub session_id: Uuid,
    pub short_code: String,
    pub guest_wish_text: Option<String>,
    pub asset_urls: Vec<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub captured_at: OffsetDateTime,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExportManifestResponse {
    pub event_slug: String,
    pub couple_names: String,
    #[serde(with = "time::serde::rfc3339")]
    pub generated_at: OffsetDateTime,
    pub total_sessions: usize,
    pub items: Vec<ExportManifestItem>,
}
