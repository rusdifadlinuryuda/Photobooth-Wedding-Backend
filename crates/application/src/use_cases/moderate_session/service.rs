use std::sync::Arc;

use domain::entities::{EventSettingsPatch, ModerationStatus, PhotoSession, WeddingEvent};
use domain::errors::DomainError;
use domain::events::LiveWallEvent;
use domain::ports::{CachePort, EventBusPort, EventRepository, SessionRepository};
use uuid::Uuid;

use crate::dto::UpdateEventSettingsCommand;

pub struct ModerateSessionUseCase {
    pub session_repo: Arc<dyn SessionRepository>,
    pub event_repo: Arc<dyn EventRepository>,
    pub cache: Arc<dyn CachePort>,
    pub event_bus: Arc<dyn EventBusPort>,
}

impl ModerateSessionUseCase {
    pub async fn set_moderation(
        &self,
        event_slug: &str,
        session_id: Uuid,
        status: ModerationStatus,
    ) -> Result<PhotoSession, DomainError> {
        let updated = self
            .session_repo
            .update_moderation(session_id, status)
            .await?;

        self.cache
            .invalidate(&format!("gallery:{}", updated.short_code))
            .await;

        if status != ModerationStatus::Approved {
            self.event_bus
                .publish(event_slug, LiveWallEvent::ModerationRevoked { session_id });
        }

        Ok(updated)
    }

    pub async fn update_event_settings(
        &self,
        slug: &str,
        cmd: UpdateEventSettingsCommand,
    ) -> Result<WeddingEvent, DomainError> {
        let patch = EventSettingsPatch {
            active_theme: cmd.active_theme,
            max_print_copies: cmd.max_print_copies,
            live_wall_enabled: cmd.live_wall_enabled,
            config_json: cmd.config_json,
        };

        let updated = self.event_repo.update_settings(slug, &patch).await?;
        self.cache.invalidate(&format!("event_config:{slug}")).await;

        if let Some(theme) = cmd.active_theme {
            self.event_bus.publish(
                slug,
                LiveWallEvent::ThemeChanged {
                    active_theme: theme,
                },
            );
        }

        Ok(updated)
    }
}
