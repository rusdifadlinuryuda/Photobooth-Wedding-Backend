use async_trait::async_trait;

use crate::entities::{EventSettingsPatch, KioskHeartbeat, WeddingEvent};
use crate::errors::DomainError;

#[async_trait]
pub trait EventRepository: Send + Sync {
    async fn find_by_slug(&self, slug: &str) -> Result<Option<WeddingEvent>, DomainError>;

    async fn update_settings(
        &self,
        slug: &str,
        patch: &EventSettingsPatch,
    ) -> Result<WeddingEvent, DomainError>;

    async fn upsert_heartbeat(&self, heartbeat: &KioskHeartbeat) -> Result<(), DomainError>;
}
