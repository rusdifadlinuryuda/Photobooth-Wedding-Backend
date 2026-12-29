use std::fmt;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::errors::DomainError;

/// E.164 phone number normalized for Indonesian mobile prefixes (`08...` / `8...` -> `+62...`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(transparent)]
pub struct PhoneE164(String);

impl PhoneE164 {
    pub fn parse_indonesian(raw: &str) -> Result<Self, DomainError> {
        let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.len() < 9 || digits.len() > 15 {
            return Err(DomainError::InvalidPhone(raw.to_owned()));
        }

        let normalized = if digits.starts_with("62") {
            digits
        } else if let Some(rest) = digits.strip_prefix('0') {
            format!("62{rest}")
        } else if digits.starts_with('8') {
            format!("62{digits}")
        } else {
            digits
        };

        Ok(Self(format!("+{normalized}")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn digits_only(&self) -> &str {
        self.0.trim_start_matches('+')
    }

    pub fn masked(&self) -> String {
        let len = self.0.len();
        if len <= 6 {
            return "***".to_owned();
        }
        format!("{}****{}", &self.0[..4], &self.0[len - 3..])
    }
}

impl fmt::Display for PhoneE164 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
