use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Constant-time SHA-256 verification of Cloudinary webhook notification signatures.
pub fn verify_cloudinary_signature(
    raw_body: &[u8],
    timestamp: &str,
    provided_signature: &str,
    api_secret: &SecretString,
) -> bool {
    let ts = timestamp.trim();
    let provided = provided_signature.trim().to_ascii_lowercase();
    if ts.is_empty() || provided.is_empty() {
        return false;
    }

    let mut hasher = Sha256::new();
    hasher.update(raw_body);
    hasher.update(ts.as_bytes());
    hasher.update(api_secret.expose_secret().as_bytes());
    let expected = hex::encode(hasher.finalize());

    if expected.len() != provided.len() {
        return false;
    }
    bool::from(expected.as_bytes().ct_eq(provided.as_bytes()))
}
