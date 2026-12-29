use async_trait::async_trait;
use domain::errors::DomainError;
use domain::ports::{MediaStoragePort, SignUploadRequest, SignedUploadParams};
use serde::Deserialize;
use serde_json::json;
use time::OffsetDateTime;

use super::config::CloudinaryConfig;
use super::signer::{build_signed_upload, sign_destroy};
use super::url_builder::{insert_attachment_download, insert_wall_thumbnail};
use super::webhook_verifier::verify_cloudinary_signature;

#[derive(Debug, Deserialize)]
struct DestroyResponse {
    result: Option<String>,
}

pub struct CloudinaryAdapter {
    config: CloudinaryConfig,
    http: reqwest::Client,
}

impl CloudinaryAdapter {
    pub fn new(config: CloudinaryConfig, http: reqwest::Client) -> Self {
        Self { config, http }
    }
}

#[async_trait]
impl MediaStoragePort for CloudinaryAdapter {
    fn sign_upload(&self, req: &SignUploadRequest) -> Result<SignedUploadParams, DomainError> {
        Ok(build_signed_upload(&self.config, req))
    }

    fn verify_webhook_signature(
        &self,
        raw_body: &[u8],
        timestamp: &str,
        provided_signature: &str,
    ) -> bool {
        verify_cloudinary_signature(
            raw_body,
            timestamp,
            provided_signature,
            &self.config.api_secret,
        )
    }

    fn build_wall_thumbnail_url(&self, secure_url: &str) -> String {
        insert_wall_thumbnail(secure_url, &self.config.wall_named_transform)
    }

    fn build_attachment_download_url(&self, secure_url: &str, filename: &str) -> String {
        insert_attachment_download(secure_url, filename)
    }

    async fn delete_asset(&self, public_id: &str, resource_type: &str) -> Result<(), DomainError> {
        let timestamp = OffsetDateTime::now_utc().unix_timestamp();
        let signature = sign_destroy(public_id, timestamp, &self.config.api_secret);
        let base = self.config.api_base_url.trim_end_matches('/');
        let url = format!("{base}/{}/{resource_type}/destroy", self.config.cloud_name);

        let response = self
            .http
            .post(&url)
            .json(&json!({
                "public_id": public_id,
                "api_key": self.config.api_key,
                "timestamp": timestamp,
                "signature": signature,
            }))
            .send()
            .await
            .map_err(|e| DomainError::StorageError(format!("Cloudinary request failed: {e}")))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|e| DomainError::StorageError(format!("Cloudinary body read failed: {e}")))?;

        if !status.is_success() {
            return Err(DomainError::StorageError(format!(
                "Cloudinary destroy HTTP {status}: {body}"
            )));
        }

        let parsed: DestroyResponse = serde_json::from_str(&body)
            .map_err(|e| DomainError::StorageError(format!("Malformed destroy response: {e}")))?;

        match parsed.result.as_deref() {
            Some("ok") | Some("not found") => Ok(()),
            other => Err(DomainError::StorageError(format!(
                "Unexpected Cloudinary destroy result: {other:?}"
            ))),
        }
    }
}
