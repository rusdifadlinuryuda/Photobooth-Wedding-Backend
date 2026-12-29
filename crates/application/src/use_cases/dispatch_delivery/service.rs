use std::sync::Arc;

use domain::entities::{
    DeliveryChannel, DeliveryRequest, DeliveryStatus, OutboxJobType, SessionStatus,
};
use domain::errors::DomainError;
use domain::ports::{OutboxRepository, SessionRepository};
use domain::value_objects::{EmailAddress, ShortCode};
use serde_json::json;
use time::OffsetDateTime;
use tokio::sync::Notify;
use uuid::Uuid;

use crate::dto::{DeliveryQueuedResponse, DispatchEmailCommand};

pub struct DispatchDeliveryUseCase {
    pub session_repo: Arc<dyn SessionRepository>,
    pub outbox_repo: Arc<dyn OutboxRepository>,
    pub outbox_notify: Arc<Notify>,
    pub public_base_url: String,
}

impl DispatchDeliveryUseCase {
    pub async fn execute(
        &self,
        cmd: DispatchEmailCommand,
    ) -> Result<DeliveryQueuedResponse, DomainError> {
        let short_code = ShortCode::parse(&cmd.short_code)?;
        let email = EmailAddress::parse(&cmd.email)?;

        let record = self
            .session_repo
            .find_by_short_code(&short_code)
            .await?
            .ok_or_else(|| DomainError::SessionNotFound(short_code.to_string()))?;

        if record.session.status != SessionStatus::Ready {
            return Err(DomainError::SessionNotReady(short_code.to_string()));
        }

        let request_id = Uuid::now_v7();
        let masked = email.masked();
        let delivery = DeliveryRequest {
            id: request_id,
            session_id: record.session.id,
            channel: DeliveryChannel::Email,
            recipient_masked: masked.clone(),
            recipient_ephemeral: Some(email.as_str().to_owned()),
            status: DeliveryStatus::Queued,
            provider_used: None,
            provider_msg_id: None,
            created_at: OffsetDateTime::now_utc(),
            sent_at: None,
        };

        self.outbox_repo.record_delivery_request(&delivery).await?;

        let share_url = format!(
            "{}/p/{}",
            self.public_base_url.trim_end_matches('/'),
            record.session.short_code
        );

        self.outbox_repo
            .enqueue(
                OutboxJobType::SendEmail,
                json!({
                    "deliveryRequestId": request_id,
                    "sessionId": record.session.id,
                    "shortCode": record.session.short_code.as_str(),
                    "recipientEmail": email.as_str(),
                    "shareUrl": share_url,
                }),
            )
            .await?;

        // Wake the in-process worker immediately (< 1ms).
        self.outbox_notify.notify_one();

        Ok(DeliveryQueuedResponse {
            request_id,
            status: DeliveryStatus::Queued,
            recipient_masked: masked,
        })
    }
}
