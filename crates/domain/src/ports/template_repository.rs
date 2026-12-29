use async_trait::async_trait;
use uuid::Uuid;

use crate::entities::TemplatePreset;
use crate::errors::DomainError;

#[async_trait]
pub trait TemplateRepository: Send + Sync {
    async fn list_by_event(&self, event_id: Uuid) -> Result<Vec<TemplatePreset>, DomainError>;

    async fn increment_usage(&self, template_id: &str) -> Result<(), DomainError>;
}
