use std::sync::Arc;

use domain::entities::{AssetKind, OutboxJob, OutboxJobType};
use domain::ports::{
    AlertSeverity, EmailMessage, MailerPort, MediaStoragePort, NotifierPort, OpsAlert,
    SessionRepository,
};
use domain::value_objects::EmailAddress;

use super::payloads::{CloudinaryDeletePayload, SendEmailPayload, TelegramAlertPayload};
use crate::templates::{KeepsakeEmailTemplate, render_keepsake_email};

pub struct OutboxDispatchContext {
    pub session_repo: Arc<dyn SessionRepository>,
    pub media_storage: Arc<dyn MediaStoragePort>,
    pub mailer: Arc<dyn MailerPort>,
    pub notifier: Arc<dyn NotifierPort>,
    pub couple_names: String,
    pub hashtag: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobOutcome {
    Succeeded,
    RetryableError(String),
    PermanentError(String),
}

pub async fn dispatch_job(ctx: &OutboxDispatchContext, job: &OutboxJob) -> JobOutcome {
    match job.job_type {
        OutboxJobType::SendEmail => handle_send_email(ctx, job).await,
        OutboxJobType::TelegramAlert => handle_telegram_alert(ctx, job).await,
        OutboxJobType::CloudinaryDelete => handle_cloudinary_delete(ctx, job).await,
    }
}

async fn handle_send_email(ctx: &OutboxDispatchContext, job: &OutboxJob) -> JobOutcome {
    let payload: SendEmailPayload = match serde_json::from_value(job.payload.clone()) {
        Ok(p) => p,
        Err(e) => return JobOutcome::PermanentError(format!("Malformed SEND_EMAIL payload: {e}")),
    };

    let to = match EmailAddress::parse(&payload.recipient_email) {
        Ok(addr) => addr,
        Err(e) => return JobOutcome::PermanentError(format!("Invalid recipient email: {e}")),
    };

    let preview_image_url = match ctx.session_repo.find_by_id(payload.session_id).await {
        Ok(Some(record)) => record
            .assets
            .iter()
            .find(|a| a.kind == AssetKind::CompositeSocialWebp)
            .or_else(|| record.assets.first())
            .map(|a| ctx.media_storage.build_wall_thumbnail_url(&a.secure_url)),
        Ok(None) => None,
        Err(e) => {
            tracing::warn!(error = %e, session_id = %payload.session_id, "Preview lookup failed; sending without image");
            None
        }
    };

    let tpl = KeepsakeEmailTemplate {
        couple_names: ctx.couple_names.clone(),
        hashtag: ctx.hashtag.clone(),
        short_code: payload.short_code,
        share_url: payload.share_url,
        preview_image_url,
    };

    let (html_body, text_body) = match render_keepsake_email(&tpl) {
        Ok(bodies) => bodies,
        Err(e) => return JobOutcome::PermanentError(e.to_string()),
    };

    let message = EmailMessage {
        to,
        subject: format!("Foto Kenangan {} — {}", ctx.couple_names, tpl.short_code),
        html_body,
        text_body,
    };

    match ctx.mailer.send(&message).await {
        Ok(receipt) => {
            tracing::info!(
                job_id = %job.id,
                delivery_request_id = %payload.delivery_request_id,
                provider = %receipt.provider,
                message_id = %receipt.message_id,
                "Email keepsake dispatched"
            );
            JobOutcome::Succeeded
        }
        Err(e) => JobOutcome::RetryableError(e.to_string()),
    }
}

async fn handle_telegram_alert(ctx: &OutboxDispatchContext, job: &OutboxJob) -> JobOutcome {
    let payload: TelegramAlertPayload = match serde_json::from_value(job.payload.clone()) {
        Ok(p) => p,
        Err(e) => {
            return JobOutcome::PermanentError(format!("Malformed TELEGRAM_ALERT payload: {e}"));
        }
    };

    let severity = match payload.severity.trim().to_ascii_uppercase().as_str() {
        "CRITICAL" => AlertSeverity::Critical,
        "WARNING" => AlertSeverity::Warning,
        _ => AlertSeverity::Info,
    };

    let alert = OpsAlert {
        severity,
        title: payload.title,
        body: payload.body,
        kiosk_device_id: payload.kiosk_device_id,
    };

    match ctx.notifier.notify(&alert).await {
        Ok(()) => JobOutcome::Succeeded,
        Err(e) => JobOutcome::RetryableError(e.to_string()),
    }
}

async fn handle_cloudinary_delete(ctx: &OutboxDispatchContext, job: &OutboxJob) -> JobOutcome {
    let payload: CloudinaryDeletePayload = match serde_json::from_value(job.payload.clone()) {
        Ok(p) => p,
        Err(e) => {
            return JobOutcome::PermanentError(format!("Malformed CLOUDINARY_DELETE payload: {e}"));
        }
    };

    match ctx
        .media_storage
        .delete_asset(&payload.public_id, &payload.resource_type)
        .await
    {
        Ok(()) => JobOutcome::Succeeded,
        Err(e) => JobOutcome::RetryableError(e.to_string()),
    }
}
