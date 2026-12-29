use domain::entities::AssetKind;
use domain::ports::SignUploadRequest;

use super::config::NeonStorageConfig;

pub fn extension_for_kind(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::CompositeSocialWebp => "webp",
        AssetKind::CompositePrint300Dpi => "jpg",
        AssetKind::BoomerangGif => "gif",
        AssetKind::VideoGreeting => "mp4",
    }
}

/// Builds deterministic, idempotent folder & object key inside the Neon bucket.
pub fn object_key_for_upload(req: &SignUploadRequest) -> (String, String) {
    let folder = format!("{}/sessions/{}", req.event_slug.trim(), req.short_code);
    let ext = extension_for_kind(req.kind);
    let key = format!("{folder}/{}.{ext}", req.kind.cloudinary_suffix());
    (folder, key)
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
