use async_trait::async_trait;
use domain::entities::TemplatePreset;
use domain::errors::DomainError;
use domain::ports::TemplateRepository;
use sqlx::PgPool;
use uuid::Uuid;

use crate::postgres::mappers::{TemplatePresetRow, map_sqlx_err};

pub struct PgTemplateRepository {
    pool: PgPool,
}

impl PgTemplateRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl TemplateRepository for PgTemplateRepository {
    async fn list_by_event(&self, event_id: Uuid) -> Result<Vec<TemplatePreset>, DomainError> {
        let rows = sqlx::query_as::<_, TemplatePresetRow>(
            "SELECT id, event_id, version, name, category, format_type, slot_count, enabled, \
                    sort_order, spec_json, usage_count, updated_at \
             FROM photobooth_templates \
             WHERE event_id = $1 AND enabled = TRUE \
             ORDER BY sort_order ASC, id ASC",
        )
        .bind(event_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_err)?;

        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn increment_usage(&self, template_id: &str) -> Result<(), DomainError> {
        sqlx::query("UPDATE photobooth_templates SET usage_count = usage_count + 1 WHERE id = $1")
            .bind(template_id)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_err)?;

        Ok(())
    }
}
