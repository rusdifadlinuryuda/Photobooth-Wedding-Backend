use std::collections::BTreeMap;

use domain::errors::DomainError;
use hmac::{Hmac, Mac};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;

use super::config::NeonStorageConfig;

type HmacSha256 = Hmac<Sha256>;

const S3_SERVICE: &str = "s3";
const SIGV4_ALGO: &str = "AWS4-HMAC-SHA256";
const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";

#[derive(Debug, Clone)]
pub struct SignedRequestHeaders {
    pub authorization: String,
    pub amz_date: String,
    pub payload_sha256: String,
    pub host: String,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().into()
}

pub fn derive_signing_key(secret: &SecretString, date_stamp: &str, region: &str) -> [u8; 32] {
    let prefixed = format!("AWS4{}", secret.expose_secret());
    let k_date = hmac_sha256(prefixed.as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, S3_SERVICE.as_bytes());
    hmac_sha256(&k_service, b"aws4_request")
}

pub fn format_amz_timestamps(ts: OffsetDateTime) -> (String, String) {
    let date_stamp = format!("{:04}{:02}{:02}", ts.year(), u8::from(ts.month()), ts.day());
    let amz_date = format!(
        "{date_stamp}T{:02}{:02}{:02}Z",
        ts.hour(),
        ts.minute(),
        ts.second()
    );
    (amz_date, date_stamp)
}

/// RFC 3986 percent-encoding required by AWS Signature Version 4.
pub fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    out
}

pub fn encode_s3_path(path: &str) -> String {
    path.split('/')
        .map(encode_uri_component)
        .collect::<Vec<_>>()
        .join("/")
}

/// Generates a SigV4 path-style presigned URL (`PUT` upload or `GET` download).
pub fn presign_url(
    cfg: &NeonStorageConfig,
    method: &str,
    object_key: &str,
    extra_query: &[(&str, String)],
    expires_secs: u64,
    now: OffsetDateTime,
) -> Result<(String, String), DomainError> {
    let host = cfg.endpoint_host()?;
    let (amz_date, date_stamp) = format_amz_timestamps(now);
    let scope = format!("{date_stamp}/{}/{S3_SERVICE}/aws4_request", cfg.region);
    let credential = format!("{}/{scope}", cfg.access_key_id.expose_secret());
    let canonical_uri = cfg.canonical_uri(object_key);

    let mut query: BTreeMap<String, String> = BTreeMap::new();
    query.insert(
        encode_uri_component("X-Amz-Algorithm"),
        encode_uri_component(SIGV4_ALGO),
    );
    query.insert(
        encode_uri_component("X-Amz-Credential"),
        encode_uri_component(&credential),
    );
    query.insert(
        encode_uri_component("X-Amz-Date"),
        encode_uri_component(&amz_date),
    );
    query.insert(
        encode_uri_component("X-Amz-Expires"),
        expires_secs.to_string(),
    );
    query.insert(
        encode_uri_component("X-Amz-SignedHeaders"),
        "host".to_owned(),
    );
    for (k, v) in extra_query {
        query.insert(encode_uri_component(k), encode_uri_component(v));
    }

    let canonical_query = query
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");

    let canonical_request = format!(
        "{method}\n{canonical_uri}\n{canonical_query}\nhost:{host}\n\nhost\n{UNSIGNED_PAYLOAD}"
    );
    let string_to_sign = format!(
        "{SIGV4_ALGO}\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let signing_key = derive_signing_key(&cfg.secret_access_key, &date_stamp, &cfg.region);
    let signature = hex::encode(hmac_sha256(&signing_key, string_to_sign.as_bytes()));

    let base = cfg.endpoint_url.trim_end_matches('/');
    let url = format!("{base}{canonical_uri}?{canonical_query}&X-Amz-Signature={signature}");
    Ok((url, signature))
}

/// Computes SigV4 authorization headers for server-side S3 requests (`PUT`/`GET`/`DELETE`).
pub fn signed_headers(
    cfg: &NeonStorageConfig,
    method: &str,
    object_key: &str,
    payload: &[u8],
    now: OffsetDateTime,
) -> Result<SignedRequestHeaders, DomainError> {
    let host = cfg.endpoint_host()?;
    let (amz_date, date_stamp) = format_amz_timestamps(now);
    let scope = format!("{date_stamp}/{}/{S3_SERVICE}/aws4_request", cfg.region);
    let payload_sha256 = sha256_hex(payload);
    let canonical_uri = cfg.canonical_uri(object_key);

    let canonical_headers =
        format!("host:{host}\nx-amz-content-sha256:{payload_sha256}\nx-amz-date:{amz_date}\n");
    let signed_hdrs = "host;x-amz-content-sha256;x-amz-date";
    let canonical_request = format!(
        "{method}\n{canonical_uri}\n\n{canonical_headers}\n{signed_hdrs}\n{payload_sha256}"
    );

    let string_to_sign = format!(
        "{SIGV4_ALGO}\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let signing_key = derive_signing_key(&cfg.secret_access_key, &date_stamp, &cfg.region);
    let signature = hex::encode(hmac_sha256(&signing_key, string_to_sign.as_bytes()));

    let authorization = format!(
        "{SIGV4_ALGO} Credential={}/{scope}, SignedHeaders={signed_hdrs}, Signature={signature}",
        cfg.access_key_id.expose_secret()
    );

    Ok(SignedRequestHeaders {
        authorization,
        amz_date,
        payload_sha256,
        host,
    })
}
