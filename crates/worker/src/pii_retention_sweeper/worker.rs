use std::sync::Arc;
use std::time::Duration;

use domain::errors::DomainError;
use domain::ports::OutboxRepository;
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone)]
pub struct PiiSweeperConfig {
    pub retention_days: i64,
    pub sweep_interval_secs: u64,
}

impl Default for PiiSweeperConfig {
    fn default() -> Self {
        Self {
            retention_days: 7,
            sweep_interval_secs: 86_400,
        }
    }
}

/// UU PDP compliance worker purging ephemeral recipient emails older than H+7 days.
pub struct PiiRetentionSweeper {
    pub config: PiiSweeperConfig,
    pub outbox_repo: Arc<dyn OutboxRepository>,
}

impl PiiRetentionSweeper {
    pub async fn sweep_once(&self) -> Result<u64, DomainError> {
        let cutoff = OffsetDateTime::now_utc() - time::Duration::days(self.config.retention_days);
        let purged = self.outbox_repo.purge_expired_pii(cutoff).await?;
        if purged > 0 {
            tracing::info!(
                purged_rows = purged,
                retention_days = self.config.retention_days,
                "UU PDP PII retention sweep completed"
            );
        }
        Ok(purged)
    }

    pub async fn run(self, shutdown: CancellationToken) {
        let interval = Duration::from_secs(self.config.sweep_interval_secs.max(1));
        tracing::info!(
            retention_days = self.config.retention_days,
            sweep_interval_secs = interval.as_secs(),
            "PII retention sweeper started"
        );

        loop {
            tokio::select! {
                () = shutdown.cancelled() => {
                    tracing::info!("PII retention sweeper shutting down gracefully");
                    break;
                }
                () = tokio::time::sleep(interval) => {
                    if let Err(e) = self.sweep_once().await {
                        tracing::error!(error = %e, "PII retention sweep failed");
                    }
                }
            }
        }
    }
}
