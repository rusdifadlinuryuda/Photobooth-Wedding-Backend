use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use api::{ApiConfig, AppState, AppStateInner, ReadinessChecker};
use application::LiveWallHub;
use application::use_cases::{
    AdminAnalyticsUseCase, AuthService, DispatchDeliveryUseCase, GetGuestGalleryUseCase,
    HandleMediaWebhookUseCase, HeartbeatService, ModerateSessionUseCase, SignMediaUploadUseCase,
    SyncSessionUseCase,
};
use async_trait::async_trait;
use domain::entities::{
    DeliveryRequest, EventSettingsPatch, KioskHeartbeat, MediaAsset, ModerationStatus, OutboxJob,
    OutboxJobStatus, OutboxJobType, PhotoSession, TemplateCategory, TemplatePreset, VenueTheme,
    WeddingEvent,
};
use domain::errors::DomainError;
use domain::ports::{
    AnalyticsRepository, CachePort, DashboardAnalytics, EventRepository, MediaStoragePort,
    OutboxRepository, SessionRepository, SessionWithAssets, SignUploadRequest, SignedUploadParams,
    TemplateRepository,
};
use domain::value_objects::ShortCode;
use secrecy::SecretString;
use sha2::{Digest, Sha256};
use time::{Date, Month, OffsetDateTime};
use tokio::sync::Notify;
use uuid::Uuid;

pub const TEST_EVENT_SLUG: &str = "rusdi-risa-2026";
pub const TEST_ADMIN_PIN: &str = "291226";
pub const TEST_JWT_SECRET: &str = "test-jwt-secret-key-for-api-suite";
pub const TEST_KIOSK_SECRET: &str = "test-kiosk-hmac-secret-key";
pub const TEST_CLD_SECRET: &str = "test-cloudinary-api-secret";

pub struct ToggleReadiness(pub Arc<AtomicBool>);

#[async_trait]
impl ReadinessChecker for ToggleReadiness {
    async fn check_ready(&self) -> Result<(), String> {
        if self.0.load(Ordering::Acquire) {
            Ok(())
        } else {
            Err("NeonDB unreachable".to_owned())
        }
    }
}

pub struct InMemoryEventRepo(pub Mutex<WeddingEvent>);

#[async_trait]
impl EventRepository for InMemoryEventRepo {
    async fn find_by_slug(&self, slug: &str) -> Result<Option<WeddingEvent>, DomainError> {
        let ev = self.0.lock().unwrap().clone();
        Ok((ev.slug == slug).then_some(ev))
    }

    async fn update_settings(
        &self,
        slug: &str,
        patch: &EventSettingsPatch,
    ) -> Result<WeddingEvent, DomainError> {
        let mut guard = self.0.lock().unwrap();
        if guard.slug != slug {
            return Err(DomainError::EventNotFound(slug.to_owned()));
        }
        if let Some(theme) = patch.active_theme {
            guard.active_theme = theme;
        }
        if let Some(max) = patch.max_print_copies {
            guard.max_print_copies = max;
        }
        if let Some(lw) = patch.live_wall_enabled {
            guard.live_wall_enabled = lw;
        }
        Ok(guard.clone())
    }

    async fn upsert_heartbeat(&self, _hb: &KioskHeartbeat) -> Result<(), DomainError> {
        Ok(())
    }
}

pub struct InMemoryTemplateRepo(pub Vec<TemplatePreset>);

#[async_trait]
impl TemplateRepository for InMemoryTemplateRepo {
    async fn list_by_event(&self, event_id: Uuid) -> Result<Vec<TemplatePreset>, DomainError> {
        Ok(self
            .0
            .iter()
            .filter(|t| t.event_id == event_id)
            .cloned()
            .collect())
    }

    async fn increment_usage(&self, _template_id: &str) -> Result<(), DomainError> {
        Ok(())
    }
}

#[derive(Default)]
pub struct InMemorySessionRepo(pub Mutex<Vec<SessionWithAssets>>);

#[async_trait]
impl SessionRepository for InMemorySessionRepo {
    async fn upsert_session_with_assets(
        &self,
        session: &PhotoSession,
        assets: &[MediaAsset],
    ) -> Result<SessionWithAssets, DomainError> {
        let mut guard = self.0.lock().unwrap();
        let entry = SessionWithAssets {
            session: session.clone(),
            assets: assets.to_vec(),
        };
        if let Some(existing) = guard.iter_mut().find(|s| s.session.id == session.id) {
            *existing = entry.clone();
        } else {
            guard.push(entry.clone());
        }
        Ok(entry)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<SessionWithAssets>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.session.id == id)
            .cloned())
    }

    async fn find_by_short_code(
        &self,
        short_code: &ShortCode,
    ) -> Result<Option<SessionWithAssets>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|s| &s.session.short_code == short_code)
            .cloned())
    }

    async fn list_live_wall_snapshot(
        &self,
        event_id: Uuid,
        limit: i64,
    ) -> Result<Vec<SessionWithAssets>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.session.event_id == event_id && s.session.is_visible_on_live_wall())
            .take(limit.max(0) as usize)
            .cloned()
            .collect())
    }

    async fn list_export_manifest(
        &self,
        event_id: Uuid,
    ) -> Result<Vec<SessionWithAssets>, DomainError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.session.event_id == event_id)
            .cloned()
            .collect())
    }

    async fn update_moderation(
        &self,
        session_id: Uuid,
        status: ModerationStatus,
    ) -> Result<PhotoSession, DomainError> {
        let mut guard = self.0.lock().unwrap();
        let found = guard
            .iter_mut()
            .find(|s| s.session.id == session_id)
            .ok_or_else(|| DomainError::SessionNotFound(session_id.to_string()))?;
        found.session.moderation_status = status;
        Ok(found.session.clone())
    }

    async fn increment_download_count(&self, session_id: Uuid) -> Result<(), DomainError> {
        if let Some(s) = self
            .0
            .lock()
            .unwrap()
            .iter_mut()
            .find(|s| s.session.id == session_id)
        {
            s.session.download_count += 1;
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct InMemoryOutboxRepo;

#[async_trait]
impl OutboxRepository for InMemoryOutboxRepo {
    async fn enqueue(
        &self,
        job_type: OutboxJobType,
        payload: serde_json::Value,
    ) -> Result<OutboxJob, DomainError> {
        let now = OffsetDateTime::now_utc();
        Ok(OutboxJob {
            id: Uuid::now_v7(),
            job_type,
            payload,
            status: OutboxJobStatus::Pending,
            attempts: 0,
            max_attempts: 5,
            run_after: now,
            locked_at: None,
            last_error: None,
            created_at: now,
        })
    }

    async fn record_delivery_request(
        &self,
        request: &DeliveryRequest,
    ) -> Result<DeliveryRequest, DomainError> {
        Ok(request.clone())
    }

    async fn claim_pending_batch(&self, _limit: i64) -> Result<Vec<OutboxJob>, DomainError> {
        Ok(Vec::new())
    }

    async fn mark_done(&self, _job_id: Uuid) -> Result<(), DomainError> {
        Ok(())
    }

    async fn mark_retry(
        &self,
        _job_id: Uuid,
        _error: &str,
        _next: OffsetDateTime,
    ) -> Result<(), DomainError> {
        Ok(())
    }

    async fn mark_dead(&self, _job_id: Uuid, _error: &str) -> Result<(), DomainError> {
        Ok(())
    }

    async fn purge_expired_pii(&self, _cutoff: OffsetDateTime) -> Result<u64, DomainError> {
        Ok(0)
    }
}

pub struct InMemoryAnalyticsRepo(pub Arc<InMemorySessionRepo>);

#[async_trait]
impl AnalyticsRepository for InMemoryAnalyticsRepo {
    async fn get_dashboard(&self, event_id: Uuid) -> Result<DashboardAnalytics, DomainError> {
        let sessions = self.0.0.lock().unwrap();
        Ok(DashboardAnalytics {
            event_id,
            total_sessions: sessions.len() as i64,
            ready_sessions: sessions.len() as i64,
            total_prints_requested: 2,
            total_downloads: 1,
            total_media_bytes: 300_000,
            estimated_cloudinary_credits: 0.01,
            top_templates: Vec::new(),
            kiosks: Vec::new(),
        })
    }
}

#[derive(Default)]
pub struct InMemoryCache(Mutex<std::collections::HashMap<String, String>>);

#[async_trait]
impl CachePort for InMemoryCache {
    async fn get_string(&self, key: &str) -> Option<String> {
        self.0.lock().unwrap().get(key).cloned()
    }

    async fn set_string(&self, key: &str, value: String) {
        self.0.lock().unwrap().insert(key.to_owned(), value);
    }

    async fn invalidate(&self, key: &str) {
        self.0.lock().unwrap().remove(key);
    }

    async fn invalidate_prefix(&self, prefix: &str) {
        self.0.lock().unwrap().retain(|k, _| !k.starts_with(prefix));
    }
}

pub struct TestMediaStorage;

#[async_trait]
impl MediaStoragePort for TestMediaStorage {
    fn sign_upload(&self, req: &SignUploadRequest) -> Result<SignedUploadParams, DomainError> {
        Ok(SignedUploadParams {
            upload_url: "https://api.cloudinary.com/v1_1/demo/image/upload".to_owned(),
            cloud_name: "demo".to_owned(),
            api_key: "123".to_owned(),
            timestamp: req.timestamp,
            signature: "signed-sha256-stub".to_owned(),
            folder: format!("{}/sessions/{}", req.event_slug, req.short_code),
            public_id: req.kind.cloudinary_suffix().to_owned(),
            overwrite: true,
            resource_type: req.kind.resource_type().to_owned(),
        })
    }

    fn verify_webhook_signature(&self, body: &[u8], ts: &str, provided: &str) -> bool {
        let mut h = Sha256::new();
        h.update(body);
        h.update(ts.as_bytes());
        h.update(TEST_CLD_SECRET.as_bytes());
        hex::encode(h.finalize()).eq_ignore_ascii_case(provided.trim())
    }

    fn build_wall_thumbnail_url(&self, secure_url: &str) -> String {
        secure_url.replace("/upload/", "/upload/t_rr_wall_thumb/")
    }

    fn build_attachment_download_url(&self, secure_url: &str, _filename: &str) -> String {
        secure_url.replace("/upload/", "/upload/fl_attachment:Rusdi-Risa-RR-482A/")
    }

    async fn put_object(
        &self,
        object_key: &str,
        _bytes: Vec<u8>,
        _content_type: &str,
    ) -> Result<String, DomainError> {
        Ok(format!("https://storage.test.neon.tech/uploads/{object_key}"))
    }

    async fn delete_asset(
        &self,
        _public_id: &str,
        _resource_type: &str,
    ) -> Result<(), DomainError> {
        Ok(())
    }
}

pub fn build_test_state(ready: Arc<AtomicBool>) -> (AppState, Arc<AuthService>) {
    let now = OffsetDateTime::now_utc();
    let event_id = Uuid::now_v7();
    let pin_hash = AuthService::hash_pin(TEST_ADMIN_PIN).expect("hash test pin");
    let event = WeddingEvent {
        id: event_id,
        slug: TEST_EVENT_SLUG.to_owned(),
        couple_names: "Rusdi & Risa".to_owned(),
        event_date: Date::from_calendar_date(2026, Month::December, 29).unwrap(),
        venue_name: "Grand Ballroom".to_owned(),
        hashtag: "#RusdiRisaForever".to_owned(),
        active_theme: VenueTheme::IvoryAtelier,
        max_print_copies: 2,
        live_wall_enabled: true,
        admin_pin_hash: pin_hash,
        kiosk_secret_hash: "unused".to_owned(),
        retention_days: 30,
        config_json: serde_json::json!({}),
        created_at: now,
        updated_at: now,
    };

    let template = TemplatePreset {
        id: "rr-ivory-gold-strip-01".to_owned(),
        event_id,
        version: "2.0.0".to_owned(),
        name: "Ivory Gold Strip".to_owned(),
        category: TemplateCategory::ClassicLuxury,
        format_type: "strip_2x6".to_owned(),
        slot_count: 3,
        enabled: true,
        sort_order: 1,
        spec_json: serde_json::json!({}),
        usage_count: 0,
        updated_at: now,
    };

    let event_repo = Arc::new(InMemoryEventRepo(Mutex::new(event)));
    let template_repo = Arc::new(InMemoryTemplateRepo(vec![template]));
    let session_repo = Arc::new(InMemorySessionRepo::default());
    let outbox_repo = Arc::new(InMemoryOutboxRepo);
    let analytics_repo = Arc::new(InMemoryAnalyticsRepo(session_repo.clone()));
    let cache = Arc::new(InMemoryCache::default());
    let media_storage = Arc::new(TestMediaStorage);
    let live_wall_hub = Arc::new(LiveWallHub::default());
    let outbox_notify = Arc::new(Notify::new());
    let auth_service = Arc::new(AuthService::new(
        SecretString::from(TEST_JWT_SECRET.to_owned()),
        SecretString::from(TEST_KIOSK_SECRET.to_owned()),
    ));
    let base_url = "https://booth.rusdirisa.id".to_owned();

    let state = AppState::new(AppStateInner {
        config: ApiConfig {
            enable_rate_limits: false,
            ..ApiConfig::default()
        },
        readiness: Arc::new(ToggleReadiness(ready)),
        auth_service: auth_service.clone(),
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
            public_base_url: base_url.clone(),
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
            media_storage,
            cache: cache.clone(),
            public_base_url: base_url.clone(),
            default_event_slug: TEST_EVENT_SLUG.to_owned(),
        }),
        dispatch_delivery: Arc::new(DispatchDeliveryUseCase {
            session_repo: session_repo.clone(),
            outbox_repo: outbox_repo.clone(),
            outbox_notify: outbox_notify.clone(),
            public_base_url: base_url,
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
            session_repo,
        }),
        heartbeat_service: Arc::new(HeartbeatService {
            event_repo,
            outbox_repo,
            outbox_notify,
        }),
    });

    (state, auth_service)
}
