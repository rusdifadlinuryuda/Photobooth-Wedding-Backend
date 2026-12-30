use domain::entities::{
    AssetKind, CaptureMode, DeliveryChannel, DeliveryStatus, ModerationStatus, OutboxJobStatus,
    OutboxJobType, PrinterHealthStatus, SessionStatus, TemplateCategory, VenueTheme,
};
use infrastructure::postgres::NeonPoolConfig;
use infrastructure::postgres::mappers::enums::{
    asset_kind_to_str, delivery_channel_to_str, delivery_status_to_str, moderation_status_to_str,
    parse_asset_kind, parse_capture_mode, parse_delivery_channel, parse_delivery_status,
    parse_moderation_status, parse_outbox_job_status, parse_outbox_job_type, parse_printer_status,
    parse_session_status, parse_template_category, parse_venue_theme, printer_status_to_str,
    session_status_to_str, template_category_to_str,
};
use secrecy::SecretString;

#[test]
fn neon_pool_defaults_allow_scale_to_zero_and_pgbouncer_compatibility() {
    let cfg = NeonPoolConfig::for_serverless(SecretString::from(
        "postgres://user:pass@ep-demo-pooler.ap-southeast-1.aws.neon.tech/neondb?sslmode=require"
            .to_owned(),
    ));
    assert_eq!(cfg.min_connections, 0);
    assert_eq!(cfg.max_connections, 8);
    assert_eq!(cfg.statement_cache_capacity, 0);
    assert_eq!(cfg.idle_timeout_secs, 120);
    assert_eq!(cfg.acquire_timeout_secs, 10);
}

#[test]
fn postgres_enum_mappers_round_trip_cleanly() {
    for theme in [VenueTheme::IvoryAtelier, VenueTheme::BallroomNocturne] {
        assert_eq!(parse_venue_theme(theme.as_str()).unwrap(), theme);
    }

    for cat in [
        TemplateCategory::ClassicLuxury,
        TemplateCategory::EditorialPrint,
        TemplateCategory::HeritageBotanical,
        TemplateCategory::AnalogInstant,
        TemplateCategory::ModernFun,
    ] {
        assert_eq!(
            parse_template_category(template_category_to_str(cat)).unwrap(),
            cat
        );
    }

    for mode in [
        CaptureMode::Strip2x6,
        CaptureMode::Postcard4r,
        CaptureMode::BoomerangGif,
        CaptureMode::VideoGreeting,
    ] {
        assert_eq!(parse_capture_mode(mode.as_db_str()).unwrap(), mode);
    }

    for status in [
        SessionStatus::PendingUpload,
        SessionStatus::Ready,
        SessionStatus::Failed,
    ] {
        assert_eq!(
            parse_session_status(session_status_to_str(status)).unwrap(),
            status
        );
    }

    for mod_status in [
        ModerationStatus::Approved,
        ModerationStatus::HiddenByGuest,
        ModerationStatus::HiddenByAdmin,
    ] {
        assert_eq!(
            parse_moderation_status(moderation_status_to_str(mod_status)).unwrap(),
            mod_status
        );
    }

    for kind in [
        AssetKind::CompositeSocialWebp,
        AssetKind::CompositePrint300Dpi,
        AssetKind::BoomerangGif,
        AssetKind::VideoGreeting,
        AssetKind::VoiceNoteAudio,
    ] {
        assert_eq!(parse_asset_kind(asset_kind_to_str(kind)).unwrap(), kind);
    }

    for ch in [DeliveryChannel::Email, DeliveryChannel::WhatsappLink] {
        assert_eq!(
            parse_delivery_channel(delivery_channel_to_str(ch)).unwrap(),
            ch
        );
    }

    for ds in [
        DeliveryStatus::Queued,
        DeliveryStatus::Sent,
        DeliveryStatus::Failed,
        DeliveryStatus::Purged,
    ] {
        assert_eq!(
            parse_delivery_status(delivery_status_to_str(ds)).unwrap(),
            ds
        );
    }

    for jt in [
        OutboxJobType::SendEmail,
        OutboxJobType::TelegramAlert,
        OutboxJobType::CloudinaryDelete,
    ] {
        assert_eq!(parse_outbox_job_type(jt.as_str()).unwrap(), jt);
    }

    for (raw, expected) in [
        ("PENDING", OutboxJobStatus::Pending),
        ("PROCESSING", OutboxJobStatus::Processing),
        ("DONE", OutboxJobStatus::Done),
        ("DEAD", OutboxJobStatus::Dead),
    ] {
        assert_eq!(parse_outbox_job_status(raw).unwrap(), expected);
    }

    for ps in [
        PrinterHealthStatus::Ready,
        PrinterHealthStatus::Printing,
        PrinterHealthStatus::PaperLow,
        PrinterHealthStatus::PaperEmpty,
        PrinterHealthStatus::Offline,
        PrinterHealthStatus::Error,
    ] {
        assert_eq!(parse_printer_status(printer_status_to_str(ps)).unwrap(), ps);
    }

    assert!(parse_capture_mode("unknown").is_err());
    assert!(parse_asset_kind("RAW_SLOT").is_err());
}
