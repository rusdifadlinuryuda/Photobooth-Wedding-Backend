use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::value_objects::SanitizedSvgPath;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GuestWish {
    pub text: Option<String>,
    pub signature_svg_path: Option<SanitizedSvgPath>,
}

impl GuestWish {
    pub fn sanitize_text(raw: &str, max_chars: usize) -> Option<String> {
        let cleaned: String = raw
            .replace(['<', '>'], "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if cleaned.is_empty() {
            return None;
        }
        Some(cleaned.chars().take(max_chars).collect())
    }
}
