mod worker_mock_ports;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use domain::entities::{
    AssetKind, CaptureMode, DeliveryChannel, DeliveryRequest, DeliveryStatus, MediaAsset,
    ModerationStatus, OutboxJobStatus, OutboxJobType, PhotoSession, SessionStatus, VenueTheme,
    WeddingEvent,
};
use domain::ports::{AlertSeverity, OutboxRepository, SessionWithAssets};
use domain::value_objects::{AccessToken, ShortCode};
use serde_json::json;
use time::{Date, Month, OffsetDateTime};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;
use worker::cloudinary_sweeper::{CloudinarySweeper, CloudinarySweeperConfig};
use worker::outbox_processor::{OutboxDispatchContext, OutboxProcessor, OutboxWorkerConfig};
use worker::pii_retention_sweeper::{PiiRetentionSweeper, PiiSweeperConfig};
use worker::supervisor::WorkerHandles;
use worker_mock_ports::{
    MockEventRepo, MockMailer, MockMediaStorage, MockNotifier, MockOutboxRepo, MockSessionRepo,
};

struct Fixture {
    outbox_repo: Arc<MockOutboxRepo>,
    session_repo: Arc<MockSessionRepo>,
    event_repo: Arc<MockEventRepo>,
    media_storage: Arc<MockMediaStorage>,
    mailer: Arc<MockMailer>,
    notifier: Arc<MockNotifier>,
    notify: Arc<Notify>,
    event_id: Uuid,
}

fn build_fixture() -> Fixture {
    let event_id = Uuid::now_v7();
    let now = OffsetDateTime::now_utc();
    let event = WeddingEvent {
        id: event_id,
        slug: "rusdi-risa-2026".to_owned(),
        couple_names: "Rusdi & Risa".to_owned(),
        event_date: Date::from_calendar_date(2026, Month::December, 29).unwrap(),
        venue_name: "Grand Ballroom".to_owned(),
        hashtag: "#RusdiRisaForever".to_owned(),
        active_theme: VenueTheme::IvoryAtelier,
        max_print_copies: 2,
        live_wall_enabled: true,
        admin_pin_hash: "hash".to_owned(),
        kiosk_secret_hash: "hash".to_owned(),
        retention_days: 30,
        config_json: json!({}),
        created_at: now,
        updated_at: now,
    };

    let event_repo = Arc::new(MockEventRepo::default());
    event_repo.events.lock().unwrap().push(event);

    Fixture {
        outbox_repo: Arc::new(MockOutboxRepo::default()),
        session_repo: Arc::new(MockSessionRepo::default()),
        event_repo,
        media_storage: Arc::new(MockMediaStorage::default()),
        mailer: Arc::new(MockMailer::default()),
        notifier: Arc::new(MockNotifier::default()),
        notify: Arc::new(Notify::new()),
        event_id,
    }
}

fn make_session(
    event_id: Uuid,
    code: &str,
    status: SessionStatus,
    captured_at: OffsetDateTime,
) -> SessionWithAssets {
    let session_id = Uuid::now_v7();
    SessionWithAssets {
        session: PhotoSession {
            id: session_id,
            event_id,
            kiosk_device_id: "kiosk-01".to_owned(),
            short_code: ShortCode::parse(code).unwrap(),
            access_token: AccessToken::generate(),
            guest_name: Some("Budi Santoso".to_owned()),
            capture_mode: CaptureMode::Strip2x6,
            template_id: None,
            filter_id: "natural-true".to_owned(),
            status,
            moderation_status: ModerationStatus::Approved,
            allow_live_wall: true,
            print_copies_requested: 1,
            print_status: "NONE".to_owned(),
            guest_wish_text: None,
            signature_svg_path: None,
            captured_at,
            synced_at: captured_at,
            download_count: 0,
        },
        assets: vec![MediaAsset {
            id: Uuid::now_v7(),
            session_id,
            kind: AssetKind::CompositeSocialWebp,
            cloudinary_public_id: format!("rusdi-risa-2026/sessions/{code}/social"),
            cloudinary_asset_id: None,
            secure_url: format!(
                "https://res.cloudinary.com/demo/image/upload/v1/rusdi-risa-2026/sessions/{code}/social.webp"
            ),
            resource_type: "image".to_owned(),
            format: "webp".to_owned(),
            width: 600,
            height: 1800,
            byte_size: 200_000,
            checksum_sha256: None,
            uploaded_at: captured_at,
        }],
    }
}

#[tokio::test]
async fn outbox_processor_dispatches_all_three_job_types() {
    let Fixture {
        outbox_repo,
        session_repo,
        media_storage,
        mailer,
        notifier,
        notify,
        event_id,
        ..
    } = build_fixture();
    let entry = make_session(
        event_id,
        "RR-482A",
        SessionStatus::Ready,
        OffsetDateTime::now_utc(),
    );
    let session_id = entry.session.id;
    session_repo.sessions.lock().unwrap().push(entry);

    outbox_repo
        .enqueue(
            OutboxJobType::SendEmail,
            json!({
                "deliveryRequestId": Uuid::now_v7(),
                "sessionId": session_id,
                "shortCode": "RR-482A",
                "recipientEmail": "tamu@example.com",
                "shareUrl": "https://booth.rusdirisa.id/p/RR-482A",
            }),
        )
        .await
        .unwrap();
    outbox_repo
        .enqueue(
            OutboxJobType::TelegramAlert,
            json!({
                "severity": "CRITICAL",
                "title": "Kamera Terputus",
                "body": "Kiosk-01 tidak mendeteksi kamera.",
                "kioskDeviceId": "kiosk-01",
            }),
        )
        .await
        .unwrap();
    outbox_repo
        .enqueue(
            OutboxJobType::CloudinaryDelete,
            json!({ "publicId": "rusdi-risa-2026/sessions/RR-111B/social" }),
        )
        .await
        .unwrap();

    let processor = OutboxProcessor {
        config: OutboxWorkerConfig::default(),
        outbox_repo: outbox_repo.clone(),
        outbox_notify: notify,
        dispatch_ctx: OutboxDispatchContext {
            session_repo,
            media_storage: media_storage.clone(),
            mailer: mailer.clone(),
            notifier: notifier.clone(),
            couple_names: "Rusdi & Risa".to_owned(),
            hashtag: "#RusdiRisaForever".to_owned(),
        },
    };

    let report = processor.process_once().await.unwrap();
    assert_eq!(report.claimed, 3);
    assert_eq!(report.succeeded, 3);
    assert_eq!(report.retried, 0);
    assert_eq!(report.dead_lettered, 0);

    let sent = mailer.sent.lock().unwrap();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].html_body.contains("t_rr_wall_thumb"));

    let alerts = notifier.alerts.lock().unwrap();
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].severity, AlertSeverity::Critical);

    let deleted = media_storage.deleted.lock().unwrap();
    assert_eq!(
        deleted.as_slice(),
        &[(
            "rusdi-risa-2026/sessions/RR-111B/social".to_owned(),
            "image".to_owned()
        )]
    );
}

#[tokio::test]
async fn outbox_processor_retries_transient_and_dead_letters_malformed_or_exhausted() {
    let Fixture {
        outbox_repo,
        session_repo,
        media_storage,
        mailer,
        notifier,
        notify,
        ..
    } = build_fixture();
    mailer.fail_next.store(true, Ordering::Release);

    let bad_job = outbox_repo
        .enqueue(OutboxJobType::SendEmail, json!({"broken": true}))
        .await
        .unwrap();
    let transient_job = outbox_repo
        .enqueue(
            OutboxJobType::SendEmail,
            json!({
                "deliveryRequestId": Uuid::now_v7(),
                "sessionId": Uuid::now_v7(),
                "shortCode": "RR-555C",
                "recipientEmail": "tamu@example.com",
                "shareUrl": "https://booth.rusdirisa.id/p/RR-555C",
            }),
        )
        .await
        .unwrap();

    let processor = OutboxProcessor {
        config: OutboxWorkerConfig {
            base_retry_delay_secs: 1,
            max_retry_delay_secs: 60,
            ..OutboxWorkerConfig::default()
        },
        outbox_repo: outbox_repo.clone(),
        outbox_notify: notify,
        dispatch_ctx: OutboxDispatchContext {
            session_repo,
            media_storage,
            mailer,
            notifier,
            couple_names: "Rusdi & Risa".to_owned(),
            hashtag: "#RusdiRisaForever".to_owned(),
        },
    };

    let r1 = processor.process_once().await.unwrap();
    assert_eq!(r1.dead_lettered, 1);
    assert_eq!(r1.retried, 1);

    // Force retry eligibility to confirm exhaustion moves to DEAD on attempt 3.
    for _ in 0..2 {
        if let Some(j) = outbox_repo
            .jobs
            .lock()
            .unwrap()
            .iter_mut()
            .find(|j| j.id == transient_job.id)
        {
            j.run_after = OffsetDateTime::now_utc() - time::Duration::seconds(1);
        }
        processor.process_once().await.unwrap();
    }

    let jobs = outbox_repo.jobs.lock().unwrap();
    assert_eq!(
        jobs.iter().find(|j| j.id == bad_job.id).unwrap().status,
        OutboxJobStatus::Dead
    );
    assert_eq!(
        jobs.iter()
            .find(|j| j.id == transient_job.id)
            .unwrap()
            .status,
        OutboxJobStatus::Dead
    );
}

#[tokio::test]
async fn supervisor_wakes_on_notify_and_sweepers_clean_expired_records() {
    let Fixture {
        outbox_repo,
        session_repo,
        event_repo,
        media_storage,
        mailer,
        notifier,
        notify,
        event_id,
    } = build_fixture();
    let now = OffsetDateTime::now_utc();

    // Seed expired & fresh delivery requests for UU PDP H+7 sweeper.
    outbox_repo
        .deliveries
        .lock()
        .unwrap()
        .push(DeliveryRequest {
            id: Uuid::now_v7(),
            session_id: Uuid::now_v7(),
            channel: DeliveryChannel::Email,
            recipient_masked: "o***@example.com".to_owned(),
            recipient_ephemeral: Some("old@example.com".to_owned()),
            status: DeliveryStatus::Sent,
            provider_used: Some("brevo".to_owned()),
            provider_msg_id: None,
            created_at: now - time::Duration::days(10),
            sent_at: None,
        });
    outbox_repo
        .deliveries
        .lock()
        .unwrap()
        .push(DeliveryRequest {
            id: Uuid::now_v7(),
            session_id: Uuid::now_v7(),
            channel: DeliveryChannel::Email,
            recipient_masked: "n***@example.com".to_owned(),
            recipient_ephemeral: Some("new@example.com".to_owned()),
            status: DeliveryStatus::Sent,
            provider_used: Some("brevo".to_owned()),
            provider_msg_id: None,
            created_at: now - time::Duration::days(2),
            sent_at: None,
        });

    // Seed orphan (>24h PENDING_UPLOAD), fresh PENDING_UPLOAD, and old READY sessions.
    session_repo.sessions.lock().unwrap().extend([
        make_session(
            event_id,
            "RR-9KD2",
            SessionStatus::PendingUpload,
            now - time::Duration::hours(30),
        ),
        make_session(
            event_id,
            "RR-NEW3",
            SessionStatus::PendingUpload,
            now - time::Duration::hours(2),
        ),
        make_session(
            event_id,
            "RR-RDY4",
            SessionStatus::Ready,
            now - time::Duration::hours(48),
        ),
    ]);

    let pii_sweeper = PiiRetentionSweeper {
        config: PiiSweeperConfig::default(),
        outbox_repo: outbox_repo.clone(),
    };
    assert_eq!(pii_sweeper.sweep_once().await.unwrap(), 1);

    let cloud_sweeper = CloudinarySweeper {
        config: CloudinarySweeperConfig::default(),
        event_repo: event_repo.clone(),
        session_repo: session_repo.clone(),
        media_storage: media_storage.clone(),
    };
    let sweep = cloud_sweeper.sweep_once().await.unwrap();
    assert_eq!(sweep.deleted_assets, 1);
    assert_eq!(
        media_storage.deleted.lock().unwrap()[0].0,
        "rusdi-risa-2026/sessions/RR-9KD2/social"
    );

    // Spawn supervisor and confirm Notify wakes worker well before 1800s fallback.
    let shutdown = CancellationToken::new();
    let handles = WorkerHandles::spawn(
        OutboxProcessor {
            config: OutboxWorkerConfig::default(),
            outbox_repo: outbox_repo.clone(),
            outbox_notify: notify.clone(),
            dispatch_ctx: OutboxDispatchContext {
                session_repo,
                media_storage,
                mailer,
                notifier: notifier.clone(),
                couple_names: "Rusdi & Risa".to_owned(),
                hashtag: "#RusdiRisaForever".to_owned(),
            },
        },
        PiiRetentionSweeper {
            config: PiiSweeperConfig::default(),
            outbox_repo: outbox_repo.clone(),
        },
        CloudinarySweeper {
            config: CloudinarySweeperConfig::default(),
            event_repo,
            session_repo: Arc::new(MockSessionRepo::default()),
            media_storage: Arc::new(MockMediaStorage::default()),
        },
        shutdown,
    );

    outbox_repo
        .enqueue(
            OutboxJobType::TelegramAlert,
            json!({"severity": "INFO", "title": "Ping", "body": "Ready"}),
        )
        .await
        .unwrap();
    notify.notify_one();

    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(notifier.alerts.lock().unwrap().len(), 1);

    handles.shutdown_and_wait().await;
}
