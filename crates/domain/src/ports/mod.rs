pub mod analytics_repository;
pub mod cache_port;
pub mod event_bus_port;
pub mod event_repository;
pub mod mailer_port;
pub mod media_storage;
pub mod notifier_port;
pub mod outbox_repository;
pub mod session_repository;
pub mod template_repository;

pub use analytics_repository::{AnalyticsRepository, DashboardAnalytics, TemplateUsageMetric};
pub use cache_port::CachePort;
pub use event_bus_port::EventBusPort;
pub use event_repository::EventRepository;
pub use mailer_port::{EmailMessage, EmailReceipt, MailerPort};
pub use media_storage::{
    MediaStoragePort, SignUploadRequest, SignedUploadParams, build_guest_object_key,
    normalize_media_extension, slugify_guest_name,
};
pub use notifier_port::{AlertSeverity, NotifierPort, OpsAlert};
pub use outbox_repository::OutboxRepository;
pub use session_repository::{SessionRepository, SessionWithAssets};
pub use template_repository::TemplateRepository;
