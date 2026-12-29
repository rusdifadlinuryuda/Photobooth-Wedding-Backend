use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum TemplateCategory {
    ClassicLuxury,
    EditorialPrint,
    HeritageBotanical,
    AnalogInstant,
    ModernFun,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TemplatePreset {
    pub id: String,
    pub event_id: Uuid,
    pub version: String,
    pub name: String,
    pub category: TemplateCategory,
    pub format_type: String,
    pub slot_count: i16,
    pub enabled: bool,
    pub sort_order: i16,
    pub spec_json: serde_json::Value,
    pub usage_count: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}
