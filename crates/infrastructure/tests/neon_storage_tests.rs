use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use domain::entities::AssetKind;
use domain::errors::DomainError;
use domain::ports::{MediaStoragePort, SignUploadRequest};
use domain::value_objects::ShortCode;
use infrastructure::neon_storage::{
    NeonObjectStorageAdapter, NeonStorageConfig, extract_key_from_ref, sanitize_download_filename,
};
use secrecy::SecretString;
use time::OffsetDateTime;
use uuid::Uuid;
use wiremock::matchers::{header_exists, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn test_config(endpoint: String) -> NeonStorageConfig {
    NeonStorageConfig::new(
        endpoint,
        "ap-southeast-1".to_owned(),
        "uploads".to_owned(),
        SecretString::from("AKIA_TEST_KEY".to_owned()),
        SecretString::from("SECRET_TEST_KEY_FOR_SIGV4".to_owned()),
    )
}

#[test]
fn presigned_upload_and_download_urls_include_sigv4_params_and_passthrough() {
    let cfg = test_config("https://storage.example.neon.tech".to_owned());
    let adapter = NeonObjectStorageAdapter::new(cfg.clone(), reqwest::Client::new());

    let signed = adapter
        .sign_upload(&SignUploadRequest {
            event_slug: "rusdi-risa-2026".to_owned(),
            short_code: ShortCode::parse("RR-482A").unwrap(),
            guest_name: None,
            kind: AssetKind::CompositeSocialWebp,
            timestamp: 1_767_008_535,
        })
        .unwrap();

    assert_eq!(signed.cloud_name, "uploads");
    assert_eq!(
        signed.public_id,
        "rusdi-risa-2026/sessions/RR-482A/social.webp"
    );
    assert!(signed.upload_url.starts_with(
        "https://storage.example.neon.tech/uploads/rusdi-risa-2026/sessions/RR-482A/social.webp?"
    ));
    assert!(
        signed
            .upload_url
            .contains("X-Amz-Algorithm=AWS4-HMAC-SHA256")
    );
    assert!(signed.upload_url.contains("X-Amz-SignedHeaders=host"));
    assert_eq!(signed.signature.len(), 64);

    let view_url = adapter.build_wall_thumbnail_url(&signed.public_id);
    assert!(view_url.contains("X-Amz-Algorithm=AWS4-HMAC-SHA256"));
    assert!(view_url.contains("X-Amz-Signature="));

    let dl_url = adapter.build_attachment_download_url(
        "https://storage.example.neon.tech/uploads/rusdi-risa-2026/sessions/RR-482A/social.webp",
        "Rusdi Risa/RR-482A.webp",
    );
    assert!(dl_url.contains("response-content-disposition=attachment"));

    let (guest_folder, vn_key) = infrastructure::neon_storage::guest_object_key(
        "rusdi-risa-2026",
        "RR-482A",
        Some("Budi Santoso"),
        AssetKind::VoiceNoteAudio,
        Some("m4a"),
    );
    let (_, photo_key) = infrastructure::neon_storage::guest_object_key(
        "rusdi-risa-2026",
        "RR-482A",
        Some("Budi Santoso"),
        AssetKind::CompositeSocialWebp,
        Some("webp"),
    );
    assert_eq!(guest_folder, "rusdi-risa-2026/guests/budi-santoso-RR-482A");
    assert_eq!(
        vn_key,
        "rusdi-risa-2026/guests/budi-santoso-RR-482A/budi-santoso-voice-note.m4a"
    );
    assert_eq!(
        photo_key,
        "rusdi-risa-2026/guests/budi-santoso-RR-482A/budi-santoso-social.webp"
    );

    let external = "https://res.cloudinary.com/demo/image/upload/v1/legacy.webp";
    assert_eq!(adapter.build_wall_thumbnail_url(external), external);
    assert_eq!(extract_key_from_ref(&cfg, external), None);
    assert_eq!(
        sanitize_download_filename("../../evil?.jpg"),
        "....evil.jpg"
    );
}

#[tokio::test]
async fn sigv4_put_get_and_delete_work_against_wiremock() {
    let server = MockServer::start().await;
    let adapter = NeonObjectStorageAdapter::new(test_config(server.uri()), reqwest::Client::new());

    Mock::given(method("PUT"))
        .and(path("/uploads/sessions/RR-482A/test.txt"))
        .and(header_exists("authorization"))
        .and(header_exists("x-amz-date"))
        .and(header_exists("x-amz-content-sha256"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/uploads/sessions/RR-482A/test.txt"))
        .and(header_exists("authorization"))
        .and(header_exists("x-amz-date"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"hello-neon".to_vec()))
        .mount(&server)
        .await;

    Mock::given(method("DELETE"))
        .and(path("/uploads/sessions/RR-482A/test.txt"))
        .and(header_exists("authorization"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    Mock::given(method("DELETE"))
        .and(path("/uploads/sessions/RR-482A/missing.txt"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;

    Mock::given(method("DELETE"))
        .and(path("/uploads/sessions/RR-482A/fail.txt"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
        .mount(&server)
        .await;

    adapter
        .put_object(
            "sessions/RR-482A/test.txt",
            b"hello-neon".to_vec(),
            "text/plain",
        )
        .await
        .unwrap();
    let got = adapter
        .get_object_bytes("sessions/RR-482A/test.txt")
        .await
        .unwrap();
    assert_eq!(got, b"hello-neon");

    adapter
        .delete_asset("sessions/RR-482A/test.txt", "image")
        .await
        .unwrap();
    adapter
        .delete_asset("sessions/RR-482A/missing.txt", "image")
        .await
        .unwrap();

    let err = adapter
        .delete_asset("sessions/RR-482A/fail.txt", "image")
        .await
        .unwrap_err();
    assert!(matches!(err, DomainError::StorageError(_)));
}

fn load_backend_dotenv() -> HashMap<String, String> {
    let mut env_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    env_path.push("..");
    env_path.push("..");
    env_path.push(".env");
    let raw = fs::read_to_string(&env_path).expect("read backend/.env for live Neon test");
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let val = v.trim().trim_matches('"').trim_matches('\'').to_owned();
            map.insert(k.trim().to_owned(), val);
        }
    }
    map
}

#[tokio::test]
#[ignore = "hits live Neon Object Storage bucket using backend/.env"]
async fn live_neon_object_storage_round_trip() {
    let env = load_backend_dotenv();
    let cfg = NeonStorageConfig::new(
        env.get("AWS_ENDPOINT_URL_S3").unwrap().clone(),
        env.get("AWS_REGION").unwrap().clone(),
        env.get("NEON_STORAGE_BUCKET")
            .cloned()
            .unwrap_or_else(|| "uploads".to_owned()),
        SecretString::from(env.get("AWS_ACCESS_KEY_ID").unwrap().clone()),
        SecretString::from(env.get("AWS_SECRET_ACCESS_KEY").unwrap().clone()),
    );

    let http = reqwest::Client::new();
    let adapter = NeonObjectStorageAdapter::new(cfg, http.clone());
    let key = format!("rust-sigv4-test/{}.txt", Uuid::now_v7());
    let payload = b"Lumina Atelier Booth pure-Rust SigV4 Neon Object Storage OK!";

    // 1. Presigned PUT upload (simulates direct Kiosk browser upload).
    let (put_url, _) = infrastructure::neon_storage::presign_url(
        adapter.config(),
        "PUT",
        &key,
        &[],
        300,
        OffsetDateTime::now_utc(),
    )
    .unwrap();
    let put_resp = http
        .put(&put_url)
        .body(payload.to_vec())
        .send()
        .await
        .unwrap();
    let put_status = put_resp.status();
    assert!(
        put_status.is_success(),
        "presigned PUT failed: {put_status}"
    );
    println!("LIVE_PRESIGNED_PUT={put_status}");

    // 2. Presigned GET read-back.
    let get_url = adapter.build_wall_thumbnail_url(&key);
    let get_resp = http.get(&get_url).send().await.unwrap();
    let get_status = get_resp.status();
    assert!(
        get_status.is_success(),
        "presigned GET failed: {get_status}"
    );
    let body = get_resp.bytes().await.unwrap();
    assert_eq!(body.as_ref(), payload);
    println!("LIVE_PRESIGNED_GET={get_status} bytes={}", body.len());

    // 3. Signed DELETE cleanup.
    adapter.delete_asset(&key, "image").await.unwrap();
    println!("LIVE_SIGNED_DELETE=OK");
}
