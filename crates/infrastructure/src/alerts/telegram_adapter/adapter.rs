use async_trait::async_trait;
use domain::errors::DomainError;
use domain::ports::{AlertSeverity, NotifierPort, OpsAlert};
use secrecy::{ExposeSecret, SecretString};
use serde_json::json;

#[derive(Debug, Clone)]
pub struct TelegramConfig {
    pub bot_token: SecretString,
    pub chat_id: String,
    pub api_base_url: String,
}

impl TelegramConfig {
    pub fn new(bot_token: SecretString, chat_id: String) -> Self {
        Self {
            bot_token,
            chat_id,
            api_base_url: "https://api.telegram.org".to_owned(),
        }
    }
}

/// Instant 100% free Telegram Bot API alert adapter for Wedding Organizer ops.
pub struct TelegramAlertAdapter {
    config: TelegramConfig,
    http: reqwest::Client,
}

impl TelegramAlertAdapter {
    pub fn new(config: TelegramConfig, http: reqwest::Client) -> Self {
        Self { config, http }
    }
}

fn severity_label(severity: AlertSeverity) -> &'static str {
    match severity {
        AlertSeverity::Info => "[INFO]",
        AlertSeverity::Warning => "[WARNING]",
        AlertSeverity::Critical => "[CRITICAL]",
    }
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn format_alert_html(alert: &OpsAlert) -> String {
    let label = severity_label(alert.severity);
    let title = escape_html(&alert.title);
    let body = escape_html(&alert.body);
    match alert.kiosk_device_id.as_deref() {
        Some(kiosk) => {
            let escaped_kiosk = escape_html(kiosk);
            format!("<b>{label} {title}</b>\nKiosk: <code>{escaped_kiosk}</code>\n\n{body}")
        }
        None => format!("<b>{label} {title}</b>\n\n{body}"),
    }
}

#[async_trait]
impl NotifierPort for TelegramAlertAdapter {
    async fn notify(&self, alert: &OpsAlert) -> Result<(), DomainError> {
        let base = self.config.api_base_url.trim_end_matches('/');
        let url = format!(
            "{base}/bot{}/sendMessage",
            self.config.bot_token.expose_secret()
        );
        let text = format_alert_html(alert);

        let response = self
            .http
            .post(&url)
            .json(&json!({
                "chat_id": self.config.chat_id,
                "text": text,
                "parse_mode": "HTML",
                "disable_web_page_preview": true,
            }))
            .send()
            .await
            .map_err(|e| DomainError::NotifierError(format!("Telegram request failed: {e}")))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(DomainError::NotifierError(format!(
                "Telegram HTTP {status}: {body}"
            )));
        }
        Ok(())
    }
}
