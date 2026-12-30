use domain::entities::AssetKind;
use domain::ports::{SignUploadRequest, build_guest_object_key};

pub use domain::ports::{normalize_media_extension, slugify_guest_name};

use super::config::NeonStorageConfig;

pub fn extension_for_kind(kind: AssetKind) -> &'static str {
    kind.default_extension()
}

/// Builds deterministic, guest-named folder & object key inside the Neon bucket.
pub fn guest_object_key(
    event_slug: &str,
    short_code: &str,
    guest_name: Option<&str>,
    kind: AssetKind,
    format_override: Option<&str>,
) -> (String, String) {
    build_guest_object_key(event_slug, short_code, guest_name, kind, format_override)
}

/// Builds deterministic, idempotent folder & object key inside the Neon bucket.
pub fn object_key_for_upload(req: &SignUploadRequest) -> (String, String) {
    build_guest_object_key(
        &req.event_slug,
        req.short_code.as_str(),
        req.guest_name.as_deref(),
        req.kind,
        None,
    )
}

/// Extracts an object key from either a bare key or a Neon Object Storage path-style URL.
/// Returns `None` for external URLs (e.g., legacy Cloudinary assets) so they pass through.
pub fn extract_key_from_ref(cfg: &NeonStorageConfig, url_or_key: &str) -> Option<String> {
    let trimmed = url_or_key.trim();
    if trimmed.is_empty() {
        return None;
    }

    let prefix = format!("{}/{}/", cfg.endpoint_url.trim_end_matches('/'), cfg.bucket);
    if let Some(rest) = trimmed.strip_prefix(&prefix) {
        let without_query = rest.split('?').next().unwrap_or(rest);
        let clean = without_query.trim_start_matches('/');
        return (!clean.is_empty()).then(|| clean.to_owned());
    }

    if trimmed.contains("://") {
        return None;
    }

    let clean = trimmed.trim_start_matches('/');
    (!clean.is_empty()).then(|| clean.to_owned())
}

pub fn sanitize_download_filename(filename: &str) -> String {
    let clean: String = filename
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    if clean.is_empty() {
        "Rusdi-Risa-Photo.webp".to_owned()
    } else {
        clean
    }
}
