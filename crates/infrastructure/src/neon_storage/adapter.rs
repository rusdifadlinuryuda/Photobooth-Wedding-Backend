use async_trait::async_trait;
use domain::errors::DomainError;
use domain::ports::{MediaStoragePort, SignUploadRequest, SignedUploadParams};
use hmac::{Hmac, Mac};
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HOST};
use secrecy::ExposeSecret;
use sha2::Sha256;
use subtle::ConstantTimeEq;
use time::OffsetDateTime;

use super::config::NeonStorageConfig;
use super::key_builder::{extract_key_from_ref, object_key_for_upload, sanitize_download_filename};
use super::sigv4::{presign_url, signed_headers};

type HmacSha256 = Hmac<Sha256>;

/// S3-compatible Neon Object Storage adapter using pure-Rust AWS SigV4 path-style signing.
pub struct NeonObjectStorageAdapter {
    config: NeonStorageConfig,
    http: reqwest::Client,
}

impl NeonObjectStorageAdapter {
    pub fn new(config: NeonStorageConfig, http: reqwest::Client) -> Self {
        Self { config, http }
    }

    pub fn config(&self) -> &NeonStorageConfig {
        &self.config
    }

    /// Uploads raw bytes directly from the backend using SigV4-signed HTTP `PUT`.
    pub async fn put_object(
        &self,
        object_key: &str,
        bytes: Vec<u8>,
        content_type: &str,
    ) -> Result<String, DomainError> {
        let now = OffsetDateTime::now_utc();
        let headers = signed_headers(&self.config, "PUT", object_key, &bytes, now)?;
        let url = self.config.object_url(object_key);

        let response = self
            .http
            .put(&url)
            .header(HOST, headers.host)
            .header(AUTHORIZATION, headers.authorization)
            .header("x-amz-date", headers.amz_date)
            .header("x-amz-content-sha256", headers.payload_sha256)
            .header(CONTENT_TYPE, content_type)
            .body(bytes)
            .send()
            .await
            .map_err(|e| DomainError::StorageError(format!("Neon S3 PUT failed: {e}")))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(DomainError::StorageError(format!(
                "Neon S3 PUT HTTP {status}: {body}"
            )));
        }

        Ok(url)
    }

    /// Downloads raw object bytes directly using SigV4-signed HTTP `GET`.
    pub async fn get_object_bytes(&self, object_key: &str) -> Result<Vec<u8>, DomainError> {
        let now = OffsetDateTime::now_utc();
        let headers = signed_headers(&self.config, "GET", object_key, &[], now)?;
        let url = self.config.object_url(object_key);

        let response = self
            .http
            .get(&url)
            .header(HOST, headers.host)
            .header(AUTHORIZATION, headers.authorization)
            .header("x-amz-date", headers.amz_date)
            .header("x-amz-content-sha256", headers.payload_sha256)
            .send()
            .await
            .map_err(|e| DomainError::StorageError(format!("Neon S3 GET failed: {e}")))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(DomainError::StorageError(format!(
                "Neon S3 GET HTTP {status}: {body}"
            )));
        }

        response
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| DomainError::StorageError(format!("Neon S3 body read failed: {e}")))
    }
}

#[async_trait]
impl MediaStoragePort for NeonObjectStorageAdapter {
    fn sign_upload(&self, req: &SignUploadRequest) -> Result<SignedUploadParams, DomainError> {
        let (folder, object_key) = object_key_for_upload(req);
        let now = OffsetDateTime::from_unix_timestamp(req.timestamp)
            .unwrap_or_else(|_| OffsetDateTime::now_utc());

        let (upload_url, signature) = presign_url(
            &self.config,
            "PUT",
            &object_key,
            &[],
            self.config.upload_expires_secs,
            now,
        )?;

        Ok(SignedUploadParams {
            upload_url,
            cloud_name: self.config.bucket.clone(),
            api_key: "neon-object-storage".to_owned(),
            timestamp: req.timestamp,
            signature,
            folder,
            public_id: object_key,
            overwrite: true,
            resource_type: req.kind.resource_type().to_owned(),
        })
    }

    fn verify_webhook_signature(
        &self,
        raw_body: &[u8],
        timestamp: &str,
        provided_signature: &str,
    ) -> bool {
        let ts = timestamp.trim();
        let provided = provided_signature.trim().to_ascii_lowercase();
        if ts.is_empty() || provided.is_empty() {
            return false;
        }
        let mut mac =
            HmacSha256::new_from_slice(self.config.secret_access_key.expose_secret().as_bytes())
                .expect("HMAC accepts any key length");
        mac.update(raw_body);
        mac.update(ts.as_bytes());
        let expected = hex::encode(mac.finalize().into_bytes());
        if expected.len() != provided.len() {
            return false;
        }
        bool::from(expected.as_bytes().ct_eq(provided.as_bytes()))
    }

    fn build_wall_thumbnail_url(&self, secure_url: &str) -> String {
        let Some(key) = extract_key_from_ref(&self.config, secure_url) else {
            return secure_url.to_owned();
        };
        presign_url(
            &self.config,
            "GET",
            &key,
            &[],
            self.config.download_expires_secs,
            OffsetDateTime::now_utc(),
        )
        .map(|(url, _)| url)
        .unwrap_or_else(|_| secure_url.to_owned())
    }

    fn build_attachment_download_url(&self, secure_url: &str, filename: &str) -> String {
        let Some(key) = extract_key_from_ref(&self.config, secure_url) else {
            return secure_url.to_owned();
        };
        let clean_name = sanitize_download_filename(filename);
        let disposition = format!("attachment; filename=\"{clean_name}\"");
        presign_url(
            &self.config,
            "GET",
            &key,
            &[("response-content-disposition", disposition)],
            self.config.download_expires_secs,
            OffsetDateTime::now_utc(),
        )
        .map(|(url, _)| url)
        .unwrap_or_else(|_| secure_url.to_owned())
    }

    async fn put_object(
        &self,
        object_key: &str,
        bytes: Vec<u8>,
        content_type: &str,
    ) -> Result<String, DomainError> {
        NeonObjectStorageAdapter::put_object(self, object_key, bytes, content_type).await
    }

    async fn delete_asset(&self, public_id: &str, _resource_type: &str) -> Result<(), DomainError> {
        let now = OffsetDateTime::now_utc();
        let headers = signed_headers(&self.config, "DELETE", public_id, &[], now)?;
        let url = self.config.object_url(public_id);

        let response = self
            .http
            .delete(&url)
            .header(HOST, headers.host)
            .header(AUTHORIZATION, headers.authorization)
            .header("x-amz-date", headers.amz_date)
            .header("x-amz-content-sha256", headers.payload_sha256)
            .send()
            .await
            .map_err(|e| DomainError::StorageError(format!("Neon S3 DELETE failed: {e}")))?;

        let status = response.status();
        if status.is_success() || status == StatusCode::NOT_FOUND {
            return Ok(());
        }

        let body = response.text().await.unwrap_or_default();
        Err(DomainError::StorageError(format!(
            "Neon S3 DELETE HTTP {status}: {body}"
        )))
    }
}
