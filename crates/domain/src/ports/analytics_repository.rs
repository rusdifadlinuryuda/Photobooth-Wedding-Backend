use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::entities::KioskHeartbeat;
use crate::errors::DomainError;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TemplateUsageMetric {
    pub template_id: String,
    pub name: String,
    pub usage_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DashboardAnalytics {
    pub event_id: Uuid,
    pub total_sessions: i64,
    pub ready_sessions: i64,
    pub total_prints_requested: i64,
    pub total_downloads: i64,
    pub total_media_bytes: i64,
    pub estimated_cloudinary_credits: f64,
    pub top_templates: Vec<TemplateUsageMetric>,
    pub kiosks: Vec<KioskHeartbeat>,
}

#[async_trait]
pub trait AnalyticsRepository: Send + Sync {
    async fn get_dashboard(&self, event_id: Uuid) -> Result<DashboardAnalytics, DomainError>;
}
