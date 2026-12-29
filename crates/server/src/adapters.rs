use std::sync::Arc;

use domain::ports::{CachePort, MailerPort, NotifierPort};
use infrastructure::alerts::{TelegramAlertAdapter, TelegramConfig};
use infrastructure::cache::{
    MokaCacheAdapter, MokaCacheConfig, UpstashConfig, UpstashRedisAdapter,
};
use infrastructure::email::{
    BrevoConfig, BrevoMailerAdapter, CompositeEmailAdapter, ResendConfig, ResendMailerAdapter,
};

use crate::config::AppConfig;
use crate::fallbacks::{LoggingNoopMailer, LoggingNoopNotifier};

pub fn build_cache(config: &AppConfig, http: reqwest::Client) -> Arc<dyn CachePort> {
    if let (Some(rest_url), Some(rest_token)) = (
        config.upstash_redis_rest_url.clone(),
        config.upstash_redis_rest_token.clone(),
    ) {
        tracing::info!("Cache adapter: Upstash Redis REST");
        Arc::new(UpstashRedisAdapter::new(
            UpstashConfig {
                rest_url,
                rest_token,
                default_ttl_secs: 600,
            },
            http,
        ))
    } else {
        tracing::info!("Cache adapter: Moka W-TinyLFU in-memory ($0 default)");
        Arc::new(MokaCacheAdapter::new(MokaCacheConfig::default()))
    }
}

pub fn build_mailer(config: &AppConfig, http: reqwest::Client) -> Arc<dyn MailerPort> {
    let brevo = config
        .brevo_api_key
        .clone()
        .map(|key| -> Arc<dyn MailerPort> {
            Arc::new(BrevoMailerAdapter::new(
                BrevoConfig::new(
                    key,
                    config.email_from_address.clone(),
                    config.email_from_name.clone(),
                ),
                http.clone(),
            ))
        });

    let resend = config
        .resend_api_key
        .clone()
        .map(|key| -> Arc<dyn MailerPort> {
            let from = format!("{} <{}>", config.email_from_name, config.email_from_address);
            Arc::new(ResendMailerAdapter::new(
                ResendConfig::new(key, from),
                http.clone(),
            ))
        });

    match (brevo, resend) {
        (Some(primary), Some(secondary)) => {
            tracing::info!("Mailer adapter: Composite failover (Brevo -> Resend)");
            Arc::new(CompositeEmailAdapter::with_default_limit(
                primary,
                Some(secondary),
            ))
        }
        (Some(primary), None) => {
            tracing::info!("Mailer adapter: Brevo only");
            primary
        }
        (None, Some(secondary)) => {
            tracing::info!("Mailer adapter: Resend only");
            secondary
        }
        (None, None) => {
            tracing::warn!("Mailer adapter: LoggingNoopMailer (no API keys provided)");
            Arc::new(LoggingNoopMailer)
        }
    }
}

pub fn build_notifier(config: &AppConfig, http: reqwest::Client) -> Arc<dyn NotifierPort> {
    if let (Some(token), Some(chat_id)) = (
        config.telegram_bot_token.clone(),
        config.telegram_chat_id.clone(),
    ) {
        tracing::info!("Notifier adapter: Telegram Bot API");
        Arc::new(TelegramAlertAdapter::new(
            TelegramConfig::new(token, chat_id),
            http,
        ))
    } else {
        tracing::warn!("Notifier adapter: LoggingNoopNotifier (no Telegram credentials)");
        Arc::new(LoggingNoopNotifier)
    }
}
