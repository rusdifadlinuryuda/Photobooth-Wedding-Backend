use std::sync::Arc;

use domain::errors::DomainError;
use domain::ports::{AlertSeverity, CachePort, EmailMessage, MailerPort, NotifierPort, OpsAlert};
use domain::value_objects::EmailAddress;
use infrastructure::alerts::{TelegramAlertAdapter, TelegramConfig};
use infrastructure::cache::{
    MokaCacheAdapter, MokaCacheConfig, UpstashConfig, UpstashRedisAdapter,
};
use infrastructure::email::{
    BrevoConfig, BrevoMailerAdapter, CompositeEmailAdapter, ResendConfig, ResendMailerAdapter,
};
use secrecy::SecretString;
use serde_json::json;
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn sample_email() -> EmailMessage {
    EmailMessage {
        to: EmailAddress::parse("tamu@example.com").unwrap(),
        subject: "Kenangan Rusdi & Risa".to_owned(),
        html_body: "<p>Terima kasih!</p>".to_owned(),
        text_body: "Terima kasih!".to_owned(),
    }
}

#[tokio::test]
async fn moka_cache_supports_get_set_invalidate_and_prefix() {
    let cache = MokaCacheAdapter::new(MokaCacheConfig::default());
    cache.set_string("gallery:RR-482A", "one".to_owned()).await;
    cache.set_string("gallery:RR-999B", "two".to_owned()).await;
    cache
        .set_string("event_config:rusdi-risa", "cfg".to_owned())
        .await;

    assert_eq!(
        cache.get_string("gallery:RR-482A").await.as_deref(),
        Some("one")
    );
    cache.invalidate("gallery:RR-482A").await;
    assert_eq!(cache.get_string("gallery:RR-482A").await, None);
    assert_eq!(
        cache.get_string("gallery:RR-999B").await.as_deref(),
        Some("two")
    );

    cache.invalidate_prefix("gallery:").await;
    // Allow moka lazy invalidation to process pending tasks.
    assert_eq!(cache.get_string("gallery:RR-999B").await, None);
    assert_eq!(
        cache.get_string("event_config:rusdi-risa").await.as_deref(),
        Some("cfg")
    );
}

#[tokio::test]
async fn upstash_redis_adapter_executes_rest_commands() {
    let server = MockServer::start().await;
    let adapter = UpstashRedisAdapter::new(
        UpstashConfig {
            rest_url: server.uri(),
            rest_token: SecretString::from("upstash_tok".to_owned()),
            default_ttl_secs: 300,
        },
        reqwest::Client::new(),
    );

    Mock::given(method("POST"))
        .and(header("authorization", "Bearer upstash_tok"))
        .and(body_string_contains("\"GET\""))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result": "cached-val"})))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(header("authorization", "Bearer upstash_tok"))
        .and(body_string_contains("\"SET\""))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result": "OK"})))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(header("authorization", "Bearer upstash_tok"))
        .and(body_string_contains("\"DEL\""))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result": 1})))
        .mount(&server)
        .await;

    adapter
        .set_string("gallery:RR-482A", "cached-val".to_owned())
        .await;
    assert_eq!(
        adapter.get_string("gallery:RR-482A").await.as_deref(),
        Some("cached-val")
    );
    adapter.invalidate("gallery:RR-482A").await;
}

#[tokio::test]
async fn composite_mailer_uses_brevo_and_fails_over_to_resend_on_429_and_cap() {
    let brevo_server = MockServer::start().await;
    let resend_server = MockServer::start().await;

    let mut brevo_cfg = BrevoConfig::new(
        SecretString::from("brevo-key".to_owned()),
        "noreply@rusdirisa.id".to_owned(),
        "Rusdi & Risa".to_owned(),
    );
    brevo_cfg.api_base_url = brevo_server.uri();

    let mut resend_cfg = ResendConfig::new(
        SecretString::from("resend-key".to_owned()),
        "Rusdi & Risa <noreply@rusdirisa.id>".to_owned(),
    );
    resend_cfg.api_base_url = resend_server.uri();

    let brevo = Arc::new(BrevoMailerAdapter::new(brevo_cfg, reqwest::Client::new()));
    let resend = Arc::new(ResendMailerAdapter::new(resend_cfg, reqwest::Client::new()));
    let composite = CompositeEmailAdapter::new(brevo, Some(resend), 1);

    Mock::given(method("POST"))
        .and(path("/v3/smtp/email"))
        .and(header("api-key", "brevo-key"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"messageId": "<b-1>"})))
        .up_to_n_times(1)
        .mount(&brevo_server)
        .await;

    Mock::given(method("POST"))
        .and(path("/emails"))
        .and(header("authorization", "Bearer resend-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"id": "r-1"})))
        .mount(&resend_server)
        .await;

    let first = composite.send(&sample_email()).await.unwrap();
    assert_eq!(first.provider, "brevo");
    assert_eq!(first.message_id, "<b-1>");
    assert_eq!(composite.primary_sent_today(), 1);

    // Primary daily cap reached -> routes straight to Resend.
    let second = composite.send(&sample_email()).await.unwrap();
    assert_eq!(second.provider, "resend");
    assert_eq!(second.message_id, "r-1");

    // Verify explicit HTTP 429 failover on fresh composite instance.
    let brevo_429_server = MockServer::start().await;
    let mut cfg_429 = BrevoConfig::new(
        SecretString::from("brevo-key".to_owned()),
        "noreply@rusdirisa.id".to_owned(),
        "Rusdi & Risa".to_owned(),
    );
    cfg_429.api_base_url = brevo_429_server.uri();
    let mut r_cfg = ResendConfig::new(
        SecretString::from("resend-key".to_owned()),
        "Rusdi & Risa <noreply@rusdirisa.id>".to_owned(),
    );
    r_cfg.api_base_url = resend_server.uri();

    Mock::given(method("POST"))
        .and(path("/v3/smtp/email"))
        .respond_with(ResponseTemplate::new(429).set_body_string("daily quota exceeded"))
        .mount(&brevo_429_server)
        .await;

    let failover = CompositeEmailAdapter::new(
        Arc::new(BrevoMailerAdapter::new(cfg_429, reqwest::Client::new())),
        Some(Arc::new(ResendMailerAdapter::new(
            r_cfg,
            reqwest::Client::new(),
        ))),
        290,
    );
    let fallback = failover.send(&sample_email()).await.unwrap();
    assert_eq!(fallback.provider, "resend");
    assert_eq!(failover.primary_sent_today(), 0);
}

#[tokio::test]
async fn telegram_adapter_escapes_html_and_maps_errors() {
    let server = MockServer::start().await;
    let mut cfg = TelegramConfig::new(
        SecretString::from("tg-token".to_owned()),
        "-100123".to_owned(),
    );
    cfg.api_base_url = server.uri();
    let adapter = TelegramAlertAdapter::new(cfg, reqwest::Client::new());

    Mock::given(method("POST"))
        .and(path("/bottg-token/sendMessage"))
        .and(body_string_contains("[CRITICAL]"))
        .and(body_string_contains("&lt;18"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"ok": true})))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    adapter
        .notify(&OpsAlert {
            severity: AlertSeverity::Critical,
            title: "Paper Low".to_owned(),
            body: "Sisa kertas <18 lembar & perlu isi ulang".to_owned(),
            kiosk_device_id: Some("kiosk-ballroom-01".to_owned()),
        })
        .await
        .unwrap();

    Mock::given(method("POST"))
        .and(path("/bottg-token/sendMessage"))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .mount(&server)
        .await;

    let err = adapter
        .notify(&OpsAlert {
            severity: AlertSeverity::Warning,
            title: "Offline".to_owned(),
            body: "Test".to_owned(),
            kiosk_device_id: None,
        })
        .await
        .unwrap_err();
    assert!(matches!(err, DomainError::NotifierError(_)));
}
