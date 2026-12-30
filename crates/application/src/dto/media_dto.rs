use domain::entities::AssetKind;
use garde::Validate;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SignUploadCommand {
    #[garde(length(min = 2, max = 64))]
    pub event_slug: String,
    #[garde(length(min = 4, max = 12))]
    pub short_code: String,
    #[garde(length(max = 120))]
    #[serde(default)]
    pub guest_name: Option<String>,
    #[garde(skip)]
    pub kind: AssetKind,
    #[garde(skip)]
    pub byte_size: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CloudinaryWebhookPayload {
    pub notification_type: Option<String>,
    pub public_id: Option<String>,
    pub asset_id: Option<String>,
    pub secure_url: Option<String>,
    pub bytes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct WebhookAckResponse {
    pub accepted: bool,
    pub public_id: Option<String>,
}
