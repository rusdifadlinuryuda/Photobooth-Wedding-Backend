use async_trait::async_trait;
use domain::entities::KioskHeartbeat;
use domain::errors::DomainError;
use domain::ports::{AnalyticsRepository, DashboardAnalytics, TemplateUsageMetric};
use sqlx::PgPool;
use uuid::Uuid;

use crate::postgres::mappers::{KioskHeartbeatRow, map_sqlx_err};

#[derive(Debug, sqlx::FromRow)]
struct SessionAggRow {
    total_sessions: i64,
    ready_sessions: i64,
    total_prints_requested: i64,
    total_downloads: i64,
}

#[derive(Debug, sqlx::FromRow)]
struct TemplateMetricRow {
    template_id: String,
    name: String,
    usage_count: i64,
}

pub struct PgAnalyticsRepository {
    pool: PgPool,
}

impl PgAnalyticsRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AnalyticsRepository for PgAnalyticsRepository {
    async fn get_dashboard(&self, event_id: Uuid) -> Result<DashboardAnalytics, DomainError> {
        let agg = sqlx::query_as::<_, SessionAggRow>(
            "SELECT \
                 COUNT(*)::bigint AS total_sessions, \
                 COUNT(*) FILTER (WHERE status = 'READY')::bigint AS ready_sessions, \
                 COALESCE(SUM(print_copies_requested), 0)::bigint AS total_prints_requested, \
                 COALESCE(SUM(download_count), 0)::bigint AS total_downloads \
             FROM photo_sessions WHERE event_id = $1",
        )
        .bind(event_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let total_media_bytes: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(m.byte_size), 0)::bigint \
             FROM media_assets m \
             INNER JOIN photo_sessions s ON s.id = m.session_id \
             WHERE s.event_id = $1",
        )
        .bind(event_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let tpl_rows = sqlx::query_as::<_, TemplateMetricRow>(
            "SELECT id AS template_id, name, usage_count::bigint AS usage_count \
             FROM photobooth_templates \
             WHERE event_id = $1 \
             ORDER BY usage_count DESC, name ASC \
             LIMIT 10",
        )
        .bind(event_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let hb_rows = sqlx::query_as::<_, KioskHeartbeatRow>(
            "SELECT kiosk_device_id, event_id, printer_status, paper_remaining, \
                    camera_connected, pending_sync_count, avg_fps, storage_used_pct, \
                    last_seen_at \
             FROM kiosk_heartbeats WHERE event_id = $1 ORDER BY kiosk_device_id ASC",
        )
        .bind(event_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        let top_templates = tpl_rows
            .into_iter()
            .map(|r| TemplateUsageMetric {
                template_id: r.template_id,
                name: r.name,
                usage_count: r.usage_count,
            })
            .collect();

        let kiosks: Vec<KioskHeartbeat> = hb_rows
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<_, _>>()?;

        let estimated_cloudinary_credits =
            (total_media_bytes as f64 / 1_073_741_824.0) + (agg.ready_sessions as f64 / 1_000.0);

        Ok(DashboardAnalytics {
            event_id,
            total_sessions: agg.total_sessions,
            ready_sessions: agg.ready_sessions,
            total_prints_requested: agg.total_prints_requested,
            total_downloads: agg.total_downloads,
            total_media_bytes,
            estimated_cloudinary_credits,
            top_templates,
            kiosks,
        })
    }
}
