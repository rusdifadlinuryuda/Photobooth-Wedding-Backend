use std::iter;
use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderName, HeaderValue, Method, Request, StatusCode, header};
use axum::routing::{get, patch, post};
use tower_http::compression::CompressionLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::request_id::{
    MakeRequestId, PropagateRequestIdLayer, RequestId, SetRequestIdLayer,
};
use tower_http::sensitive_headers::SetSensitiveRequestHeadersLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;
use uuid::Uuid;

use crate::handlers::{
    admin, gallery_api, gallery_ssr, guest_upload, health, kiosk_sync, live_wall, media, templates,
};
use crate::openapi::openapi_router;
use crate::rate_limit::{
    admin_pin_rate_limit_layer, guest_email_rate_limit_layer, guest_upload_rate_limit_layer,
};
use crate::state::AppState;

const MAX_REQUEST_BODY_BYTES: usize = 2 * 1024 * 1024;
const MAX_GUEST_UPLOAD_BYTES: usize = 15 * 1024 * 1024;
const REQUEST_TIMEOUT_SECS: u64 = 30;
const GUEST_UPLOAD_TIMEOUT_SECS: u64 = 60;

#[derive(Clone, Copy)]
struct UuidV7RequestId;

impl MakeRequestId for UuidV7RequestId {
    fn make_request_id<B>(&mut self, _request: &Request<B>) -> Option<RequestId> {
        let id = Uuid::now_v7().to_string();
        HeaderValue::from_str(&id).ok().map(RequestId::new)
    }
}

fn build_cors_layer(allowed_origins: &[String]) -> CorsLayer {
    let base = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::OPTIONS])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::HeaderName::from_static("x-kiosk-id"),
            header::HeaderName::from_static("x-kiosk-timestamp"),
            header::HeaderName::from_static("x-kiosk-signature"),
            header::HeaderName::from_static("last-event-id"),
        ]);

    if allowed_origins.is_empty() || allowed_origins.iter().any(|o| o == "*") {
        base.allow_origin(Any)
    } else {
        let origins: Vec<HeaderValue> = allowed_origins
            .iter()
            .filter_map(|o| HeaderValue::from_str(o).ok())
            .collect();
        base.allow_origin(origins)
    }
}

/// Composes the full Axum 0.8 router with Tower middleware, rate limits, SSE/WS, and OpenAPI 3.1.
pub fn build_router(state: AppState) -> Router {
    let pin_route = {
        let route = Router::new().route("/v1/admin/auth/pin", post(admin::admin_pin_login));
        if state.config.enable_rate_limits {
            route.layer(admin_pin_rate_limit_layer())
        } else {
            route
        }
    };

    let email_route = {
        let route = Router::new().route(
            "/v1/gallery/{short_code}/email",
            post(gallery_api::queue_gallery_email),
        );
        if state.config.enable_rate_limits {
            route.layer(guest_email_rate_limit_layer())
        } else {
            route
        }
    };

    let guest_upload_route = {
        let route = Router::new()
            .route(
                "/v1/guest/media/upload",
                post(guest_upload::upload_guest_media),
            )
            .layer(TimeoutLayer::with_status_code(
                StatusCode::REQUEST_TIMEOUT,
                Duration::from_secs(GUEST_UPLOAD_TIMEOUT_SECS),
            ))
            .layer(DefaultBodyLimit::max(MAX_GUEST_UPLOAD_BYTES));
        if state.config.enable_rate_limits {
            route.layer(guest_upload_rate_limit_layer())
        } else {
            route
        }
    };

    let guest_sync_route = {
        let route = Router::new().route(
            "/v1/guest/sessions/sync",
            post(guest_upload::sync_guest_session),
        );
        if state.config.enable_rate_limits {
            route.layer(guest_upload_rate_limit_layer())
        } else {
            route
        }
    };

    let rest_routes = Router::new()
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .route("/v1/events/{slug}/config", get(templates::get_event_config))
        .route(
            "/v1/events/{slug}/templates",
            get(templates::list_event_templates),
        )
        .route("/v1/media/sign-upload", post(media::sign_upload))
        .route("/v1/webhooks/cloudinary", post(media::cloudinary_webhook))
        .route("/v1/kiosk/sessions/sync", post(kiosk_sync::sync_session))
        .route("/v1/kiosk/heartbeat", post(kiosk_sync::kiosk_heartbeat))
        .route("/p/{short_code}", get(gallery_ssr::guest_gallery_ssr))
        .route(
            "/v1/gallery/{short_code}",
            get(gallery_api::get_gallery_json),
        )
        .route(
            "/v1/events/{slug}/live-wall/snapshot",
            get(live_wall::live_wall_snapshot),
        )
        .route("/v1/admin/dashboard", get(admin::admin_dashboard))
        .route(
            "/v1/admin/sessions/{id}/moderation",
            patch(admin::moderate_session),
        )
        .route(
            "/v1/admin/events/{slug}/settings",
            patch(admin::update_event_settings),
        )
        .route(
            "/v1/admin/events/{slug}/export-manifest",
            get(admin::export_manifest),
        )
        .merge(pin_route)
        .merge(email_route)
        .merge(guest_sync_route)
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(REQUEST_TIMEOUT_SECS),
        ))
        .layer(DefaultBodyLimit::max(MAX_REQUEST_BODY_BYTES));

    // SSE & WebSocket routes intentionally omit TimeoutLayer so displays stay connected.
    let realtime_routes = Router::new()
        .route(
            "/v1/events/{slug}/live-wall/stream",
            get(live_wall::live_wall_sse),
        )
        .route(
            "/v1/events/{slug}/live-wall/ws",
            get(live_wall::live_wall_ws),
        );

    let mut router = Router::new()
        .merge(rest_routes)
        .merge(guest_upload_route)
        .merge(realtime_routes);
    if state.config.enable_docs {
        router = router.merge(openapi_router());
    }

    let request_id_header = HeaderName::from_static("x-request-id");
    let cors = build_cors_layer(&state.config.allowed_origins);

    router
        .layer(CompressionLayer::new())
        .layer(cors)
        .layer(SetSensitiveRequestHeadersLayer::new(iter::once(
            header::AUTHORIZATION,
        )))
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::new(request_id_header.clone()))
        .layer(SetRequestIdLayer::new(request_id_header, UuidV7RequestId))
        .with_state(state)
}
