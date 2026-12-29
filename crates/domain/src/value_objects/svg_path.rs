use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::errors::DomainError;

pub const MAX_SVG_PATH_BYTES: usize = 16_384;

/// Strictly allowlists vector SVG path commands (`M, L, Q, C, Z`) and numeric coordinates.
static SAFE_SVG_PATH_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[MLQCZmlqcz0-9.,+\-\s]+$").expect("valid SVG path allowlist regex")
});

/// XSS-safe guest signature vector path persisted for Live Wall & Askama SSR rendering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(transparent)]
pub struct SanitizedSvgPath(String);

impl SanitizedSvgPath {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DomainError::UnsafeSvgPath("empty path".to_owned()));
        }
        if trimmed.len() > MAX_SVG_PATH_BYTES {
            return Err(DomainError::UnsafeSvgPath(format!(
                "exceeds {MAX_SVG_PATH_BYTES} bytes"
            )));
        }
        if !SAFE_SVG_PATH_RE.is_match(trimmed) {
            return Err(DomainError::UnsafeSvgPath(
                "contains disallowed characters or tags".to_owned(),
            ));
        }
        if !trimmed.starts_with(['M', 'm']) {
            return Err(DomainError::UnsafeSvgPath(
                "must start with moveto command (M)".to_owned(),
            ));
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
