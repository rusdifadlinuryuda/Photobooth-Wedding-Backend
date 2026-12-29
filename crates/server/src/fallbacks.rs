use async_trait::async_trait;
use domain::errors::DomainError;
use domain::ports::{EmailMessage, EmailReceipt, MailerPort, NotifierPort, OpsAlert};

/// Local-dev fallback mailer when Brevo/Resend API keys are not configured.
pub struct LoggingNoopMailer;

#[async_trait]
impl MailerPort for LoggingNoopMailer {
    async fn send(&self, message: &EmailMessage) -> Result<EmailReceipt, DomainError> {
        tracing::warn!(
            to = %message.to.masked(),
            subject = %message.subject,
            "No email provider configured; skipping outbound email"
        );
        Ok(EmailReceipt {
            provider: "noop".to_owned(),
            message_id: "dev-noop".to_owned(),
        })
    }
}

/// Local-dev fallback notifier when Telegram bot credentials are not configured.
pub struct LoggingNoopNotifier;

#[async_trait]
impl NotifierPort for LoggingNoopNotifier {
    async fn notify(&self, alert: &OpsAlert) -> Result<(), DomainError> {
        tracing::warn!(
            severity = ?alert.severity,
            title = %alert.title,
            kiosk = ?alert.kiosk_device_id,
            body = %alert.body,
            "No Telegram bot configured; ops alert logged locally"
        );
        Ok(())
    }
}
