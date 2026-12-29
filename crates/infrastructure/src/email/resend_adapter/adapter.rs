use async_trait::async_trait;
use domain::errors::DomainError;
use domain::ports::{EmailMessage, EmailReceipt, MailerPort};
use reqwest::StatusCode;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Clone)]
pub struct ResendConfig {
    pub api_key: SecretString,
    pub sender_from: String,
    pub api_base_url: String,
}

impl ResendConfig {
    pub fn new(api_key: SecretString, sender_from: String) -> Self {
        Self {
            api_key,
            sender_from,
            api_base_url: "https://api.resend.com".to_owned(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct ResendResponse {
    id: Option<String>,
}

/// Secondary free-tier failover mailer (Resend — 100 emails/day).
pub struct ResendMailerAdapter {
    config: ResendConfig,
    http: reqwest::Client,
}

impl ResendMailerAdapter {
    pub fn new(config: ResendConfig, http: reqwest::Client) -> Self {
        Self { config, http }
    }
}

#[async_trait]
impl MailerPort for ResendMailerAdapter {
    async fn send(&self, message: &EmailMessage) -> Result<EmailReceipt, DomainError> {
        let base = self.config.api_base_url.trim_end_matches('/');
        let url = format!("{base}/emails");

        let response = self
            .http
            .post(&url)
            .bearer_auth(self.config.api_key.expose_secret())
            .json(&json!({
                "from": self.config.sender_from,
                "to": [message.to.as_str()],
                "subject": message.subject,
                "html": message.html_body,
                "text": message.text_body,
            }))
            .send()
            .await
            .map_err(|e| DomainError::MailerError(format!("Resend request failed: {e}")))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|e| DomainError::MailerError(format!("Resend body read failed: {e}")))?;

        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(DomainError::QuotaExceeded(format!(
                "Resend rate/quota exceeded: {body}"
            )));
        }
        if !status.is_success() {
            return Err(DomainError::MailerError(format!(
                "Resend HTTP {status}: {body}"
            )));
        }

        let parsed: ResendResponse = serde_json::from_str(&body)
            .map_err(|e| DomainError::MailerError(format!("Malformed Resend response: {e}")))?;

        Ok(EmailReceipt {
            provider: "resend".to_owned(),
            message_id: parsed.id.unwrap_or_default(),
        })
    }
}
