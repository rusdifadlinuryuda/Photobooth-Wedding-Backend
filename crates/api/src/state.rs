use std::ops::Deref;
use std::sync::Arc;

use application::LiveWallHub;
use application::use_cases::{
    AdminAnalyticsUseCase, AuthService, DispatchDeliveryUseCase, GetGuestGalleryUseCase,
    HandleMediaWebhookUseCase, HeartbeatService, ModerateSessionUseCase, SignMediaUploadUseCase,
    SyncSessionUseCase,
};
use async_trait::async_trait;
use domain::ports::{EventRepository, MediaStoragePort, SessionRepository};

#[async_trait]
pub trait ReadinessChecker: Send + Sync {
    async fn check_ready(&self) -> Result<(), String>;
}

pub struct AlwaysReadyChecker;

#[async_trait]
impl ReadinessChecker for AlwaysReadyChecker {
    async fn check_ready(&self) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ApiConfig {
    pub default_event_slug: String,
    pub default_couple_names: String,
    pub default_hashtag: String,
    pub allowed_origins: Vec<String>,
    pub enable_docs: bool,
    pub enable_rate_limits: bool,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            default_event_slug: "rusdi-risa-2026".to_owned(),
            default_couple_names: "Rusdi & Risa".to_owned(),
            default_hashtag: "#RusdiRisaForever".to_owned(),
            allowed_origins: vec!["*".to_owned()],
            enable_docs: true,
            enable_rate_limits: true,
        }
    }
}

pub struct AppStateInner {
    pub config: ApiConfig,
    pub readiness: Arc<dyn ReadinessChecker>,
    pub auth_service: Arc<AuthService>,
    pub event_repo: Arc<dyn EventRepository>,
    pub session_repo: Arc<dyn SessionRepository>,
    pub media_storage: Arc<dyn MediaStoragePort>,
    pub live_wall_hub: Arc<LiveWallHub>,
    pub sync_session: Arc<SyncSessionUseCase>,
    pub sign_media_upload: Arc<SignMediaUploadUseCase>,
    pub handle_media_webhook: Arc<HandleMediaWebhookUseCase>,
    pub get_guest_gallery: Arc<GetGuestGalleryUseCase>,
    pub dispatch_delivery: Arc<DispatchDeliveryUseCase>,
    pub moderate_session: Arc<ModerateSessionUseCase>,
    pub admin_analytics: Arc<AdminAnalyticsUseCase>,
    pub heartbeat_service: Arc<HeartbeatService>,
}

/// Clone-cheap shared application state injected into every Axum handler.
#[derive(Clone)]
pub struct AppState(Arc<AppStateInner>);

impl AppState {
    pub fn new(inner: AppStateInner) -> Self {
        Self(Arc::new(inner))
    }
}

impl Deref for AppState {
    type Target = AppStateInner;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
