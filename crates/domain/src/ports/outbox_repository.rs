use async_trait::async_trait;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::entities::{DeliveryRequest, OutboxJob, OutboxJobType};
use crate::errors::DomainError;

#[async_trait]
pub trait OutboxRepository: Send + Sync {
    async fn enqueue(
        &self,
        job_type: OutboxJobType,
        payload: serde_json::Value,
    ) -> Result<OutboxJob, DomainError>;

    async fn record_delivery_request(
        &self,
        request: &DeliveryRequest,
    ) -> Result<DeliveryRequest, DomainError>;

    /// Atomically locks up to `limit` pending jobs using `FOR UPDATE SKIP LOCKED`.
    async fn claim_pending_batch(&self, limit: i64) -> Result<Vec<OutboxJob>, DomainError>;

    async fn mark_done(&self, job_id: Uuid) -> Result<(), DomainError>;

    async fn mark_retry(
        &self,
        job_id: Uuid,
        error: &str,
        next_run_after: OffsetDateTime,
    ) -> Result<(), DomainError>;

    async fn mark_dead(&self, job_id: Uuid, error: &str) -> Result<(), DomainError>;

    /// Clears `recipient_ephemeral` older than `cutoff` for UU PDP compliance.
    async fn purge_expired_pii(&self, cutoff: OffsetDateTime) -> Result<u64, DomainError>;
}
