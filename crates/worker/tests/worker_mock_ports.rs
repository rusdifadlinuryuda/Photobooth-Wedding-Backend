use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use domain::entities::{
    DeliveryRequest, EventSettingsPatch, KioskHeartbeat, MediaAsset, ModerationStatus, OutboxJob,
    OutboxJobStatus, OutboxJobType, PhotoSession, WeddingEvent,
};
use domain::errors::DomainError;
use domain::ports::{
    EmailMessage, EmailReceipt, EventRepository, MailerPort, MediaStoragePort, NotifierPort,
    OpsAlert, OutboxRepository, SessionRepository, SessionWithAssets, SignUploadRequest,
    SignedUploadParams,
};
use domain::value_objects::ShortCode;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Default)]
pub struct MockOutboxRepo {
    pub jobs: Mutex<Vec<OutboxJob>>,
    pub deliveries: Mutex<Vec<DeliveryRequest>>,
    pub purged_count: Mutex<u64>,
}

#[async_trait]
impl OutboxRepository for MockOutboxRepo {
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
            max_attempts: 3,
            run_after: now - time::Duration::seconds(1),
            locked_at: None,
            last_error: None,
            created_at: now,
        };
        self.jobs.lock().unwrap().push(job.clone());
        Ok(job)
    }

    async fn record_delivery_request(
        &self,
        request: &DeliveryRequest,
    ) -> Result<DeliveryRequest, DomainError> {
        self.deliveries.lock().unwrap().push(request.clone());
        Ok(request.clone())
    }

    async fn claim_pending_batch(&self, limit: i64) -> Result<Vec<OutboxJob>, DomainError> {
        let now = OffsetDateTime::now_utc();
        let mut guard = self.jobs.lock().unwrap();
        let mut claimed = Vec::new();
        for job in guard.iter_mut() {
            if claimed.len() >= limit.max(0) as usize {
                break;
            }
            if job.status == OutboxJobStatus::Pending && job.run_after <= now {
                job.status = OutboxJobStatus::Processing;
                job.attempts += 1;
                job.locked_at = Some(now);
                claimed.push(job.clone());
            }
        }
        Ok(claimed)
    }

    async fn mark_done(&self, job_id: Uuid) -> Result<(), DomainError> {
        if let Some(j) = self
            .jobs
            .lock()
            .unwrap()
            .iter_mut()
            .find(|j| j.id == job_id)
        {
            j.status = OutboxJobStatus::Done;
            j.locked_at = None;
            j.last_error = None;
        }
        Ok(())
    }

    async fn mark_retry(
        &self,
        job_id: Uuid,
        error: &str,
        next_run_after: OffsetDateTime,
    ) -> Result<(), DomainError> {
        if let Some(j) = self
            .jobs
            .lock()
            .unwrap()
            .iter_mut()
            .find(|j| j.id == job_id)
        {
            j.status = OutboxJobStatus::Pending;
            j.locked_at = None;
            j.last_error = Some(error.to_owned());
            j.run_after = next_run_after;
        }
        Ok(())
    }

    async fn mark_dead(&self, job_id: Uuid, error: &str) -> Result<(), DomainError> {
        if let Some(j) = self
            .jobs
            .lock()
            .unwrap()
            .iter_mut()
            .find(|j| j.id == job_id)
        {
            j.status = OutboxJobStatus::Dead;
            j.locked_at = None;
            j.last_error = Some(error.to_owned());
        }
        Ok(())
    }

    async fn purge_expired_pii(&self, cutoff: OffsetDateTime) -> Result<u64, DomainError> {
        let mut count = 0u64;
        for d in self.deliveries.lock().unwrap().iter_mut() {
            if d.recipient_ephemeral.is_some() && d.created_at < cutoff {
                d.recipient_ephemeral = None;
                count += 1;
            }
        }
        *self.purged_count.lock().unwrap() += count;
        Ok(count)
    }
}

#[derive(Default)]
pub struct MockSessionRepo {
    pub sessions: Mutex<Vec<SessionWithAssets>>,
}

#[async_trait]
impl SessionRepository for MockSessionRepo {
    async fn upsert_session_with_assets(
        &self,
        session: &PhotoSession,
        assets: &[MediaAsset],
    ) -> Result<SessionWithAssets, DomainError> {
        let entry = SessionWithAssets {
            session: session.clone(),
            assets: assets.to_vec(),
        };
        self.sessions.lock().unwrap().push(entry.clone());
        Ok(entry)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<SessionWithAssets>, DomainError> {
        Ok(self
            .sessions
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
            .sessions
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
            .sessions
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.session.event_id == event_id)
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
        let mut guard = self.sessions.lock().unwrap();
        let found = guard
            .iter_mut()
            .find(|s| s.session.id == session_id)
            .ok_or_else(|| DomainError::SessionNotFound(session_id.to_string()))?;
        found.session.moderation_status = status;
        Ok(found.session.clone())
    }

    async fn increment_download_count(&self, _session_id: Uuid) -> Result<(), DomainError> {
        Ok(())
    }
}

#[derive(Default)]
pub struct MockEventRepo {
    pub events: Mutex<Vec<WeddingEvent>>,
}

#[async_trait]
impl EventRepository for MockEventRepo {
    async fn find_by_slug(&self, slug: &str) -> Result<Option<WeddingEvent>, DomainError> {
        Ok(self
            .events
            .lock()
            .unwrap()
            .iter()
            .find(|e| e.slug == slug)
            .cloned())
    }

    async fn update_settings(
        &self,
        slug: &str,
        _patch: &EventSettingsPatch,
    ) -> Result<WeddingEvent, DomainError> {
        self.find_by_slug(slug)
            .await?
            .ok_or_else(|| DomainError::EventNotFound(slug.to_owned()))
    }

    async fn upsert_heartbeat(&self, _heartbeat: &KioskHeartbeat) -> Result<(), DomainError> {
        Ok(())
    }
}

#[derive(Default)]
pub struct MockMediaStorage {
    pub deleted: Mutex<Vec<(String, String)>>,
}

#[async_trait]
impl MediaStoragePort for MockMediaStorage {
    fn sign_upload(&self, _req: &SignUploadRequest) -> Result<SignedUploadParams, DomainError> {
        Err(DomainError::StorageError("not used".to_owned()))
    }

    fn verify_webhook_signature(&self, _b: &[u8], _ts: &str, _sig: &str) -> bool {
        false
    }

    fn build_wall_thumbnail_url(&self, secure_url: &str) -> String {
        secure_url.replace("/upload/", "/upload/t_rr_wall_thumb/")
    }

    fn build_attachment_download_url(&self, secure_url: &str, _filename: &str) -> String {
        secure_url.to_owned()
    }

    async fn delete_asset(&self, public_id: &str, resource_type: &str) -> Result<(), DomainError> {
        self.deleted
            .lock()
            .unwrap()
            .push((public_id.to_owned(), resource_type.to_owned()));
        Ok(())
    }
}

#[derive(Default)]
pub struct MockMailer {
    pub sent: Mutex<Vec<EmailMessage>>,
    pub fail_next: AtomicBool,
}

#[async_trait]
impl MailerPort for MockMailer {
    async fn send(&self, message: &EmailMessage) -> Result<EmailReceipt, DomainError> {
        if self.fail_next.load(Ordering::Acquire) {
            return Err(DomainError::MailerError("transient failure".to_owned()));
        }
        self.sent.lock().unwrap().push(message.clone());
        Ok(EmailReceipt {
            provider: "brevo".to_owned(),
            message_id: "msg-1".to_owned(),
        })
    }
}

#[derive(Default)]
pub struct MockNotifier {
    pub alerts: Mutex<Vec<OpsAlert>>,
}

#[async_trait]
impl NotifierPort for MockNotifier {
    async fn notify(&self, alert: &OpsAlert) -> Result<(), DomainError> {
        self.alerts.lock().unwrap().push(alert.clone());
        Ok(())
    }
}
