use std::sync::Arc;

use domain::entities::{KioskHeartbeat, OutboxJobType};
use domain::errors::DomainError;
use domain::ports::{EventRepository, OutboxRepository};
use serde_json::json;
use time::OffsetDateTime;
use tokio::sync::Notify;

use crate::dto::{HeartbeatAckResponse, KioskHeartbeatCommand};

pub const PAPER_ALERT_THRESHOLD: i32 = 20;
pub const SYNC_QUEUE_ALERT_THRESHOLD: i32 = 15;

pub struct HeartbeatService {
    pub event_repo: Arc<dyn EventRepository>,
    pub outbox_repo: Arc<dyn OutboxRepository>,
    pub outbox_notify: Arc<Notify>,
}

impl HeartbeatService {
    pub async fn execute(
        &self,
        cmd: KioskHeartbeatCommand,
    ) -> Result<HeartbeatAckResponse, DomainError> {
        let event = self
            .event_repo
            .find_by_slug(&cmd.event_slug)
            .await?
            .ok_or_else(|| DomainError::EventNotFound(cmd.event_slug.clone()))?;

        let hb = KioskHeartbeat {
            kiosk_device_id: cmd.kiosk_device_id.clone(),
            event_id: event.id,
            printer_status: cmd.printer_status,
            paper_remaining: cmd.paper_remaining,
            camera_connected: cmd.camera_connected,
            pending_sync_count: cmd.pending_sync_count,
            avg_fps: cmd.avg_fps,
            storage_used_pct: cmd.storage_used_pct,
            last_seen_at: OffsetDateTime::now_utc(),
        };

        self.event_repo.upsert_heartbeat(&hb).await?;

        let mut alerts_triggered = 0usize;

        if hb.needs_paper_alert(PAPER_ALERT_THRESHOLD) {
            self.outbox_repo
                .enqueue(
                    OutboxJobType::TelegramAlert,
                    json!({
                        "severity": "WARNING",
                        "title": "Kertas Printer Menipis",
                        "body": format!(
                            "Kiosk {} menyisakan {} lembar kertas 4R. Siapkan roll baru.",
                            hb.kiosk_device_id, hb.paper_remaining
                        ),
                        "kioskDeviceId": hb.kiosk_device_id,
                    }),
                )
                .await?;
            alerts_triggered += 1;
        }

        if !hb.camera_connected {
            self.outbox_repo
                .enqueue(
                    OutboxJobType::TelegramAlert,
                    json!({
                        "severity": "CRITICAL",
                        "title": "Kamera Kiosk Terputus",
                        "body": format!("Kiosk {} melaporkan kamera tidak terhubung.", hb.kiosk_device_id),
                        "kioskDeviceId": hb.kiosk_device_id,
                    }),
                )
                .await?;
            alerts_triggered += 1;
        }

        if hb.needs_sync_alert(SYNC_QUEUE_ALERT_THRESHOLD) {
            self.outbox_repo
                .enqueue(
                    OutboxJobType::TelegramAlert,
                    json!({
                        "severity": "WARNING",
                        "title": "Antrean Sync Offline Menumpuk",
                        "body": format!(
                            "Kiosk {} memiliki {} sesi belum tersinkron.",
                            hb.kiosk_device_id, hb.pending_sync_count
                        ),
                        "kioskDeviceId": hb.kiosk_device_id,
                    }),
                )
                .await?;
            alerts_triggered += 1;
        }

        if alerts_triggered > 0 {
            self.outbox_notify.notify_one();
        }

        Ok(HeartbeatAckResponse {
            ok: true,
            alerts_triggered,
        })
    }
}
