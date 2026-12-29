use std::sync::Arc;
use std::time::Duration;

use domain::entities::SessionStatus;
use domain::errors::DomainError;
use domain::ports::{EventRepository, MediaStoragePort, SessionRepository};
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone)]
pub struct CloudinarySweeperConfig {
    pub event_slugs: Vec<String>,
    pub orphan_age_hours: i64,
    pub sweep_interval_secs: u64,
}

impl Default for CloudinarySweeperConfig {
    fn default() -> Self {
        Self {
            event_slugs: vec!["rusdi-risa-2026".to_owned()],
            orphan_age_hours: 24,
            sweep_interval_secs: 21_600,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrphanSweepReport {
    pub scanned_sessions: usize,
    pub deleted_assets: usize,
    pub failed_deletes: usize,
}

/// Removes orphaned Cloudinary assets belonging to stale PENDING_UPLOAD sessions (>24h).
pub struct CloudinarySweeper {
    pub config: CloudinarySweeperConfig,
    pub event_repo: Arc<dyn EventRepository>,
    pub session_repo: Arc<dyn SessionRepository>,
    pub media_storage: Arc<dyn MediaStoragePort>,
}

impl CloudinarySweeper {
    pub async fn sweep_once(&self) -> Result<OrphanSweepReport, DomainError> {
        let cutoff =
            OffsetDateTime::now_utc() - time::Duration::hours(self.config.orphan_age_hours);
        let mut report = OrphanSweepReport::default();

        for slug in &self.config.event_slugs {
            let Some(event) = self.event_repo.find_by_slug(slug).await? else {
                continue;
            };
            let sessions = self.session_repo.list_export_manifest(event.id).await?;
            for entry in sessions {
                report.scanned_sessions += 1;
                if entry.session.status != SessionStatus::PendingUpload
                    || entry.session.captured_at >= cutoff
                {
                    continue;
                }
                for asset in entry.assets {
                    match self
                        .media_storage
                        .delete_asset(&asset.cloudinary_public_id, &asset.resource_type)
                        .await
                    {
                        Ok(()) => report.deleted_assets += 1,
                        Err(e) => {
                            report.failed_deletes += 1;
                            tracing::warn!(
                                public_id = %asset.cloudinary_public_id,
                                error = %e,
                                "Failed to delete orphan Cloudinary asset"
                            );
                        }
                    }
                }
            }
        }

        if report.deleted_assets > 0 || report.failed_deletes > 0 {
            tracing::info!(
                scanned = report.scanned_sessions,
                deleted = report.deleted_assets,
                failed = report.failed_deletes,
                "Cloudinary orphan sweep completed"
            );
        }

        Ok(report)
    }

    pub async fn run(self, shutdown: CancellationToken) {
        let interval = Duration::from_secs(self.config.sweep_interval_secs.max(1));
        tracing::info!(
            orphan_age_hours = self.config.orphan_age_hours,
            sweep_interval_secs = interval.as_secs(),
            "Cloudinary orphan sweeper started"
        );

        loop {
            tokio::select! {
                () = shutdown.cancelled() => {
                    tracing::info!("Cloudinary orphan sweeper shutting down gracefully");
                    break;
                }
                () = tokio::time::sleep(interval) => {
                    if let Err(e) = self.sweep_once().await {
                        tracing::error!(error = %e, "Cloudinary orphan sweep failed");
                    }
                }
            }
        }
    }
}
