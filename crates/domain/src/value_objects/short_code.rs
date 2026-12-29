use std::fmt;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::errors::DomainError;

/// Ambiguity-free alphabet matching the frontend `shortCodeGen.ts` contract (no 0, O, 1, I, L).
pub const SHORT_CODE_ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";

static SHORT_CODE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Z]{2,4}-[23456789ABCDEFGHJKMNPQRSTUVWXYZ]{4,6}$")
        .expect("valid short code regex")
});

/// Human-readable session identifier rendered beneath QR codes (e.g. `RR-482A`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(transparent)]
pub struct ShortCode(String);

impl ShortCode {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let normalized = raw.trim().to_ascii_uppercase();
        if SHORT_CODE_RE.is_match(&normalized) {
            Ok(Self(normalized))
        } else {
            Err(DomainError::InvalidShortCode(normalized))
        }
    }

    /// Generates a deterministic-length code derived from a fresh UUIDv7 byte slice.
    pub fn generate_with_prefix(prefix: &str) -> Result<Self, DomainError> {
        let clean_prefix = prefix.trim().to_ascii_uppercase();
        let id = Uuid::now_v7();
        let bytes = id.as_bytes();
        let mut suffix = String::with_capacity(4);
        for byte in &bytes[12..16] {
            let idx = (*byte as usize) % SHORT_CODE_ALPHABET.len();
            suffix.push(SHORT_CODE_ALPHABET[idx] as char);
        }
        Self::parse(&format!("{clean_prefix}-{suffix}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ShortCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
