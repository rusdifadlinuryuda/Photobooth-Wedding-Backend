use domain::entities::{
    CaptureMode, GuestWish, KioskHeartbeat, ModerationStatus, PhotoSession, PrinterHealthStatus,
    SessionStatus,
};
use domain::value_objects::{AccessToken, EmailAddress, PhoneE164, SanitizedSvgPath, ShortCode};
use time::OffsetDateTime;
use uuid::Uuid;

#[test]
fn short_code_validates_and_rejects_ambiguous_chars() {
    let valid = ShortCode::parse("rr-482a").expect("valid code");
    assert_eq!(valid.as_str(), "RR-482A");

    assert!(ShortCode::parse("RR-0OIL").is_err());
    assert!(ShortCode::parse("BAD").is_err());

    let generated = ShortCode::generate_with_prefix("RR").expect("generated");
    assert!(generated.as_str().starts_with("RR-"));
    assert_eq!(generated.as_str().len(), 7);
}

#[test]
fn email_masks_local_part_for_privacy() {
    let email = EmailAddress::parse("  Rusdi.Bride@Gmail.com ").expect("valid email");
    assert_eq!(email.as_str(), "rusdi.bride@gmail.com");
    assert_eq!(email.masked(), "r***@gmail.com");
    assert!(EmailAddress::parse("not-an-email").is_err());
}

#[test]
fn phone_normalizes_indonesian_prefixes_to_e164() {
    let p1 = PhoneE164::parse_indonesian("0812-3456-7890").expect("valid phone");
    assert_eq!(p1.as_str(), "+6281234567890");
    assert_eq!(p1.digits_only(), "6281234567890");

    let p2 = PhoneE164::parse_indonesian("81311112222").expect("valid phone");
    assert_eq!(p2.as_str(), "+6281311112222");

    assert!(PhoneE164::parse_indonesian("123").is_err());
}

#[test]
fn svg_path_sanitizer_blocks_xss_payloads() {
    let safe = SanitizedSvgPath::parse("M 10 20 Q 15 30, 40 50 L 60 70 Z").expect("safe path");
    assert!(safe.as_str().starts_with('M'));

    assert!(SanitizedSvgPath::parse("<script>alert(1)</script>").is_err());
    assert!(SanitizedSvgPath::parse("M 10 20 onload=alert(1)").is_err());
    assert!(SanitizedSvgPath::parse("L 10 20").is_err());
}

#[test]
fn guest_wish_text_strips_angle_brackets_and_normalizes_whitespace() {
    let cleaned = GuestWish::sanitize_text("  Selamat <b>Rusdi</b>\n& Risa!  ", 80);
    assert_eq!(cleaned.as_deref(), Some("Selamat bRusdi/b & Risa!"));
    assert_eq!(GuestWish::sanitize_text("   ", 80), None);
}

#[test]
fn photo_session_live_wall_visibility_enforces_consent_and_moderation() {
    let now = OffsetDateTime::now_utc();
    let mut session = PhotoSession {
        id: Uuid::now_v7(),
        event_id: Uuid::now_v7(),
        kiosk_device_id: "kiosk-01".to_owned(),
        short_code: ShortCode::parse("RR-482A").expect("code"),
        access_token: AccessToken::generate(),
        guest_name: Some("Budi Santoso".to_owned()),
        capture_mode: CaptureMode::Strip2x6,
        template_id: Some("rr-ivory-gold-strip-01".to_owned()),
        filter_id: "warm-ivory-film".to_owned(),
        status: SessionStatus::Ready,
        moderation_status: ModerationStatus::Approved,
        allow_live_wall: true,
        print_copies_requested: 2,
        print_status: "PRINTED".to_owned(),
        guest_wish_text: Some("Bahagia selalu!".to_owned()),
        signature_svg_path: None,
        captured_at: now,
        synced_at: now,
        download_count: 0,
    };

    assert!(session.is_visible_on_live_wall());
    session.allow_live_wall = false;
    assert!(!session.is_visible_on_live_wall());
    session.allow_live_wall = true;
    session.moderation_status = ModerationStatus::HiddenByAdmin;
    assert!(!session.is_visible_on_live_wall());
}

#[test]
fn heartbeat_triggers_paper_and_sync_alerts() {
    let hb = KioskHeartbeat {
        kiosk_device_id: "kiosk-01".to_owned(),
        event_id: Uuid::now_v7(),
        printer_status: PrinterHealthStatus::Ready,
        paper_remaining: 18,
        camera_connected: true,
        pending_sync_count: 16,
        avg_fps: 59.4,
        storage_used_pct: 12.5,
        last_seen_at: OffsetDateTime::now_utc(),
    };

    assert!(hb.needs_paper_alert(20));
    assert!(hb.needs_sync_alert(15));
    assert!(!hb.needs_paper_alert(10));
}
