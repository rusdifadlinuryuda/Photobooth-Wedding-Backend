use domain::entities::{DeliveryRequest, KioskHeartbeat, OutboxJob, TemplatePreset, WeddingEvent};
use domain::errors::DomainError;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::enums::{
    parse_delivery_channel, parse_delivery_status, parse_outbox_job_status, parse_outbox_job_type,
    parse_printer_status, parse_template_category, parse_venue_theme,
};

#[derive(Debug, sqlx::FromRow)]
pub struct WeddingEventRow {
    pub id: Uuid,
    pub slug: String,
    pub couple_names: String,
    pub event_date: Date,
    pub venue_name: String,
    pub hashtag: String,
    pub active_theme: String,
    pub max_print_copies: i16,
    pub live_wall_enabled: bool,
    pub admin_pin_hash: String,
    pub kiosk_secret_hash: String,
    pub retention_days: i16,
    pub config_json: serde_json::Value,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

impl TryFrom<WeddingEventRow> for WeddingEvent {
    type Error = DomainError;
    fn try_from(r: WeddingEventRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            slug: r.slug,
            couple_names: r.couple_names,
            event_date: r.event_date,
            venue_name: r.venue_name,
            hashtag: r.hashtag,
            active_theme: parse_venue_theme(&r.active_theme)?,
            max_print_copies: r.max_print_copies,
            live_wall_enabled: r.live_wall_enabled,
            admin_pin_hash: r.admin_pin_hash,
            kiosk_secret_hash: r.kiosk_secret_hash,
            retention_days: r.retention_days,
            config_json: r.config_json,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct TemplatePresetRow {
    pub id: String,
    pub event_id: Uuid,
    pub version: String,
    pub name: String,
    pub category: String,
    pub format_type: String,
    pub slot_count: i16,
    pub enabled: bool,
    pub sort_order: i16,
    pub spec_json: serde_json::Value,
    pub usage_count: i32,
    pub updated_at: OffsetDateTime,
}

impl TryFrom<TemplatePresetRow> for TemplatePreset {
    type Error = DomainError;
    fn try_from(r: TemplatePresetRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            event_id: r.event_id,
            version: r.version,
            name: r.name,
            category: parse_template_category(&r.category)?,
            format_type: r.format_type,
            slot_count: r.slot_count,
            enabled: r.enabled,
            sort_order: r.sort_order,
            spec_json: r.spec_json,
            usage_count: r.usage_count,
            updated_at: r.updated_at,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct DeliveryRequestRow {
    pub id: Uuid,
    pub session_id: Uuid,
    pub channel: String,
    pub recipient_masked: String,
    pub recipient_ephemeral: Option<String>,
    pub status: String,
    pub provider_used: Option<String>,
    pub provider_msg_id: Option<String>,
    pub created_at: OffsetDateTime,
    pub sent_at: Option<OffsetDateTime>,
}

impl TryFrom<DeliveryRequestRow> for DeliveryRequest {
    type Error = DomainError;
    fn try_from(r: DeliveryRequestRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            session_id: r.session_id,
            channel: parse_delivery_channel(&r.channel)?,
            recipient_masked: r.recipient_masked,
            recipient_ephemeral: r.recipient_ephemeral,
            status: parse_delivery_status(&r.status)?,
            provider_used: r.provider_used,
            provider_msg_id: r.provider_msg_id,
            created_at: r.created_at,
            sent_at: r.sent_at,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct OutboxJobRow {
    pub id: Uuid,
    pub job_type: String,
    pub payload: serde_json::Value,
    pub status: String,
    pub attempts: i16,
    pub max_attempts: i16,
    pub run_after: OffsetDateTime,
    pub locked_at: Option<OffsetDateTime>,
    pub last_error: Option<String>,
    pub created_at: OffsetDateTime,
}

impl TryFrom<OutboxJobRow> for OutboxJob {
    type Error = DomainError;
    fn try_from(r: OutboxJobRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: r.id,
            job_type: parse_outbox_job_type(&r.job_type)?,
            payload: r.payload,
            status: parse_outbox_job_status(&r.status)?,
            attempts: r.attempts,
            max_attempts: r.max_attempts,
            run_after: r.run_after,
            locked_at: r.locked_at,
            last_error: r.last_error,
            created_at: r.created_at,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct KioskHeartbeatRow {
    pub kiosk_device_id: String,
    pub event_id: Uuid,
    pub printer_status: String,
    pub paper_remaining: i32,
    pub camera_connected: bool,
    pub pending_sync_count: i32,
    pub avg_fps: f32,
    pub storage_used_pct: f32,
    pub last_seen_at: OffsetDateTime,
}

impl TryFrom<KioskHeartbeatRow> for KioskHeartbeat {
    type Error = DomainError;
    fn try_from(r: KioskHeartbeatRow) -> Result<Self, Self::Error> {
        Ok(Self {
            kiosk_device_id: r.kiosk_device_id,
            event_id: r.event_id,
            printer_status: parse_printer_status(&r.printer_status)?,
            paper_remaining: r.paper_remaining,
            camera_connected: r.camera_connected,
            pending_sync_count: r.pending_sync_count,
            avg_fps: r.avg_fps,
            storage_used_pct: r.storage_used_pct,
            last_seen_at: r.last_seen_at,
        })
    }
}
