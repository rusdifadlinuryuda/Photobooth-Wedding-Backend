pub mod brevo_adapter;
pub mod composite_mailer;
pub mod resend_adapter;

pub use brevo_adapter::{BrevoConfig, BrevoMailerAdapter};
pub use composite_mailer::CompositeEmailAdapter;
pub use resend_adapter::{ResendConfig, ResendMailerAdapter};
