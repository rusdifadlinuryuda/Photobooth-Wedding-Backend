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
    pub guest_name: Option<String>,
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

/// Converts a guest display name into a URL- and S3-safe lowercase slug (max 48 chars).
pub fn slugify_guest_name(raw: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = true;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && (ch.is_whitespace() || ch == '-' || ch == '_' || ch == '.') {
            slug.push('-');
            last_dash = true;
        }
        if slug.len() >= 48 {
            break;
        }
    }
    slug.trim_matches('-').to_owned()
}

/// Normalizes an optional file extension to a safe allow-listed extension.
pub fn normalize_media_extension(kind: AssetKind, format_override: Option<&str>) -> &'static str {
    match format_override
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .as_deref()
    {
        Some("webp") => "webp",
        Some("jpg") | Some("jpeg") => "jpg",
        Some("png") => "png",
        Some("gif") => "gif",
        Some("mp4") => "mp4",
        Some("webm") => "webm",
        Some("m4a") => "m4a",
        Some("ogg") => "ogg",
        Some("mp3") => "mp3",
        Some("wav") => "wav",
        _ => kind.default_extension(),
    }
}

/// Builds a unified, guest-named folder and object key so photos and voice notes sit together.
/// Example: `rusdi-risa-2026/guests/budi-santoso-RR-482A/budi-santoso-voice-note.webm`.
pub fn build_guest_object_key(
    event_slug: &str,
    short_code: &str,
    guest_name: Option<&str>,
    kind: AssetKind,
    format_override: Option<&str>,
) -> (String, String) {
    let ext = normalize_media_extension(kind, format_override);
    let slug = guest_name.map(slugify_guest_name).unwrap_or_default();
    let event = event_slug.trim().trim_matches('/');
    let code = short_code.trim();

    if !slug.is_empty() {
        let folder = format!("{event}/guests/{slug}-{code}");
        let key = format!("{folder}/{slug}-{}.{ext}", kind.cloudinary_suffix());
        (folder, key)
    } else {
        let folder = format!("{event}/sessions/{code}");
        let key = format!("{folder}/{}.{ext}", kind.cloudinary_suffix());
        (folder, key)
    }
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

    async fn put_object(
        &self,
        _object_key: &str,
        _bytes: Vec<u8>,
        _content_type: &str,
    ) -> Result<String, DomainError> {
        Err(DomainError::StorageError(
            "Direct put_object is not supported by this storage adapter".to_owned(),
        ))
    }

    async fn delete_asset(&self, public_id: &str, resource_type: &str) -> Result<(), DomainError>;
}
