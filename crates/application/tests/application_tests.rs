mod mock_ports;

use std::sync::Arc;

use application::LiveWallHub;
use application::dto::{
    DispatchEmailCommand, KioskHeartbeatCommand, SignUploadCommand, SyncAssetInput,
    SyncSessionCommand, UpdateEventSettingsCommand,
};
use application::use_cases::{
    AuthService, DispatchDeliveryUseCase, GetGuestGalleryUseCase, HandleMediaWebhookUseCase,
    HeartbeatService, ModerateSessionUseCase, SignMediaUploadUseCase, SyncSessionUseCase,
};
use domain::entities::{
    AssetKind, CaptureMode, ModerationStatus, PrinterHealthStatus, SessionStatus, VenueTheme,
    WeddingEvent,
};
use domain::events::LiveWallEvent;
use domain::ports::EventBusPort;
use mock_ports::{InMemoryStore, MockMediaStorage};
use secrecy::SecretString;
use time::{Date, Month, OffsetDateTime};
use tokio::sync::Notify;
use uuid::Uuid;

fn seed_store() -> (Arc<InMemoryStore>, WeddingEvent) {
    let store = Arc::new(InMemoryStore::default());
    let now = OffsetDateTime::now_utc();
    let event = WeddingEvent {
        id: Uuid::now_v7(),
        slug: "rusdi-risa-2026".to_owned(),
        couple_names: "Rusdi & Risa".to_owned(),
        event_date: Date::from_calendar_date(2026, Month::December, 29).expect("date"),
        venue_name: "Jakarta".to_owned(),
        hashtag: "#RusdiRisaForever".to_owned(),
        active_theme: VenueTheme::IvoryAtelier,
        max_print_copies: 2,
        live_wall_enabled: true,
        admin_pin_hash: AuthService::hash_pin("2912").expect("pin hash"),
        kiosk_secret_hash: "hash".to_owned(),
        retention_days: 30,
        config_json: serde_json::json!({}),
        created_at: now,
        updated_at: now,
    };
    store
        .events
        .lock()
        .expect("lock")
        .insert(event.slug.clone(), event.clone());
    (store, event)
}

#[tokio::test]
async fn sync_gallery_delivery_and_moderation_flow() {
    let (store, _event) = seed_store();
    let storage = Arc::new(MockMediaStorage);
    let hub = Arc::new(LiveWallHub::default());
    let notify = Arc::new(Notify::new());

    let sync_uc = SyncSessionUseCase {
        event_repo: store.clone(),
        session_repo: store.clone(),
        template_repo: store.clone(),
        media_storage: storage.clone(),
        cache: store.clone(),
        event_bus: hub.clone(),
        public_base_url: "https://booth.rusdirisa.id".to_owned(),
    };

    let sid = Uuid::now_v7();
    let resp = sync_uc
        .execute(SyncSessionCommand {
            id: sid,
            event_slug: "rusdi-risa-2026".to_owned(),
            kiosk_device_id: "kiosk-01".to_owned(),
            short_code: "RR-482A".to_owned(),
            guest_name: Some("Budi Santoso".to_owned()),
            capture_mode: CaptureMode::Strip2x6,
            template_id: Some("rr-ivory-gold-strip-01".to_owned()),
            filter_id: "warm-ivory-film".to_owned(),
            allow_live_wall: true,
            print_copies_requested: 2,
            print_status: "PRINTED".to_owned(),
            guest_wish_text: Some("Selamat Rusdi & Risa!".to_owned()),
            signature_svg_path: Some("M 10 10 L 40 40 Z".to_owned()),
            captured_at: OffsetDateTime::now_utc(),
            assets: vec![SyncAssetInput {
                kind: AssetKind::CompositeSocialWebp,
                cloudinary_public_id: "rusdi-risa-2026/sessions/RR-482A/social".to_owned(),
                cloudinary_asset_id: None,
                secure_url: "https://res.cloudinary.com/demo/image/upload/social.webp".to_owned(),
                format: "webp".to_owned(),
                width: 600,
                height: 1800,
                byte_size: 294_000,
                checksum_sha256: None,
            }],
        })
        .await
        .expect("sync ok");

    assert_eq!(resp.status, SessionStatus::Ready);
    assert!(resp.live_wall_broadcasted);
    assert_eq!(hub.recent_since("rusdi-risa-2026", 0).len(), 1);

    // Guest gallery lookup & caching
    let gallery_uc = GetGuestGalleryUseCase {
        event_repo: store.clone(),
        template_repo: store.clone(),
        session_repo: store.clone(),
        media_storage: storage.clone(),
        cache: store.clone(),
        public_base_url: "https://booth.rusdirisa.id".to_owned(),
        default_event_slug: "rusdi-risa-2026".to_owned(),
    };
    let view = gallery_uc
        .get_gallery("RR-482A", None)
        .await
        .expect("gallery ok");
    assert_eq!(view.short_code, "RR-482A");
    assert!(
        store
            .cache
            .lock()
            .expect("lock")
            .contains_key("gallery:RR-482A")
    );

    // Email delivery enqueues outbox with masked recipient
    let delivery_uc = DispatchDeliveryUseCase {
        session_repo: store.clone(),
        outbox_repo: store.clone(),
        outbox_notify: notify.clone(),
        public_base_url: "https://booth.rusdirisa.id".to_owned(),
    };
    let del = delivery_uc
        .execute(DispatchEmailCommand {
            short_code: "RR-482A".to_owned(),
            email: "tamu@gmail.com".to_owned(),
        })
        .await
        .expect("delivery ok");
    assert_eq!(del.recipient_masked, "t***@gmail.com");
    assert_eq!(store.outbox.lock().expect("lock").len(), 1);

    // Moderation purges cache and emits ModerationRevoked
    let mod_uc = ModerateSessionUseCase {
        session_repo: store.clone(),
        event_repo: store.clone(),
        cache: store.clone(),
        event_bus: hub.clone(),
    };
    mod_uc
        .set_moderation("rusdi-risa-2026", sid, ModerationStatus::HiddenByAdmin)
        .await
        .expect("moderation ok");
    assert!(
        !store
            .cache
            .lock()
            .expect("lock")
            .contains_key("gallery:RR-482A")
    );
    let latest = hub.recent_since("rusdi-risa-2026", 1);
    assert!(matches!(
        latest.first().map(|e| &e.payload),
        Some(LiveWallEvent::ModerationRevoked { .. })
    ));

    // Theme change broadcasts ThemeChanged
    mod_uc
        .update_event_settings(
            "rusdi-risa-2026",
            UpdateEventSettingsCommand {
                active_theme: Some(VenueTheme::BallroomNocturne),
                max_print_copies: None,
                live_wall_enabled: None,
                config_json: None,
            },
        )
        .await
        .expect("settings ok");
    assert_eq!(hub.recent_since("rusdi-risa-2026", 2).len(), 1);
}

#[tokio::test]
async fn sign_upload_enforces_size_limit_and_webhook_rejects_bad_sig() {
    let store = Arc::new(InMemoryStore::default());
    let storage = Arc::new(MockMediaStorage);

    let sign_uc = SignMediaUploadUseCase {
        media_storage: storage.clone(),
    };
    let ok = sign_uc
        .execute(SignUploadCommand {
            event_slug: "rusdi-risa-2026".to_owned(),
            short_code: "RR-482A".to_owned(),
            guest_name: Some("Budi Santoso".to_owned()),
            kind: AssetKind::CompositeSocialWebp,
            byte_size: Some(300_000),
        })
        .expect("sign ok");
    assert!(ok.overwrite);

    let too_big = sign_uc.execute(SignUploadCommand {
        event_slug: "rusdi-risa-2026".to_owned(),
        short_code: "RR-482A".to_owned(),
        guest_name: None,
        kind: AssetKind::CompositeSocialWebp,
        byte_size: Some(20 * 1024 * 1024),
    });
    assert!(too_big.is_err());

    let webhook_uc = HandleMediaWebhookUseCase {
        media_storage: storage,
        cache: store,
    };
    let rejected = webhook_uc.execute(b"{}", "12345", "bad-sig").await;
    assert!(rejected.is_err());
    let accepted = webhook_uc
        .execute(
            br#"{"public_id":"rusdi-risa-2026/sessions/RR-482A/social"}"#,
            "12345",
            "valid-sig",
        )
        .await
        .expect("valid webhook");
    assert!(accepted.accepted);
}

#[tokio::test]
async fn heartbeat_enqueues_telegram_alerts_and_auth_verifies_crypto() {
    let (store, event) = seed_store();
    let hb_uc = HeartbeatService {
        event_repo: store.clone(),
        outbox_repo: store.clone(),
        outbox_notify: Arc::new(Notify::new()),
    };

    let ack = hb_uc
        .execute(KioskHeartbeatCommand {
            event_slug: "rusdi-risa-2026".to_owned(),
            kiosk_device_id: "kiosk-01".to_owned(),
            printer_status: PrinterHealthStatus::PaperLow,
            paper_remaining: 12,
            camera_connected: false,
            pending_sync_count: 18,
            avg_fps: 58.5,
            storage_used_pct: 40.0,
        })
        .await
        .expect("hb ok");
    assert_eq!(ack.alerts_triggered, 3);

    // Auth Service: Argon2id, JWT, HMAC-SHA256
    assert!(AuthService::verify_pin("2912", &event.admin_pin_hash));
    assert!(!AuthService::verify_pin("9999", &event.admin_pin_hash));

    let auth = AuthService::new(
        SecretString::from("super-secret-jwt-key-at-least-32-chars"),
        SecretString::from("kiosk-shared-hmac-secret"),
    );
    let (jwt, ttl) = auth
        .issue_admin_jwt(event.id, &event.slug)
        .expect("jwt issued");
    assert!(ttl > 0);
    let claims = auth.verify_admin_jwt(&jwt).expect("jwt valid");
    assert_eq!(claims.role, "wo_admin");

    let ts = OffsetDateTime::now_utc().unix_timestamp();
    let body = br#"{"hello":"world"}"#;
    let sig = auth.sign_kiosk_request("kiosk-01", ts, body);
    assert!(auth.verify_kiosk_hmac("kiosk-01", ts, body, &sig).is_ok());
    assert!(
        auth.verify_kiosk_hmac("kiosk-01", ts, b"tampered", &sig)
            .is_err()
    );
    assert!(
        auth.verify_kiosk_hmac("kiosk-01", ts - 999, body, &sig)
            .is_err()
    );
}
