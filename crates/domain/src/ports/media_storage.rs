use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::entities::AssetKind;
use crate::errors::DomainError;
use crate::value_objects::ShortCode;

#[derive(Debug, Clone)]
pub struct SignUploadRequest {
    pub event_slug: String,
    pub short_code: ShortCode,
    pub kind: AssetKind,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SignedUploadParams {
    pub upload_url: String,
    pub cloud_name: String,
    pub api_key: String,
    pub timestamp: i64,
    pub signature: String,
    pub folder: String,
    pub public_id: String,
    pub overwrite: bool,
    pub resource_type: String,
}

#[async_trait]
pub trait MediaStoragePort: Send + Sync {
    fn sign_upload(&self, req: &SignUploadRequest) -> Result<SignedUploadParams, DomainError>;

    fn verify_webhook_signature(
        &self,
        raw_body: &[u8],
        timestamp: &str,
        provided_signature: &str,
    ) -> bool;

    fn build_wall_thumbnail_url(&self, secure_url: &str) -> String;

    fn build_attachment_download_url(&self, secure_url: &str, filename: &str) -> String;

    async fn delete_asset(&self, public_id: &str, resource_type: &str) -> Result<(), DomainError>;
}
