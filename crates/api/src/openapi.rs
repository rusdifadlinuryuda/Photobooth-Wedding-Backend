use axum::routing::get;
use axum::{Json, Router};
use utoipa::openapi::security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};
use utoipa_scalar::{Scalar, Servable};

use crate::state::AppState;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "admin_jwt",
                SecurityScheme::Http(
                    HttpBuilder::new()
                        .scheme(HttpAuthScheme::Bearer)
                        .bearer_format("JWT")
                        .build(),
                ),
            );
            components.add_security_scheme(
                "kiosk_hmac",
                SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::new("X-Kiosk-Signature"))),
            );
        }
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Lumina Atelier Booth API — Rusdi & Risa Edition",
        version = "2.0.0",
        description = "Rust Hexagonal backend serving Kiosk sync, Cloudinary signed uploads, Askama SSR guest gallery, SSE/WS Live Wall, and WO admin console."
    ),
    modifiers(&SecurityAddon),
    paths(
        crate::handlers::health::handler::healthz,
        crate::handlers::health::handler::readyz,
        crate::handlers::templates::handler::get_event_config,
        crate::handlers::templates::handler::list_event_templates,
        crate::handlers::media::handler::sign_upload,
        crate::handlers::media::handler::cloudinary_webhook,
        crate::handlers::kiosk_sync::handler::sync_session,
        crate::handlers::kiosk_sync::handler::kiosk_heartbeat,
        crate::handlers::guest_upload::handler::upload_guest_media,
        crate::handlers::guest_upload::handler::sync_guest_session,
        crate::handlers::gallery_ssr::handler::guest_gallery_ssr,
        crate::handlers::gallery_api::handler::get_gallery_json,
        crate::handlers::gallery_api::handler::queue_gallery_email,
        crate::handlers::live_wall::handler::live_wall_snapshot,
        crate::handlers::live_wall::handler::live_wall_sse,
        crate::handlers::live_wall::handler::live_wall_ws,
        crate::handlers::admin::handler::admin_pin_login,
        crate::handlers::admin::handler::admin_dashboard,
        crate::handlers::admin::handler::moderate_session,
        crate::handlers::admin::handler::update_event_settings,
        crate::handlers::admin::handler::export_manifest,
    ),
    components(
        schemas(
            crate::error::ProblemDetails,
            crate::handlers::health::HealthResponse,
            crate::handlers::health::ReadinessResponse,
            crate::handlers::gallery_api::GalleryEmailBody,
            crate::handlers::live_wall::LiveWallSnapshotItem,
            crate::handlers::live_wall::LiveWallSnapshotResponse,
            application::dto::SyncAssetInput,
            application::dto::SyncSessionCommand,
            application::dto::SyncSessionResponse,
            crate::handlers::guest_upload::GuestMediaUploadResponse,
            application::dto::SignUploadCommand,
            application::dto::CloudinaryWebhookPayload,
            application::dto::WebhookAckResponse,
            application::dto::GuestAssetLink,
            application::dto::GuestGalleryView,
            application::dto::EventConfigResponse,
            application::dto::DeliveryQueuedResponse,
            application::dto::KioskHeartbeatCommand,
            application::dto::HeartbeatAckResponse,
            application::dto::PinLoginCommand,
            application::dto::PinLoginResponse,
            application::dto::ModerateSessionCommand,
            application::dto::UpdateEventSettingsCommand,
            application::dto::ExportManifestItem,
            application::dto::ExportManifestResponse,
            domain::ports::SignedUploadParams,
            domain::ports::DashboardAnalytics,
            domain::ports::TemplateUsageMetric,
            domain::entities::WeddingEvent,
            domain::entities::VenueTheme,
            domain::entities::TemplatePreset,
            domain::entities::TemplateCategory,
            domain::entities::PhotoSession,
            domain::entities::CaptureMode,
            domain::entities::SessionStatus,
            domain::entities::ModerationStatus,
            domain::entities::AssetKind,
            domain::entities::DeliveryStatus,
            domain::entities::KioskHeartbeat,
            domain::entities::PrinterHealthStatus,
        )
    ),
    tags(
        (name = "System", description = "Liveness and readiness probes"),
        (name = "Events", description = "Wedding event configuration & templates"),
        (name = "Media", description = "Cloudinary signed direct uploads & webhooks"),
        (name = "Kiosk", description = "HMAC-authenticated Kiosk sync & telemetry"),
        (name = "Guest Upload", description = "Mobile guest photo & voice note uploads"),
        (name = "Guest Gallery", description = "Askama SSR & JSON micro-gallery"),
        (name = "Live Wall", description = "Real-time 4K projector snapshot, SSE & WS"),
        (name = "Admin", description = "Wedding Organizer JWT console"),
    )
)]
pub struct ApiDoc;

async fn serve_openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

pub fn openapi_router() -> Router<AppState> {
    Router::new()
        .route("/openapi.json", get(serve_openapi_json))
        .merge(Scalar::with_url("/docs", ApiDoc::openapi()))
}
