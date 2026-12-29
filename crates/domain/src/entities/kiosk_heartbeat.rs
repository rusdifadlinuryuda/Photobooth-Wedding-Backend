use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PrinterHealthStatus {
    Ready,
    Printing,
    PaperLow,
    PaperEmpty,
    Offline,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct KioskHeartbeat {
    pub kiosk_device_id: String,
    pub event_id: Uuid,
    pub printer_status: PrinterHealthStatus,
    pub paper_remaining: i32,
    pub camera_connected: bool,
    pub pending_sync_count: i32,
    pub avg_fps: f32,
    pub storage_used_pct: f32,
    #[serde(with = "time::serde::rfc3339")]
    pub last_seen_at: OffsetDateTime,
}

impl KioskHeartbeat {
    pub fn needs_paper_alert(&self, threshold: i32) -> bool {
        self.paper_remaining <= threshold
            || matches!(
                self.printer_status,
                PrinterHealthStatus::PaperLow | PrinterHealthStatus::PaperEmpty
            )
    }

    pub fn needs_sync_alert(&self, threshold: i32) -> bool {
        self.pending_sync_count >= threshold
    }
}
