use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use domain::entities::{
    DeliveryRequest, EventSettingsPatch, KioskHeartbeat, MediaAsset, ModerationStatus, OutboxJob,
    OutboxJobStatus, OutboxJobType, PhotoSession, TemplatePreset, WeddingEvent,
};
use domain::errors::DomainError;
use domain::ports::{
    AnalyticsRepository, CachePort, DashboardAnalytics, EventRepository, MediaStoragePort,
    OutboxRepository, SessionRepository, SessionWithAssets, SignUploadRequest, SignedUploadParams,
    TemplateRepository,
};
use domain::value_objects::ShortCode;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Default, Clone)]
pub struct InMemoryStore {
    pub events: Arc<Mutex<HashMap<String, WeddingEvent>>>,
    pub sessions: Arc<Mutex<HashMap<Uuid, SessionWithAssets>>>,
    pub templates: Arc<Mutex<Vec<TemplatePreset>>>,
    pub outbox: Arc<Mutex<Vec<OutboxJob>>>,
    pub deliveries: Arc<Mutex<Vec<DeliveryRequest>>>,
    pub heartbeats: Arc<Mutex<Vec<KioskHeartbeat>>>,
    pub cache: Arc<Mutex<HashMap<String, String>>>,
}

#[async_trait]
impl EventRepository for InMemoryStore {
    async fn find_by_slug(&self, slug: &str) -> Result<Option<WeddingEvent>, DomainError> {
        Ok(self.events.lock().expect("lock").get(slug).cloned())
    }

    async fn update_settings(
        &self,
        slug: &str,
        patch: &EventSettingsPatch,
    ) -> Result<WeddingEvent, DomainError> {
        let mut map = self.events.lock().expect("lock");
        let event = map
            .get_mut(slug)
            .ok_or_else(|| DomainError::EventNotFound(slug.to_owned()))?;
        if let Some(theme) = patch.active_theme {
            event.active_theme = theme;
        }
        if let Some(max) = patch.max_print_copies {
            event.max_print_copies = max;
        }
        if let Some(wall) = patch.live_wall_enabled {
            event.live_wall_enabled = wall;
        }
        Ok(event.clone())
    }

    async fn upsert_heartbeat(&self, heartbeat: &KioskHeartbeat) -> Result<(), DomainError> {
        self.heartbeats
            .lock()
            .expect("lock")
            .push(heartbeat.clone());
        Ok(())
    }
}

#[async_trait]
impl SessionRepository for InMemoryStore {
    async fn upsert_session_with_assets(
        &self,
        session: &PhotoSession,
        assets: &[MediaAsset],
    ) -> Result<SessionWithAssets, DomainError> {
        let record = SessionWithAssets {
            session: session.clone(),
            assets: assets.to_vec(),
        };
        self.sessions
            .lock()
            .expect("lock")
            .insert(session.id, record.clone());
        Ok(record)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<SessionWithAssets>, DomainError> {
        Ok(self.sessions.lock().expect("lock").get(&id).cloned())
    }

    async fn find_by_short_code(
        &self,
        short_code: &ShortCode,
    ) -> Result<Option<SessionWithAssets>, DomainError> {
        Ok(self
            .sessions
            .lock()
            .expect("lock")
            .values()
            .find(|r| &r.session.short_code == short_code)
            .cloned())
    }

    async fn list_live_wall_snapshot(
        &self,
        event_id: Uuid,
        limit: i64,
    ) -> Result<Vec<SessionWithAssets>, DomainError> {
        Ok(self
            .sessions
            .lock()
            .expect("lock")
            .values()
            .filter(|r| r.session.event_id == event_id && r.session.is_visible_on_live_wall())
            .take(limit.max(0) as usize)
            .cloned()
            .collect())
    }

    async fn list_export_manifest(
        &self,
        event_id: Uuid,
    ) -> Result<Vec<SessionWithAssets>, DomainError> {
        Ok(self
            .sessions
            .lock()
            .expect("lock")
            .values()
            .filter(|r| r.session.event_id == event_id)
            .cloned()
            .collect())
    }

    async fn update_moderation(
        &self,
        session_id: Uuid,
        status: ModerationStatus,
    ) -> Result<PhotoSession, DomainError> {
        let mut map = self.sessions.lock().expect("lock");
        let rec = map
            .get_mut(&session_id)
            .ok_or_else(|| DomainError::SessionNotFound(session_id.to_string()))?;
        rec.session.moderation_status = status;
        Ok(rec.session.clone())
    }

    async fn increment_download_count(&self, session_id: Uuid) -> Result<(), DomainError> {
        if let Some(rec) = self.sessions.lock().expect("lock").get_mut(&session_id) {
            rec.session.download_count += 1;
        }
        Ok(())
    }
}

#[async_trait]
impl TemplateRepository for InMemoryStore {
    async fn list_by_event(&self, event_id: Uuid) -> Result<Vec<TemplatePreset>, DomainError> {
        Ok(self
            .templates
            .lock()
            .expect("lock")
            .iter()
            .filter(|t| t.event_id == event_id)
            .cloned()
            .collect())
    }

    async fn increment_usage(&self, template_id: &str) -> Result<(), DomainError> {
        if let Some(tpl) = self
            .templates
            .lock()
            .expect("lock")
            .iter_mut()
            .find(|t| t.id == template_id)
        {
            tpl.usage_count += 1;
        }
        Ok(())
    }
}

#[async_trait]
impl OutboxRepository for InMemoryStore {
    async fn enqueue(
        &self,
        job_type: OutboxJobType,
        payload: serde_json::Value,
    ) -> Result<OutboxJob, DomainError> {
        let now = OffsetDateTime::now_utc();
        let job = OutboxJob {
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
        };
        self.outbox.lock().expect("lock").push(job.clone());
        Ok(job)
    }

    async fn record_delivery_request(
        &self,
        request: &DeliveryRequest,
    ) -> Result<DeliveryRequest, DomainError> {
        self.deliveries.lock().expect("lock").push(request.clone());
        Ok(request.clone())
    }

    async fn claim_pending_batch(&self, limit: i64) -> Result<Vec<OutboxJob>, DomainError> {
        Ok(self
            .outbox
            .lock()
            .expect("lock")
            .iter()
            .filter(|j| j.status == OutboxJobStatus::Pending)
            .take(limit.max(0) as usize)
            .cloned()
            .collect())
    }

    async fn mark_done(&self, _job_id: Uuid) -> Result<(), DomainError> {
        Ok(())
    }

    async fn mark_retry(
        &self,
        _job_id: Uuid,
        _error: &str,
        _next_run_after: OffsetDateTime,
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

#[async_trait]
impl AnalyticsRepository for InMemoryStore {
    async fn get_dashboard(&self, event_id: Uuid) -> Result<DashboardAnalytics, DomainError> {
        let total_sessions = self.sessions.lock().expect("lock").len() as i64;
        Ok(DashboardAnalytics {
            event_id,
            total_sessions,
            ready_sessions: total_sessions,
            total_prints_requested: 2,
            total_downloads: 1,
            total_media_bytes: 300_000,
            estimated_cloudinary_credits: 0.05,
            top_templates: vec![],
            kiosks: self.heartbeats.lock().expect("lock").clone(),
        })
    }
}

#[async_trait]
impl CachePort for InMemoryStore {
    async fn get_string(&self, key: &str) -> Option<String> {
        self.cache.lock().expect("lock").get(key).cloned()
    }

    async fn set_string(&self, key: &str, value: String) {
        self.cache
            .lock()
            .expect("lock")
            .insert(key.to_owned(), value);
    }

    async fn invalidate(&self, key: &str) {
        self.cache.lock().expect("lock").remove(key);
    }

    async fn invalidate_prefix(&self, prefix: &str) {
        self.cache
            .lock()
            .expect("lock")
            .retain(|k, _| !k.starts_with(prefix));
    }
}

pub struct MockMediaStorage;

#[async_trait]
impl MediaStoragePort for MockMediaStorage {
    fn sign_upload(&self, req: &SignUploadRequest) -> Result<SignedUploadParams, DomainError> {
        let folder = format!("{}/sessions/{}", req.event_slug, req.short_code);
        let public_id = format!("{folder}/{}", req.kind.cloudinary_suffix());
        Ok(SignedUploadParams {
            upload_url: "https://api.cloudinary.com/v1_1/demo/image/upload".to_owned(),
            cloud_name: "demo".to_owned(),
            api_key: "key".to_owned(),
            timestamp: req.timestamp,
            signature: "mock-sig".to_owned(),
            folder,
            public_id,
            overwrite: true,
            resource_type: req.kind.resource_type().to_owned(),
        })
    }

    fn verify_webhook_signature(
        &self,
        _raw_body: &[u8],
        _timestamp: &str,
        provided_signature: &str,
    ) -> bool {
        provided_signature == "valid-sig"
    }

    fn build_wall_thumbnail_url(&self, secure_url: &str) -> String {
        format!("{secure_url}?t=rr_wall_thumb")
    }

    fn build_attachment_download_url(&self, secure_url: &str, filename: &str) -> String {
        format!("{secure_url}?fl_attachment={filename}")
    }

    async fn delete_asset(
        &self,
        _public_id: &str,
        _resource_type: &str,
    ) -> Result<(), DomainError> {
        Ok(())
    }
}
