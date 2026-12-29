use async_trait::async_trait;
use domain::errors::DomainError;
use domain::ports::{EmailMessage, EmailReceipt, MailerPort};
use reqwest::StatusCode;
use secrecy::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde_json::json;

#[derive(Debug, Clone)]
pub struct BrevoConfig {
    pub api_key: SecretString,
    pub sender_email: String,
    pub sender_name: String,
    pub api_base_url: String,
}

impl BrevoConfig {
    pub fn new(api_key: SecretString, sender_email: String, sender_name: String) -> Self {
        Self {
            api_key,
            sender_email,
            sender_name,
            api_base_url: "https://api.brevo.com".to_owned(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct BrevoResponse {
    #[serde(rename = "messageId")]
    message_id: Option<String>,
}

/// Primary free-tier transactional mailer (Brevo — 300 emails/day).
pub struct BrevoMailerAdapter {
    config: BrevoConfig,
    http: reqwest::Client,
}

impl BrevoMailerAdapter {
    pub fn new(config: BrevoConfig, http: reqwest::Client) -> Self {
        Self { config, http }
    }
}

#[async_trait]
impl MailerPort for BrevoMailerAdapter {
    async fn send(&self, message: &EmailMessage) -> Result<EmailReceipt, DomainError> {
        let base = self.config.api_base_url.trim_end_matches('/');
        let url = format!("{base}/v3/smtp/email");

        let response = self
            .http
            .post(&url)
            .header("api-key", self.config.api_key.expose_secret())
            .json(&json!({
                "sender": {
                    "name": self.config.sender_name,
                    "email": self.config.sender_email,
                },
                "to": [{ "email": message.to.as_str() }],
                "subject": message.subject,
                "htmlContent": message.html_body,
                "textContent": message.text_body,
            }))
            .send()
            .await
            .map_err(|e| DomainError::MailerError(format!("Brevo request failed: {e}")))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|e| DomainError::MailerError(format!("Brevo body read failed: {e}")))?;

        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(DomainError::QuotaExceeded(format!(
                "Brevo rate/quota exceeded: {body}"
            )));
        }
        if !status.is_success() {
            return Err(DomainError::MailerError(format!(
                "Brevo HTTP {status}: {body}"
            )));
        }

        let parsed: BrevoResponse = serde_json::from_str(&body)
            .map_err(|e| DomainError::MailerError(format!("Malformed Brevo response: {e}")))?;

        Ok(EmailReceipt {
            provider: "brevo".to_owned(),
            message_id: parsed.message_id.unwrap_or_default(),
        })
    }
}
