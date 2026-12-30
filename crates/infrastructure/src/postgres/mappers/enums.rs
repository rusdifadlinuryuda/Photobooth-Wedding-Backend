use domain::entities::{
    AssetKind, CaptureMode, DeliveryChannel, DeliveryStatus, ModerationStatus, OutboxJobStatus,
    OutboxJobType, PrinterHealthStatus, SessionStatus, TemplateCategory, VenueTheme,
};
use domain::errors::DomainError;

pub fn map_sqlx_err(err: sqlx::Error) -> DomainError {
    DomainError::RepositoryError(err.to_string())
}

pub fn parse_venue_theme(raw: &str) -> Result<VenueTheme, DomainError> {
    match raw {
        "ivory-atelier" => Ok(VenueTheme::IvoryAtelier),
        "ballroom-nocturne" => Ok(VenueTheme::BallroomNocturne),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown active_theme: {other}"
        ))),
    }
}

pub fn template_category_to_str(cat: TemplateCategory) -> &'static str {
    match cat {
        TemplateCategory::ClassicLuxury => "classic-luxury",
        TemplateCategory::EditorialPrint => "editorial-print",
        TemplateCategory::HeritageBotanical => "heritage-botanical",
        TemplateCategory::AnalogInstant => "analog-instant",
        TemplateCategory::ModernFun => "modern-fun",
    }
}

pub fn parse_template_category(raw: &str) -> Result<TemplateCategory, DomainError> {
    match raw {
        "classic-luxury" => Ok(TemplateCategory::ClassicLuxury),
        "editorial-print" => Ok(TemplateCategory::EditorialPrint),
        "heritage-botanical" => Ok(TemplateCategory::HeritageBotanical),
        "analog-instant" => Ok(TemplateCategory::AnalogInstant),
        "modern-fun" => Ok(TemplateCategory::ModernFun),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown template category: {other}"
        ))),
    }
}

pub fn parse_capture_mode(raw: &str) -> Result<CaptureMode, DomainError> {
    match raw {
        "strip_2x6" => Ok(CaptureMode::Strip2x6),
        "postcard_4r" => Ok(CaptureMode::Postcard4r),
        "boomerang_gif" => Ok(CaptureMode::BoomerangGif),
        "video_greeting" => Ok(CaptureMode::VideoGreeting),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown capture_mode: {other}"
        ))),
    }
}

pub fn session_status_to_str(s: SessionStatus) -> &'static str {
    match s {
        SessionStatus::PendingUpload => "PENDING_UPLOAD",
        SessionStatus::Ready => "READY",
        SessionStatus::Failed => "FAILED",
    }
}

pub fn parse_session_status(raw: &str) -> Result<SessionStatus, DomainError> {
    match raw {
        "PENDING_UPLOAD" => Ok(SessionStatus::PendingUpload),
        "READY" => Ok(SessionStatus::Ready),
        "FAILED" => Ok(SessionStatus::Failed),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown session status: {other}"
        ))),
    }
}

pub fn moderation_status_to_str(m: ModerationStatus) -> &'static str {
    match m {
        ModerationStatus::Approved => "APPROVED",
        ModerationStatus::HiddenByGuest => "HIDDEN_BY_GUEST",
        ModerationStatus::HiddenByAdmin => "HIDDEN_BY_ADMIN",
    }
}

pub fn parse_moderation_status(raw: &str) -> Result<ModerationStatus, DomainError> {
    match raw {
        "APPROVED" => Ok(ModerationStatus::Approved),
        "HIDDEN_BY_GUEST" => Ok(ModerationStatus::HiddenByGuest),
        "HIDDEN_BY_ADMIN" => Ok(ModerationStatus::HiddenByAdmin),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown moderation_status: {other}"
        ))),
    }
}

pub fn asset_kind_to_str(k: AssetKind) -> &'static str {
    match k {
        AssetKind::CompositeSocialWebp => "COMPOSITE_SOCIAL_WEBP",
        AssetKind::CompositePrint300Dpi => "COMPOSITE_PRINT_300DPI",
        AssetKind::BoomerangGif => "BOOMERANG_GIF",
        AssetKind::VideoGreeting => "VIDEO_GREETING",
        AssetKind::VoiceNoteAudio => "VOICE_NOTE_AUDIO",
    }
}

pub fn parse_asset_kind(raw: &str) -> Result<AssetKind, DomainError> {
    match raw {
        "COMPOSITE_SOCIAL_WEBP" => Ok(AssetKind::CompositeSocialWebp),
        "COMPOSITE_PRINT_300DPI" => Ok(AssetKind::CompositePrint300Dpi),
        "BOOMERANG_GIF" => Ok(AssetKind::BoomerangGif),
        "VIDEO_GREETING" => Ok(AssetKind::VideoGreeting),
        "VOICE_NOTE_AUDIO" => Ok(AssetKind::VoiceNoteAudio),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown asset kind: {other}"
        ))),
    }
}

pub fn delivery_channel_to_str(c: DeliveryChannel) -> &'static str {
    match c {
        DeliveryChannel::Email => "EMAIL",
        DeliveryChannel::WhatsappLink => "WHATSAPP_LINK",
    }
}

pub fn parse_delivery_channel(raw: &str) -> Result<DeliveryChannel, DomainError> {
    match raw {
        "EMAIL" => Ok(DeliveryChannel::Email),
        "WHATSAPP_LINK" => Ok(DeliveryChannel::WhatsappLink),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown delivery channel: {other}"
        ))),
    }
}

pub fn delivery_status_to_str(s: DeliveryStatus) -> &'static str {
    match s {
        DeliveryStatus::Queued => "QUEUED",
        DeliveryStatus::Sent => "SENT",
        DeliveryStatus::Failed => "FAILED",
        DeliveryStatus::Purged => "PURGED",
    }
}

pub fn parse_delivery_status(raw: &str) -> Result<DeliveryStatus, DomainError> {
    match raw {
        "QUEUED" => Ok(DeliveryStatus::Queued),
        "SENT" => Ok(DeliveryStatus::Sent),
        "FAILED" => Ok(DeliveryStatus::Failed),
        "PURGED" => Ok(DeliveryStatus::Purged),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown delivery status: {other}"
        ))),
    }
}

pub fn parse_outbox_job_type(raw: &str) -> Result<OutboxJobType, DomainError> {
    match raw {
        "SEND_EMAIL" => Ok(OutboxJobType::SendEmail),
        "TELEGRAM_ALERT" => Ok(OutboxJobType::TelegramAlert),
        "CLOUDINARY_DELETE" => Ok(OutboxJobType::CloudinaryDelete),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown outbox job_type: {other}"
        ))),
    }
}

pub fn parse_outbox_job_status(raw: &str) -> Result<OutboxJobStatus, DomainError> {
    match raw {
        "PENDING" => Ok(OutboxJobStatus::Pending),
        "PROCESSING" => Ok(OutboxJobStatus::Processing),
        "DONE" => Ok(OutboxJobStatus::Done),
        "DEAD" => Ok(OutboxJobStatus::Dead),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown outbox job status: {other}"
        ))),
    }
}

pub fn printer_status_to_str(s: PrinterHealthStatus) -> &'static str {
    match s {
        PrinterHealthStatus::Ready => "READY",
        PrinterHealthStatus::Printing => "PRINTING",
        PrinterHealthStatus::PaperLow => "PAPER_LOW",
        PrinterHealthStatus::PaperEmpty => "PAPER_EMPTY",
        PrinterHealthStatus::Offline => "OFFLINE",
        PrinterHealthStatus::Error => "ERROR",
    }
}

pub fn parse_printer_status(raw: &str) -> Result<PrinterHealthStatus, DomainError> {
    match raw {
        "READY" => Ok(PrinterHealthStatus::Ready),
        "PRINTING" => Ok(PrinterHealthStatus::Printing),
        "PAPER_LOW" => Ok(PrinterHealthStatus::PaperLow),
        "PAPER_EMPTY" => Ok(PrinterHealthStatus::PaperEmpty),
        "OFFLINE" => Ok(PrinterHealthStatus::Offline),
        "ERROR" => Ok(PrinterHealthStatus::Error),
        other => Err(DomainError::RepositoryError(format!(
            "Unknown printer_status: {other}"
        ))),
    }
}
