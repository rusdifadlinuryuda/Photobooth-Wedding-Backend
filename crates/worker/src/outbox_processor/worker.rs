use std::sync::Arc;
use std::time::Duration;

use domain::errors::DomainError;
use domain::ports::OutboxRepository;
use time::OffsetDateTime;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use super::handlers::{JobOutcome, OutboxDispatchContext, dispatch_job};

#[derive(Debug, Clone)]
pub struct OutboxWorkerConfig {
    pub batch_size: i64,
    pub wedding_active: bool,
    pub active_sweep_secs: u64,
    pub idle_sweep_secs: u64,
    pub base_retry_delay_secs: i64,
    pub max_retry_delay_secs: i64,
}

impl Default for OutboxWorkerConfig {
    fn default() -> Self {
        Self {
            batch_size: 10,
            wedding_active: false,
            active_sweep_secs: 60,
            idle_sweep_secs: 1_800,
            base_retry_delay_secs: 15,
            max_retry_delay_secs: 3_600,
        }
    }
}

impl OutboxWorkerConfig {
    pub fn fallback_sweep_interval(&self) -> Duration {
        let secs = if self.wedding_active {
            self.active_sweep_secs
        } else {
            self.idle_sweep_secs
        };
        Duration::from_secs(secs.max(1))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutboxBatchReport {
    pub claimed: usize,
    pub succeeded: usize,
    pub retried: usize,
    pub dead_lettered: usize,
}

pub fn compute_backoff_secs(attempts: i16, base_secs: i64, max_secs: i64) -> i64 {
    let shift = attempts.saturating_sub(1).clamp(0, 16) as u32;
    let multiplier = 1_i64.checked_shl(shift).unwrap_or(i64::MAX);
    base_secs
        .saturating_mul(multiplier)
        .min(max_secs.max(base_secs))
}

/// Event-driven PostgreSQL transactional outbox processor (`tokio::sync::Notify`).
pub struct OutboxProcessor {
    pub config: OutboxWorkerConfig,
    pub outbox_repo: Arc<dyn OutboxRepository>,
    pub outbox_notify: Arc<Notify>,
    pub dispatch_ctx: OutboxDispatchContext,
}

impl OutboxProcessor {
    pub async fn process_once(&self) -> Result<OutboxBatchReport, DomainError> {
        let jobs = self
            .outbox_repo
            .claim_pending_batch(self.config.batch_size)
            .await?;

        let mut report = OutboxBatchReport {
            claimed: jobs.len(),
            ..OutboxBatchReport::default()
        };

        for job in &jobs {
            match dispatch_job(&self.dispatch_ctx, job).await {
                JobOutcome::Succeeded => {
                    self.outbox_repo.mark_done(job.id).await?;
                    report.succeeded += 1;
                }
                JobOutcome::PermanentError(err) => {
                    tracing::error!(job_id = %job.id, error = %err, "Outbox job dead-lettered (permanent)");
                    self.outbox_repo.mark_dead(job.id, &err).await?;
                    report.dead_lettered += 1;
                }
                JobOutcome::RetryableError(err) => {
                    if job.attempts >= job.max_attempts {
                        tracing::error!(
                            job_id = %job.id,
                            attempts = job.attempts,
                            error = %err,
                            "Outbox job dead-lettered (max attempts)"
                        );
                        self.outbox_repo.mark_dead(job.id, &err).await?;
                        report.dead_lettered += 1;
                    } else {
                        let delay = compute_backoff_secs(
                            job.attempts,
                            self.config.base_retry_delay_secs,
                            self.config.max_retry_delay_secs,
                        );
                        let next_run = OffsetDateTime::now_utc() + time::Duration::seconds(delay);
                        tracing::warn!(
                            job_id = %job.id,
                            attempts = job.attempts,
                            retry_in_secs = delay,
                            error = %err,
                            "Outbox job scheduled for retry"
                        );
                        self.outbox_repo.mark_retry(job.id, &err, next_run).await?;
                        report.retried += 1;
                    }
                }
            }
        }

        Ok(report)
    }

    pub async fn drain_until_empty(
        &self,
        shutdown: &CancellationToken,
    ) -> Result<OutboxBatchReport, DomainError> {
        let mut total = OutboxBatchReport::default();
        while !shutdown.is_cancelled() {
            let batch = self.process_once().await?;
            if batch.claimed == 0 {
                break;
            }
            total.claimed += batch.claimed;
            total.succeeded += batch.succeeded;
            total.retried += batch.retried;
            total.dead_lettered += batch.dead_lettered;
        }
        Ok(total)
    }

    pub async fn run(self, shutdown: CancellationToken) {
        let fallback = self.config.fallback_sweep_interval();
        tracing::info!(
            wedding_active = self.config.wedding_active,
            fallback_sweep_secs = fallback.as_secs(),
            "Outbox processor started"
        );

        loop {
            tokio::select! {
                () = shutdown.cancelled() => {
                    tracing::info!("Outbox processor shutting down gracefully");
                    break;
                }
                () = self.outbox_notify.notified() => {
                    if let Err(e) = self.drain_until_empty(&shutdown).await {
                        tracing::error!(error = %e, "Outbox notify drain failed");
                    }
                }
                () = tokio::time::sleep(fallback) => {
                    if let Err(e) = self.drain_until_empty(&shutdown).await {
                        tracing::error!(error = %e, "Outbox fallback sweep failed");
                    }
                }
            }
        }
    }
}
