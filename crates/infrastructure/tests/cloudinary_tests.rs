use domain::entities::AssetKind;
use domain::errors::DomainError;
use domain::ports::{MediaStoragePort, SignUploadRequest};
use domain::value_objects::ShortCode;
use infrastructure::cloudinary::{
    CloudinaryAdapter, CloudinaryConfig, insert_attachment_download, insert_wall_thumbnail,
    verify_cloudinary_signature,
};
use secrecy::SecretString;
use sha2::{Digest, Sha256};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn test_config(base_url: String) -> CloudinaryConfig {
    let mut cfg = CloudinaryConfig::new(
        "demo-cloud".to_owned(),
        "1234567890".to_owned(),
        SecretString::from("super_secret_api_key".to_owned()),
    );
    cfg.api_base_url = base_url;
    cfg
}

#[test]
fn signed_upload_matches_cloudinary_sha256_contract() {
    let adapter = CloudinaryAdapter::new(
        test_config("https://api.cloudinary.com/v1_1".to_owned()),
        reqwest::Client::new(),
    );
    let req = SignUploadRequest {
        event_slug: "rusdi-risa-2026".to_owned(),
        short_code: ShortCode::parse("RR-482A").unwrap(),
        guest_name: None,
        kind: AssetKind::CompositeSocialWebp,
        timestamp: 1_767_008_535,
    };

    let signed = adapter.sign_upload(&req).unwrap();
    let expected_raw = "folder=rusdi-risa-2026/sessions/RR-482A&overwrite=true&public_id=social&timestamp=1767008535super_secret_api_key";
    let expected_sig = hex::encode(Sha256::digest(expected_raw.as_bytes()));

    assert_eq!(signed.signature, expected_sig);
    assert_eq!(signed.folder, "rusdi-risa-2026/sessions/RR-482A");
    assert_eq!(signed.public_id, "social");
    assert!(signed.overwrite);
    assert_eq!(signed.resource_type, "image");
    assert_eq!(
        signed.upload_url,
        "https://api.cloudinary.com/v1_1/demo-cloud/image/upload"
    );
}

#[test]
fn webhook_signature_verification_is_strict_and_case_insensitive_hex() {
    let secret = SecretString::from("super_secret_api_key".to_owned());
    let body = br#"{"public_id":"rusdi-risa-2026/sessions/RR-482A/social"}"#;
    let ts = "1767008535";

    let mut hasher = Sha256::new();
    hasher.update(body);
    hasher.update(ts.as_bytes());
    hasher.update(b"super_secret_api_key");
    let valid_sig = hex::encode(hasher.finalize());

    assert!(verify_cloudinary_signature(body, ts, &valid_sig, &secret));
    assert!(verify_cloudinary_signature(
        body,
        ts,
        &valid_sig.to_ascii_uppercase(),
        &secret
    ));
    assert!(!verify_cloudinary_signature(
        br#"{"public_id":"tampered"}"#,
        ts,
        &valid_sig,
        &secret
    ));
    assert!(!verify_cloudinary_signature(
        body,
        "1767008536",
        &valid_sig,
        &secret
    ));
    assert!(!verify_cloudinary_signature(body, ts, "", &secret));
    assert!(!verify_cloudinary_signature(body, "", &valid_sig, &secret));
    assert!(!verify_cloudinary_signature(body, ts, "deadbeef", &secret));
}

#[test]
fn url_builders_insert_named_transform_and_attachment_flag() {
    let url = "https://res.cloudinary.com/demo/image/upload/v123/rusdi-risa-2026/sessions/RR-482A/social.webp";
    let thumb = insert_wall_thumbnail(url, "t_rr_wall_thumb");
    assert_eq!(
        thumb,
        "https://res.cloudinary.com/demo/image/upload/t_rr_wall_thumb/v123/rusdi-risa-2026/sessions/RR-482A/social.webp"
    );
    // Idempotent when called twice.
    assert_eq!(insert_wall_thumbnail(&thumb, "t_rr_wall_thumb"), thumb);

    let dl = insert_attachment_download(url, "Rusdi-Risa-RR-482A.webp");
    assert_eq!(
        dl,
        "https://res.cloudinary.com/demo/image/upload/fl_attachment:Rusdi-Risa-RR-482A/v123/rusdi-risa-2026/sessions/RR-482A/social.webp"
    );

    let sanitized = insert_attachment_download(url, "a/b c!?.jpg");
    assert!(sanitized.contains("/upload/fl_attachment:abc/"));
}

#[tokio::test]
async fn delete_asset_handles_ok_not_found_and_http_error() {
    let server = MockServer::start().await;
    let adapter = CloudinaryAdapter::new(test_config(server.uri()), reqwest::Client::new());

    Mock::given(method("POST"))
        .and(path("/demo-cloud/image/destroy"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"result": "ok"})))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    adapter
        .delete_asset("rusdi-risa-2026/sessions/RR-482A/social", "image")
        .await
        .unwrap();

    Mock::given(method("POST"))
        .and(path("/demo-cloud/image/destroy"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"result": "not found"})),
        )
        .up_to_n_times(1)
        .mount(&server)
        .await;

    adapter
        .delete_asset("rusdi-risa-2026/sessions/RR-482A/missing", "image")
        .await
        .unwrap();

    Mock::given(method("POST"))
        .and(path("/demo-cloud/video/destroy"))
        .respond_with(ResponseTemplate::new(500).set_body_string("upstream failure"))
        .mount(&server)
        .await;

    let err = adapter
        .delete_asset("rusdi-risa-2026/sessions/RR-482A/greeting", "video")
        .await
        .unwrap_err();
    assert!(matches!(err, DomainError::StorageError(_)));
}
