use async_trait::async_trait;

use crate::errors::DomainError;
use crate::value_objects::EmailAddress;

#[derive(Debug, Clone)]
pub struct EmailMessage {
    pub to: EmailAddress,
    pub subject: String,
    pub html_body: String,
    pub text_body: String,
}

#[derive(Debug, Clone)]
pub struct EmailReceipt {
    pub provider: String,
    pub message_id: String,
}

#[async_trait]
pub trait MailerPort: Send + Sync {
    async fn send(&self, message: &EmailMessage) -> Result<EmailReceipt, DomainError>;
}
