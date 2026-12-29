use async_trait::async_trait;
use domain::entities::{EventSettingsPatch, KioskHeartbeat, WeddingEvent};
use domain::errors::DomainError;
use domain::ports::EventRepository;
use sqlx::PgPool;

use crate::postgres::mappers::{WeddingEventRow, map_sqlx_err, printer_status_to_str};

pub struct PgEventRepository {
    pool: PgPool,
}

impl PgEventRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl EventRepository for PgEventRepository {
    async fn find_by_slug(&self, slug: &str) -> Result<Option<WeddingEvent>, DomainError> {
        let row = sqlx::query_as::<_, WeddingEventRow>(
            "SELECT id, slug, couple_names, event_date, venue_name, hashtag, active_theme, \
                    max_print_copies, live_wall_enabled, admin_pin_hash, kiosk_secret_hash, \
                    retention_days, config_json, created_at, updated_at \
             FROM wedding_events WHERE slug = $1",
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        row.map(TryInto::try_into).transpose()
    }

    async fn update_settings(
        &self,
        slug: &str,
        patch: &EventSettingsPatch,
    ) -> Result<WeddingEvent, DomainError> {
        let theme = patch.active_theme.map(|t| t.as_str());
        let row = sqlx::query_as::<_, WeddingEventRow>(
            "UPDATE wedding_events \
             SET active_theme = COALESCE($2, active_theme), \
                 max_print_copies = COALESCE($3, max_print_copies), \
                 live_wall_enabled = COALESCE($4, live_wall_enabled), \
                 config_json = COALESCE($5, config_json) \
             WHERE slug = $1 \
             RETURNING id, slug, couple_names, event_date, venue_name, hashtag, active_theme, \
                       max_print_copies, live_wall_enabled, admin_pin_hash, kiosk_secret_hash, \
                       retention_days, config_json, created_at, updated_at",
        )
        .bind(slug)
        .bind(theme)
        .bind(patch.max_print_copies)
        .bind(patch.live_wall_enabled)
        .bind(patch.config_json.clone())
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_err)?
        .ok_or_else(|| DomainError::EventNotFound(slug.to_owned()))?;

        row.try_into()
    }

    async fn upsert_heartbeat(&self, heartbeat: &KioskHeartbeat) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO kiosk_heartbeats \
                (kiosk_device_id, event_id, printer_status, paper_remaining, camera_connected, \
                 pending_sync_count, avg_fps, storage_used_pct, last_seen_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
             ON CONFLICT (kiosk_device_id) DO UPDATE SET \
                 event_id = EXCLUDED.event_id, \
                 printer_status = EXCLUDED.printer_status, \
                 paper_remaining = EXCLUDED.paper_remaining, \
                 camera_connected = EXCLUDED.camera_connected, \
                 pending_sync_count = EXCLUDED.pending_sync_count, \
                 avg_fps = EXCLUDED.avg_fps, \
                 storage_used_pct = EXCLUDED.storage_used_pct, \
                 last_seen_at = EXCLUDED.last_seen_at",
        )
        .bind(&heartbeat.kiosk_device_id)
        .bind(heartbeat.event_id)
        .bind(printer_status_to_str(heartbeat.printer_status))
        .bind(heartbeat.paper_remaining)
        .bind(heartbeat.camera_connected)
        .bind(heartbeat.pending_sync_count)
        .bind(heartbeat.avg_fps)
        .bind(heartbeat.storage_used_pct)
        .bind(heartbeat.last_seen_at)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        Ok(())
    }
}
