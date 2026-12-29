use std::sync::Arc;

use domain::errors::DomainError;
use domain::ports::{CachePort, MediaStoragePort};

use crate::dto::{CloudinaryWebhookPayload, WebhookAckResponse};

pub struct HandleMediaWebhookUseCase {
    pub media_storage: Arc<dyn MediaStoragePort>,
    pub cache: Arc<dyn CachePort>,
}

impl HandleMediaWebhookUseCase {
    pub async fn execute(
        &self,
        raw_body: &[u8],
        timestamp: &str,
        provided_signature: &str,
    ) -> Result<WebhookAckResponse, DomainError> {
        if !self
            .media_storage
            .verify_webhook_signature(raw_body, timestamp, provided_signature)
        {
            return Err(DomainError::Unauthorized(
                "Invalid Cloudinary webhook signature".to_owned(),
            ));
        }

        let payload: CloudinaryWebhookPayload = serde_json::from_slice(raw_body)
            .map_err(|e| DomainError::ValidationError(format!("Malformed webhook JSON: {e}")))?;

        // Expected format: `{event_slug}/sessions/{SHORT_CODE}/{kind}`
        if let Some(public_id) = payload.public_id.as_deref() {
            let parts: Vec<&str> = public_id.split('/').collect();
            if parts.len() >= 3 && parts[1] == "sessions" {
                self.cache
                    .invalidate(&format!("gallery:{}", parts[2].to_ascii_uppercase()))
                    .await;
            }
        }

        Ok(WebhookAckResponse {
            accepted: true,
            public_id: payload.public_id,
        })
    }
}
