use std::collections::BTreeMap;

use domain::ports::{SignUploadRequest, SignedUploadParams};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};

use super::config::CloudinaryConfig;

/// Generates a lowercase hex SHA-256 signature per Cloudinary Signed Upload API spec.
pub fn sign_params(params: &BTreeMap<&str, String>, api_secret: &SecretString) -> String {
    let mut canonical = String::new();
    for (idx, (key, value)) in params.iter().enumerate() {
        if idx > 0 {
            canonical.push('&');
        }
        canonical.push_str(key);
        canonical.push('=');
        canonical.push_str(value);
    }
    canonical.push_str(api_secret.expose_secret());

    let mut hasher = Sha256::new();
    hasher.update(canonical.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn build_signed_upload(cfg: &CloudinaryConfig, req: &SignUploadRequest) -> SignedUploadParams {
    let folder = format!("{}/sessions/{}", req.event_slug.trim(), req.short_code);
    let public_id = req.kind.cloudinary_suffix().to_owned();
    let resource_type = req.kind.resource_type().to_owned();
    let overwrite = true;

    let mut params = BTreeMap::new();
    params.insert("folder", folder.clone());
    params.insert("overwrite", "true".to_owned());
    params.insert("public_id", public_id.clone());
    params.insert("timestamp", req.timestamp.to_string());

    let signature = sign_params(&params, &cfg.api_secret);
    let base = cfg.api_base_url.trim_end_matches('/');
    let upload_url = format!("{base}/{}/{resource_type}/upload", cfg.cloud_name);

    SignedUploadParams {
        upload_url,
        cloud_name: cfg.cloud_name.clone(),
        api_key: cfg.api_key.clone(),
        timestamp: req.timestamp,
        signature,
        folder,
        public_id,
        overwrite,
        resource_type,
    }
}

pub fn sign_destroy(public_id: &str, timestamp: i64, api_secret: &SecretString) -> String {
    let mut params = BTreeMap::new();
    params.insert("public_id", public_id.to_owned());
    params.insert("timestamp", timestamp.to_string());
    sign_params(&params, api_secret)
}
