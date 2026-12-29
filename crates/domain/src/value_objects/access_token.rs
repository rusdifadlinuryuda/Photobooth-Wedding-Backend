use std::fmt;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::errors::DomainError;

static TOKEN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_-]{8,32}$").expect("valid access token regex"));

/// URL-safe anti-enumeration token appended to guest QR links (`?t=...`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(transparent)]
pub struct AccessToken(String);

impl AccessToken {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        if TOKEN_RE.is_match(trimmed) {
            Ok(Self(trimmed.to_owned()))
        } else {
            Err(DomainError::InvalidAccessToken)
        }
    }

    pub fn generate() -> Self {
        let id = Uuid::now_v7().simple().to_string();
        Self(id[id.len() - 12..].to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
