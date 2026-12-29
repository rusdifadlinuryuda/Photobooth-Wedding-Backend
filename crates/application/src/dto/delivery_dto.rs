use domain::entities::DeliveryStatus;
use garde::Validate;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DispatchEmailCommand {
    #[garde(length(min = 4, max = 12))]
    pub short_code: String,
    #[garde(email)]
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeliveryQueuedResponse {
    pub request_id: Uuid,
    pub status: DeliveryStatus,
    pub recipient_masked: String,
}
