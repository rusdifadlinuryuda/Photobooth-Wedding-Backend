use std::net::SocketAddr;

use secrecy::SecretString;

/// Object storage backend selection (`NeonObjectStorage` preferred, `Cloudinary` fallback).
#[derive(Debug, Clone)]
pub enum StorageBackendConfig {
    NeonObjectStorage {
        endpoint_url: String,
        region: String,
        bucket: String,
        access_key_id: SecretString,
        secret_access_key: SecretString,
        presign_expires_secs: u64,
    },
    Cloudinary {
        cloud_name: String,
        api_key: String,
        api_secret: SecretString,
        wall_thumb_transform: String,
    },
}

/// Typed environment configuration wrapping every credential in `SecretString` (zeroize on drop).
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub app_env: String,
    pub public_base_url: String,
    pub allowed_origins: Vec<String>,
    pub wedding_active: bool,
    pub run_migrations: bool,
    pub default_event_slug: String,
    pub default_couple_names: String,
    pub default_hashtag: String,
    pub database_url: SecretString,
    pub jwt_secret: SecretString,
    pub kiosk_hmac_secret: SecretString,
    pub storage: StorageBackendConfig,
    pub upstash_redis_rest_url: Option<String>,
    pub upstash_redis_rest_token: Option<SecretString>,
    pub brevo_api_key: Option<SecretString>,
    pub resend_api_key: Option<SecretString>,
    pub email_from_name: String,
    pub email_from_address: String,
    pub telegram_bot_token: Option<SecretString>,
    pub telegram_chat_id: Option<String>,
}

fn non_empty<F: Fn(&str) -> Option<String>>(lookup: &F, key: &str) -> Option<String> {
    lookup(key)
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn required<F: Fn(&str) -> Option<String>>(lookup: &F, key: &str) -> Result<String, String> {
    non_empty(lookup, key).ok_or_else(|| format!("Missing required environment variable: {key}"))
}

fn parse_bool<F: Fn(&str) -> Option<String>>(lookup: &F, key: &str, default: bool) -> bool {
    match non_empty(lookup, key).as_deref() {
        Some("1") | Some("true") | Some("TRUE") | Some("yes") => true,
        Some("0") | Some("false") | Some("FALSE") | Some("no") => false,
        _ => default,
    }
}

fn load_storage_config<F: Fn(&str) -> Option<String>>(
    lookup: &F,
) -> Result<StorageBackendConfig, String> {
    if let (Some(endpoint_url), Some(access_key_id), Some(secret_access_key), Some(region)) = (
        non_empty(lookup, "AWS_ENDPOINT_URL_S3"),
        non_empty(lookup, "AWS_ACCESS_KEY_ID"),
        non_empty(lookup, "AWS_SECRET_ACCESS_KEY"),
        non_empty(lookup, "AWS_REGION"),
    ) {
        let bucket =
            non_empty(lookup, "NEON_STORAGE_BUCKET").unwrap_or_else(|| "uploads".to_owned());
        let presign_expires_secs = non_empty(lookup, "NEON_STORAGE_PRESIGN_SECS")
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(3_600);
        return Ok(StorageBackendConfig::NeonObjectStorage {
            endpoint_url,
            region,
            bucket,
            access_key_id: SecretString::from(access_key_id),
            secret_access_key: SecretString::from(secret_access_key),
            presign_expires_secs,
        });
    }

    if let (Some(cloud_name), Some(api_key), Some(api_secret)) = (
        non_empty(lookup, "CLOUDINARY_CLOUD_NAME"),
        non_empty(lookup, "CLOUDINARY_API_KEY"),
        non_empty(lookup, "CLOUDINARY_API_SECRET"),
    ) {
        let wall_thumb_transform = non_empty(lookup, "CLOUDINARY_WALL_THUMB_TRANSFORM")
            .unwrap_or_else(|| "t_rr_wall_thumb".to_owned());
        return Ok(StorageBackendConfig::Cloudinary {
            cloud_name,
            api_key,
            api_secret: SecretString::from(api_secret),
            wall_thumb_transform,
        });
    }

    Err(
        "Missing object storage configuration: set Neon Object Storage vars \
         (AWS_ENDPOINT_URL_S3, AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY, AWS_REGION) \
         or Cloudinary vars (CLOUDINARY_CLOUD_NAME, CLOUDINARY_API_KEY, CLOUDINARY_API_SECRET)"
            .to_owned(),
    )
}

/// Splits `"Rusdi & Risa <memories@rusdirisa.id>"` into `(name, email)`.
pub fn parse_email_from(raw: &str) -> (String, String) {
    let trimmed = raw.trim().trim_matches('"');
    if let Some((name, rest)) = trimmed.split_once('<') {
        let email = rest.trim_end_matches('>').trim();
        let clean_name = name.trim();
        if !email.is_empty() {
            return (
                if clean_name.is_empty() {
                    "Rusdi & Risa".to_owned()
                } else {
                    clean_name.to_owned()
                },
                email.to_owned(),
            );
        }
    }
    ("Rusdi & Risa".to_owned(), trimmed.to_owned())
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup<F: Fn(&str) -> Option<String>>(lookup: F) -> Result<Self, String> {
        let host = non_empty(&lookup, "HOST").unwrap_or_else(|| "0.0.0.0".to_owned());
        let port = non_empty(&lookup, "PORT")
            .unwrap_or_else(|| "8080".to_owned())
            .parse::<u16>()
            .map_err(|e| format!("Invalid PORT: {e}"))?;
        let app_env = non_empty(&lookup, "APP_ENV").unwrap_or_else(|| "development".to_owned());
        let public_base_url = non_empty(&lookup, "PUBLIC_BASE_URL")
            .unwrap_or_else(|| format!("http://localhost:{port}"));
        let allowed_origins = non_empty(&lookup, "ALLOWED_ORIGINS")
            .map(|raw| {
                raw.split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_else(|| vec!["*".to_owned()]);

        let email_from_raw = non_empty(&lookup, "EMAIL_FROM")
            .unwrap_or_else(|| "Rusdi & Risa Wedding <memories@rusdirisa.id>".to_owned());
        let (email_from_name, email_from_address) = parse_email_from(&email_from_raw);

        Ok(Self {
            host,
            port,
            app_env,
            public_base_url,
            allowed_origins,
            wedding_active: parse_bool(&lookup, "WEDDING_ACTIVE", true),
            run_migrations: parse_bool(&lookup, "RUN_MIGRATIONS", false),
            default_event_slug: non_empty(&lookup, "DEFAULT_EVENT_SLUG")
                .unwrap_or_else(|| "rusdi-risa-2026".to_owned()),
            default_couple_names: non_empty(&lookup, "DEFAULT_COUPLE_NAMES")
                .unwrap_or_else(|| "Rusdi & Risa".to_owned()),
            default_hashtag: non_empty(&lookup, "DEFAULT_HASHTAG")
                .unwrap_or_else(|| "#RusdiRisaForever".to_owned()),
            database_url: SecretString::from(required(&lookup, "DATABASE_URL")?),
            jwt_secret: SecretString::from(required(&lookup, "JWT_SECRET")?),
            kiosk_hmac_secret: SecretString::from(required(&lookup, "KIOSK_HMAC_SECRET")?),
            storage: load_storage_config(&lookup)?,
            upstash_redis_rest_url: non_empty(&lookup, "UPSTASH_REDIS_REST_URL"),
            upstash_redis_rest_token: non_empty(&lookup, "UPSTASH_REDIS_REST_TOKEN")
                .map(SecretString::from),
            brevo_api_key: non_empty(&lookup, "BREVO_API_KEY").map(SecretString::from),
            resend_api_key: non_empty(&lookup, "RESEND_API_KEY").map(SecretString::from),
            email_from_name,
            email_from_address,
            telegram_bot_token: non_empty(&lookup, "TELEGRAM_BOT_TOKEN").map(SecretString::from),
            telegram_chat_id: non_empty(&lookup, "TELEGRAM_CHAT_ID"),
        })
    }

    pub fn is_production(&self) -> bool {
        self.app_env.eq_ignore_ascii_case("production")
    }

    pub fn socket_addr(&self) -> Result<SocketAddr, String> {
        format!("{}:{}", self.host, self.port)
            .parse::<SocketAddr>()
            .map_err(|e| format!("Invalid bind address {}:{}: {e}", self.host, self.port))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn base_env() -> HashMap<&'static str, &'static str> {
        HashMap::from([
            ("DATABASE_URL", "postgres://u:p@localhost/neondb"),
            ("JWT_SECRET", "jwt-secret-min-32-bytes-placeholder"),
            ("KIOSK_HMAC_SECRET", "kiosk-hmac-placeholder"),
        ])
    }

    #[test]
    fn prefers_neon_object_storage_without_cloudinary_vars() {
        let mut map = base_env();
        map.insert("AWS_ENDPOINT_URL_S3", "https://storage.example.neon.tech");
        map.insert("AWS_ACCESS_KEY_ID", "ak-test");
        map.insert("AWS_SECRET_ACCESS_KEY", "sk-test");
        map.insert("AWS_REGION", "ap-southeast-1");
        map.insert("ALLOWED_ORIGINS", "http://localhost:5173");

        let cfg = AppConfig::from_lookup(|k| map.get(k).map(|v| (*v).to_owned())).unwrap();
        assert!(matches!(
            cfg.storage,
            StorageBackendConfig::NeonObjectStorage { ref bucket, .. } if bucket == "uploads"
        ));
    }

    #[test]
    fn falls_back_to_cloudinary_when_neon_storage_unset() {
        let mut map = base_env();
        map.insert("CLOUDINARY_CLOUD_NAME", "demo-cloud");
        map.insert("CLOUDINARY_API_KEY", "12345");
        map.insert("CLOUDINARY_API_SECRET", "cld-secret");

        let cfg = AppConfig::from_lookup(|k| map.get(k).map(|v| (*v).to_owned())).unwrap();
        assert!(matches!(
            cfg.storage,
            StorageBackendConfig::Cloudinary { .. }
        ));
    }

    #[test]
    fn rejects_missing_storage_configuration() {
        let map = base_env();
        let err = AppConfig::from_lookup(|k| map.get(k).map(|v| (*v).to_owned())).unwrap_err();
        assert!(err.contains("AWS_ENDPOINT_URL_S3"));
    }

    #[test]
    fn parses_bare_email_address() {
        let (name, email) = parse_email_from("memories@rusdirisa.id");
        assert_eq!(name, "Rusdi & Risa");
        assert_eq!(email, "memories@rusdirisa.id");
    }
}
