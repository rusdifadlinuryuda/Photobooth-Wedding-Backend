use async_trait::async_trait;
use domain::entities::{DeliveryRequest, OutboxJob, OutboxJobType};
use domain::errors::DomainError;
use domain::ports::OutboxRepository;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::postgres::mappers::{
    DeliveryRequestRow, OutboxJobRow, delivery_channel_to_str, delivery_status_to_str, map_sqlx_err,
};

pub struct PgOutboxRepository {
    pool: PgPool,
}

impl PgOutboxRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl OutboxRepository for PgOutboxRepository {
    async fn enqueue(
        &self,
        job_type: OutboxJobType,
        payload: serde_json::Value,
    ) -> Result<OutboxJob, DomainError> {
        let id = Uuid::now_v7();
        let row = sqlx::query_as::<_, OutboxJobRow>(
            "INSERT INTO outbox_jobs (id, job_type, payload, status, attempts, max_attempts) \
             VALUES ($1, $2, $3, 'PENDING', 0, 5) \
             RETURNING id, job_type, payload, status, attempts, max_attempts, run_after, \
                       locked_at, last_error, created_at",
        )
        .bind(id)
        .bind(job_type.as_str())
        .bind(payload)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        row.try_into()
    }

    async fn record_delivery_request(
        &self,
        request: &DeliveryRequest,
    ) -> Result<DeliveryRequest, DomainError> {
        let row = sqlx::query_as::<_, DeliveryRequestRow>(
            "INSERT INTO delivery_requests \
                (id, session_id, channel, recipient_masked, recipient_ephemeral, status, \
                 provider_used, provider_msg_id, created_at, sent_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             RETURNING id, session_id, channel, recipient_masked, recipient_ephemeral, status, \
                       provider_used, provider_msg_id, created_at, sent_at",
        )
        .bind(request.id)
        .bind(request.session_id)
        .bind(delivery_channel_to_str(request.channel))
        .bind(&request.recipient_masked)
        .bind(&request.recipient_ephemeral)
        .bind(delivery_status_to_str(request.status))
        .bind(&request.provider_used)
        .bind(&request.provider_msg_id)
        .bind(request.created_at)
        .bind(request.sent_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        row.try_into()
    }

    async fn claim_pending_batch(&self, limit: i64) -> Result<Vec<OutboxJob>, DomainError> {
        let rows = sqlx::query_as::<_, OutboxJobRow>(
            "WITH claimed AS ( \
                 SELECT id FROM outbox_jobs \
                 WHERE status = 'PENDING' AND run_after <= NOW() \
                 ORDER BY run_after ASC \
                 LIMIT $1 \
                 FOR UPDATE SKIP LOCKED \
             ) \
             UPDATE outbox_jobs \
             SET status = 'PROCESSING', locked_at = NOW(), attempts = attempts + 1 \
             FROM claimed \
             WHERE outbox_jobs.id = claimed.id \
             RETURNING outbox_jobs.id, outbox_jobs.job_type, outbox_jobs.payload, \
                       outbox_jobs.status, outbox_jobs.attempts, outbox_jobs.max_attempts, \
                       outbox_jobs.run_after, outbox_jobs.locked_at, outbox_jobs.last_error, \
                       outbox_jobs.created_at",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn mark_done(&self, job_id: Uuid) -> Result<(), DomainError> {
        sqlx::query(
            "UPDATE outbox_jobs SET status = 'DONE', locked_at = NULL, last_error = NULL \
             WHERE id = $1",
        )
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn mark_retry(
        &self,
        job_id: Uuid,
        error: &str,
        next_run_after: OffsetDateTime,
    ) -> Result<(), DomainError> {
        sqlx::query(
            "UPDATE outbox_jobs \
             SET status = 'PENDING', locked_at = NULL, last_error = $2, run_after = $3 \
             WHERE id = $1",
        )
        .bind(job_id)
        .bind(error)
        .bind(next_run_after)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn mark_dead(&self, job_id: Uuid, error: &str) -> Result<(), DomainError> {
        sqlx::query(
            "UPDATE outbox_jobs SET status = 'DEAD', locked_at = NULL, last_error = $2 \
             WHERE id = $1",
        )
        .bind(job_id)
        .bind(error)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(())
    }

    async fn purge_expired_pii(&self, cutoff: OffsetDateTime) -> Result<u64, DomainError> {
        let result = sqlx::query(
            "UPDATE delivery_requests \
             SET recipient_ephemeral = NULL, \
                 status = CASE WHEN status = 'SENT' THEN 'PURGED' ELSE status END \
             WHERE recipient_ephemeral IS NOT NULL AND created_at < $1",
        )
        .bind(cutoff)
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_err)?;
        Ok(result.rows_affected())
    }
}
