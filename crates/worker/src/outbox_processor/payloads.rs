use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendEmailPayload {
    pub delivery_request_id: Uuid,
    pub session_id: Uuid,
    pub short_code: String,
    pub recipient_email: String,
    pub share_url: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TelegramAlertPayload {
    pub severity: String,
    pub title: String,
    pub body: String,
    pub kiosk_device_id: Option<String>,
}

fn default_resource_type() -> String {
    "image".to_owned()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudinaryDeletePayload {
    pub public_id: String,
    #[serde(default = "default_resource_type")]
    pub resource_type: String,
}
