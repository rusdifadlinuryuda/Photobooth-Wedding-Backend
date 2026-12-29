use domain::entities::PrinterHealthStatus;
use garde::Validate;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, Validate, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KioskHeartbeatCommand {
    #[garde(length(min = 2, max = 64))]
    pub event_slug: String,
    #[garde(length(min = 2, max = 64))]
    pub kiosk_device_id: String,
    #[garde(skip)]
    pub printer_status: PrinterHealthStatus,
    #[garde(range(min = 0, max = 5_000))]
    pub paper_remaining: i32,
    #[garde(skip)]
    pub camera_connected: bool,
    #[garde(range(min = 0, max = 10_000))]
    pub pending_sync_count: i32,
    #[garde(skip)]
    pub avg_fps: f32,
    #[garde(range(min = 0.0, max = 100.0))]
    pub storage_used_pct: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HeartbeatAckResponse {
    pub ok: bool,
    pub alerts_triggered: usize,
}
