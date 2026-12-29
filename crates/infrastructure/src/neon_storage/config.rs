use domain::errors::DomainError;
use secrecy::SecretString;

use super::sigv4::encode_s3_path;

/// S3-compatible configuration for Neon Object Storage (path-style + AWS SigV4).
#[derive(Debug, Clone)]
pub struct NeonStorageConfig {
    pub endpoint_url: String,
    pub region: String,
    pub bucket: String,
    pub access_key_id: SecretString,
    pub secret_access_key: SecretString,
    pub upload_expires_secs: u64,
    pub download_expires_secs: u64,
}

impl NeonStorageConfig {
    pub fn new(
        endpoint_url: String,
        region: String,
        bucket: String,
        access_key_id: SecretString,
        secret_access_key: SecretString,
    ) -> Self {
        Self {
            endpoint_url: endpoint_url.trim_end_matches('/').to_owned(),
            region,
            bucket,
            access_key_id,
            secret_access_key,
            upload_expires_secs: 900,
            download_expires_secs: 3_600,
        }
    }

    pub fn endpoint_host(&self) -> Result<String, DomainError> {
        let stripped = self
            .endpoint_url
            .strip_prefix("https://")
            .or_else(|| self.endpoint_url.strip_prefix("http://"))
            .unwrap_or(&self.endpoint_url);
        let host = stripped
            .split('/')
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| DomainError::StorageError("Invalid AWS_ENDPOINT_URL_S3".to_owned()))?;
        Ok(host.to_owned())
    }

    pub fn canonical_uri(&self, object_key: &str) -> String {
        let clean_key = object_key.trim_start_matches('/');
        format!("/{}/{}", self.bucket, encode_s3_path(clean_key))
    }

    pub fn object_url(&self, object_key: &str) -> String {
        let base = self.endpoint_url.trim_end_matches('/');
        format!("{base}{}", self.canonical_uri(object_key))
    }
}
