use std::sync::Arc;

use domain::ports::{CachePort, MailerPort, MediaStoragePort, NotifierPort};
use infrastructure::alerts::{TelegramAlertAdapter, TelegramConfig};
use infrastructure::cache::{
    MokaCacheAdapter, MokaCacheConfig, UpstashConfig, UpstashRedisAdapter,
};
use infrastructure::cloudinary::{CloudinaryAdapter, CloudinaryConfig};
use infrastructure::email::{
    BrevoConfig, BrevoMailerAdapter, CompositeEmailAdapter, ResendConfig, ResendMailerAdapter,
};
use infrastructure::neon_storage::{NeonObjectStorageAdapter, NeonStorageConfig};

use crate::config::{AppConfig, StorageBackendConfig};
use crate::fallbacks::{LoggingNoopMailer, LoggingNoopNotifier};

pub fn build_media_storage(config: &AppConfig, http: reqwest::Client) -> Arc<dyn MediaStoragePort> {
    match &config.storage {
        StorageBackendConfig::NeonObjectStorage {
            endpoint_url,
            region,
            bucket,
            access_key_id,
            secret_access_key,
            presign_expires_secs,
        } => {
            tracing::info!(
                bucket = %bucket,
                region = %region,
                "Media storage adapter: Neon Object Storage (S3 SigV4 path-style)"
            );
            let mut cfg = NeonStorageConfig::new(
                endpoint_url.clone(),
                region.clone(),
                bucket.clone(),
                access_key_id.clone(),
                secret_access_key.clone(),
            );
            cfg.download_expires_secs = *presign_expires_secs;
            Arc::new(NeonObjectStorageAdapter::new(cfg, http))
        }
        StorageBackendConfig::Cloudinary {
            cloud_name,
            api_key,
            api_secret,
            wall_thumb_transform,
        } => {
            tracing::info!(cloud_name = %cloud_name, "Media storage adapter: Cloudinary");
            let mut cfg =
                CloudinaryConfig::new(cloud_name.clone(), api_key.clone(), api_secret.clone());
            cfg.wall_named_transform = wall_thumb_transform.clone();
            Arc::new(CloudinaryAdapter::new(cfg, http))
        }
    }
}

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
