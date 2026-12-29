use async_trait::async_trait;
use uuid::Uuid;

use crate::entities::{MediaAsset, ModerationStatus, PhotoSession};
use crate::errors::DomainError;
use crate::value_objects::ShortCode;

#[derive(Debug, Clone)]
pub struct SessionWithAssets {
    pub session: PhotoSession,
    pub assets: Vec<MediaAsset>,
}

#[async_trait]
pub trait SessionRepository: Send + Sync {
    /// Idempotent UPSERT keyed by client-generated UUIDv7 session ID.
    async fn upsert_session_with_assets(
        &self,
        session: &PhotoSession,
        assets: &[MediaAsset],
    ) -> Result<SessionWithAssets, DomainError>;

    async fn find_by_id(&self, id: Uuid) -> Result<Option<SessionWithAssets>, DomainError>;

    async fn find_by_short_code(
        &self,
        short_code: &ShortCode,
    ) -> Result<Option<SessionWithAssets>, DomainError>;

    async fn list_live_wall_snapshot(
        &self,
        event_id: Uuid,
        limit: i64,
    ) -> Result<Vec<SessionWithAssets>, DomainError>;

    async fn list_export_manifest(
        &self,
        event_id: Uuid,
    ) -> Result<Vec<SessionWithAssets>, DomainError>;

    async fn update_moderation(
        &self,
        session_id: Uuid,
        status: ModerationStatus,
    ) -> Result<PhotoSession, DomainError>;

    async fn increment_download_count(&self, session_id: Uuid) -> Result<(), DomainError>;
}
