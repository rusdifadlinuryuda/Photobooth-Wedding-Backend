use std::sync::Arc;
use std::time::Duration;

use api::{ApiConfig, AppState, AppStateInner, build_router};
use application::LiveWallHub;
use application::use_cases::{
    AdminAnalyticsUseCase, AuthService, DispatchDeliveryUseCase, GetGuestGalleryUseCase,
    HandleMediaWebhookUseCase, HeartbeatService, ModerateSessionUseCase, SignMediaUploadUseCase,
    SyncSessionUseCase,
};
use axum::Router;
use infrastructure::cloudinary::{CloudinaryAdapter, CloudinaryConfig};
use infrastructure::postgres::{
    NeonPoolConfig, PgAnalyticsRepository, PgEventRepository, PgOutboxRepository,
    PgSessionRepository, PgTemplateRepository, create_neon_pool, run_migrations,
};
use sqlx::PgPool;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use worker::cloudinary_sweeper::{CloudinarySweeper, CloudinarySweeperConfig};
use worker::outbox_processor::{OutboxDispatchContext, OutboxProcessor, OutboxWorkerConfig};
use worker::pii_retention_sweeper::{PiiRetentionSweeper, PiiSweeperConfig};
use worker::supervisor::WorkerHandles;

use crate::adapters::{build_cache, build_mailer, build_notifier};
use crate::config::AppConfig;
use crate::readiness::NeonReadinessChecker;

pub struct BootstrappedApp {
    pub router: Router,
    pub workers: WorkerHandles,
    pub pool: PgPool,
}

/// Wires NeonDB pool, outbound adapters, use cases, Axum router, and background workers.
pub async fn bootstrap(
    config: &AppConfig,
) -> Result<BootstrappedApp, Box<dyn std::error::Error + Send + Sync>> {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()?;

    let pool =
        create_neon_pool(&NeonPoolConfig::for_serverless(config.database_url.clone())).await?;
    if config.run_migrations {
        tracing::info!("Running embedded SQLx migrations");
        run_migrations(&pool).await?;
    }

    let event_repo = Arc::new(PgEventRepository::new(pool.clone()));
    let template_repo = Arc::new(PgTemplateRepository::new(pool.clone()));
    let session_repo = Arc::new(PgSessionRepository::new(pool.clone()));
    let outbox_repo = Arc::new(PgOutboxRepository::new(pool.clone()));
    let analytics_repo = Arc::new(PgAnalyticsRepository::new(pool.clone()));

    let mut cld_cfg = CloudinaryConfig::new(
        config.cloudinary_cloud_name.clone(),
        config.cloudinary_api_key.clone(),
        config.cloudinary_api_secret.clone(),
    );
    cld_cfg.wall_named_transform = config.cloudinary_wall_thumb_transform.clone();
    let media_storage = Arc::new(CloudinaryAdapter::new(cld_cfg, http.clone()));

    let cache = build_cache(config, http.clone());
    let mailer = build_mailer(config, http.clone());
    let notifier = build_notifier(config, http);
    let live_wall_hub = Arc::new(LiveWallHub::default());
    let outbox_notify = Arc::new(Notify::new());
    let auth_service = Arc::new(AuthService::new(
        config.jwt_secret.clone(),
        config.kiosk_hmac_secret.clone(),
    ));

    let state = AppState::new(AppStateInner {
        config: ApiConfig {
            default_event_slug: config.default_event_slug.clone(),
            default_couple_names: config.default_couple_names.clone(),
            default_hashtag: config.default_hashtag.clone(),
            allowed_origins: config.allowed_origins.clone(),
            enable_docs: !config.is_production(),
            enable_rate_limits: true,
        },
        readiness: Arc::new(NeonReadinessChecker {
            pool: pool.clone(),
            cloudinary_configured: !config.cloudinary_cloud_name.is_empty(),
        }),
        auth_service,
        event_repo: event_repo.clone(),
        session_repo: session_repo.clone(),
        media_storage: media_storage.clone(),
        live_wall_hub: live_wall_hub.clone(),
        sync_session: Arc::new(SyncSessionUseCase {
            event_repo: event_repo.clone(),
            session_repo: session_repo.clone(),
            template_repo: template_repo.clone(),
            media_storage: media_storage.clone(),
            cache: cache.clone(),
            event_bus: live_wall_hub.clone(),
            public_base_url: config.public_base_url.clone(),
        }),
        sign_media_upload: Arc::new(SignMediaUploadUseCase {
            media_storage: media_storage.clone(),
        }),
        handle_media_webhook: Arc::new(HandleMediaWebhookUseCase {
            media_storage: media_storage.clone(),
            cache: cache.clone(),
        }),
        get_guest_gallery: Arc::new(GetGuestGalleryUseCase {
            event_repo: event_repo.clone(),
            template_repo,
            session_repo: session_repo.clone(),
            media_storage: media_storage.clone(),
            cache: cache.clone(),
            public_base_url: config.public_base_url.clone(),
            default_event_slug: config.default_event_slug.clone(),
        }),
        dispatch_delivery: Arc::new(DispatchDeliveryUseCase {
            session_repo: session_repo.clone(),
            outbox_repo: outbox_repo.clone(),
            outbox_notify: outbox_notify.clone(),
            public_base_url: config.public_base_url.clone(),
        }),
        moderate_session: Arc::new(ModerateSessionUseCase {
            session_repo: session_repo.clone(),
            event_repo: event_repo.clone(),
            cache,
            event_bus: live_wall_hub,
        }),
        admin_analytics: Arc::new(AdminAnalyticsUseCase {
            event_repo: event_repo.clone(),
            analytics_repo,
            session_repo: session_repo.clone(),
        }),
        heartbeat_service: Arc::new(HeartbeatService {
            event_repo: event_repo.clone(),
            outbox_repo: outbox_repo.clone(),
            outbox_notify: outbox_notify.clone(),
        }),
    });

    let router = build_router(state);
    let shutdown = CancellationToken::new();
    let workers = WorkerHandles::spawn(
        OutboxProcessor {
            config: OutboxWorkerConfig {
                wedding_active: config.wedding_active,
                ..OutboxWorkerConfig::default()
            },
            outbox_repo: outbox_repo.clone(),
            outbox_notify,
            dispatch_ctx: OutboxDispatchContext {
                session_repo: session_repo.clone(),
                media_storage: media_storage.clone(),
                mailer,
                notifier,
                couple_names: config.default_couple_names.clone(),
                hashtag: config.default_hashtag.clone(),
            },
        },
        PiiRetentionSweeper {
            config: PiiSweeperConfig::default(),
            outbox_repo,
        },
        CloudinarySweeper {
            config: CloudinarySweeperConfig {
                event_slugs: vec![config.default_event_slug.clone()],
                ..CloudinarySweeperConfig::default()
            },
            event_repo,
            session_repo,
            media_storage,
        },
        shutdown,
    );

    Ok(BootstrappedApp {
        router,
        workers,
        pool,
    })
}
