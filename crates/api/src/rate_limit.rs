use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use governor::middleware::NoOpMiddleware;
use tower_governor::GovernorLayer;
use tower_governor::errors::GovernorError;
use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::key_extractor::KeyExtractor;

/// Extracts client IP cleanly behind Koyeb/Cloud Run/Render proxies and in `oneshot` tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmartClientIpKeyExtractor;

impl KeyExtractor for SmartClientIpKeyExtractor {
    type Key = String;

    fn extract<T>(&self, req: &Request<T>) -> Result<Self::Key, GovernorError> {
        if let Some(xff) = req
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            && let Some(first) = xff.split(',').next().map(str::trim)
            && !first.is_empty()
        {
            return Ok(first.to_owned());
        }

        if let Some(real_ip) = req
            .headers()
            .get("x-real-ip")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return Ok(real_ip.to_owned());
        }

        if let Some(ConnectInfo(addr)) = req.extensions().get::<ConnectInfo<SocketAddr>>() {
            return Ok(addr.ip().to_string());
        }

        Ok("local".to_owned())
    }
}

pub type AppGovernorLayer = GovernorLayer<SmartClientIpKeyExtractor, NoOpMiddleware, Body>;

pub fn build_governor_layer(per_second: u64, burst_size: u32) -> AppGovernorLayer {
    let config = Arc::new(
        GovernorConfigBuilder::default()
            .per_second(per_second.max(1))
            .burst_size(burst_size.max(1))
            .key_extractor(SmartClientIpKeyExtractor)
            .finish()
            .expect("valid governor config"),
    );
    GovernorLayer::new(config)
}

/// Strict brute-force shield for `POST /v1/admin/auth/pin` (5 attempts / 5 min / IP).
pub fn admin_pin_rate_limit_layer() -> AppGovernorLayer {
    build_governor_layer(60, 5)
}

/// Anti-spam shield for `POST /v1/gallery/{short_code}/email` (5 requests / min / IP).
pub fn guest_email_rate_limit_layer() -> AppGovernorLayer {
    build_governor_layer(12, 5)
}

/// Generous upload shield for mobile guest photo + voice note submissions.
pub fn guest_upload_rate_limit_layer() -> AppGovernorLayer {
    build_governor_layer(1, 30)
}
