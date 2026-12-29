use std::sync::Arc;

use domain::errors::DomainError;
use domain::ports::{AnalyticsRepository, DashboardAnalytics, EventRepository, SessionRepository};
use time::OffsetDateTime;

use crate::dto::{ExportManifestItem, ExportManifestResponse};

pub struct AdminAnalyticsUseCase {
    pub event_repo: Arc<dyn EventRepository>,
    pub analytics_repo: Arc<dyn AnalyticsRepository>,
    pub session_repo: Arc<dyn SessionRepository>,
}

impl AdminAnalyticsUseCase {
    pub async fn get_dashboard(&self, event_slug: &str) -> Result<DashboardAnalytics, DomainError> {
        let event = self
            .event_repo
            .find_by_slug(event_slug)
            .await?
            .ok_or_else(|| DomainError::EventNotFound(event_slug.to_owned()))?;
        self.analytics_repo.get_dashboard(event.id).await
    }

    pub async fn build_export_manifest(
        &self,
        event_slug: &str,
    ) -> Result<ExportManifestResponse, DomainError> {
        let event = self
            .event_repo
            .find_by_slug(event_slug)
            .await?
            .ok_or_else(|| DomainError::EventNotFound(event_slug.to_owned()))?;
        let records = self.session_repo.list_export_manifest(event.id).await?;

        let items: Vec<ExportManifestItem> = records
            .into_iter()
            .map(|r| ExportManifestItem {
                session_id: r.session.id,
                short_code: r.session.short_code.to_string(),
                guest_wish_text: r.session.guest_wish_text,
                asset_urls: r.assets.into_iter().map(|a| a.secure_url).collect(),
                captured_at: r.session.captured_at,
            })
            .collect();

        Ok(ExportManifestResponse {
            event_slug: event.slug,
            couple_names: event.couple_names,
            generated_at: OffsetDateTime::now_utc(),
            total_sessions: items.len(),
            items,
        })
    }
}
