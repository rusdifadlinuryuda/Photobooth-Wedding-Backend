mod api_mock_state;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use api::build_router;
use api_mock_state::{TEST_ADMIN_PIN, TEST_CLD_SECRET, TEST_EVENT_SLUG, build_test_state};
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use tower::ServiceExt;
use uuid::Uuid;

async fn read_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

fn signed_kiosk_post(
    auth: &application::use_cases::AuthService,
    uri: &str,
    payload: &Value,
) -> Request<Body> {
    let body_bytes = serde_json::to_vec(payload).unwrap();
    let ts = OffsetDateTime::now_utc().unix_timestamp();
    let sig = auth.sign_kiosk_request("kiosk-ballroom-01", ts, &body_bytes);

    Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-kiosk-id", "kiosk-ballroom-01")
        .header("x-kiosk-timestamp", ts.to_string())
        .header("x-kiosk-signature", sig)
        .body(Body::from(body_bytes))
        .unwrap()
}

#[tokio::test]
async fn healthz_and_readyz_respond_correctly() {
    let ready = Arc::new(AtomicBool::new(true));
    let (state, _) = build_test_state(ready.clone());
    let app = build_router(state);

    let r_health = app
        .clone()
        .oneshot(Request::get("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(r_health.status(), StatusCode::OK);
    assert!(r_health.headers().contains_key("x-request-id"));

    let r_ready = app
        .clone()
        .oneshot(Request::get("/readyz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(r_ready.status(), StatusCode::OK);

    ready.store(false, Ordering::Release);
    let r_down = app
        .oneshot(Request::get("/readyz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(r_down.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        r_down.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/problem+json"
    );
}

#[tokio::test]
async fn kiosk_hmac_sign_sync_ssr_and_json_gallery_flow() {
    let (state, auth) = build_test_state(Arc::new(AtomicBool::new(true)));
    let app = build_router(state);

    // Unsigned sign-upload rejected with RFC 9457 401.
    let unsigned = app
        .clone()
        .oneshot(
            Request::post("/v1/media/sign-upload")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unsigned.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        unsigned.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/problem+json"
    );

    // Valid HMAC sign-upload succeeds.
    let sign_req = signed_kiosk_post(
        &auth,
        "/v1/media/sign-upload",
        &json!({
            "eventSlug": TEST_EVENT_SLUG,
            "shortCode": "RR-482A",
            "kind": "COMPOSITE_SOCIAL_WEBP",
            "byteSize": 250000
        }),
    );
    let sign_resp = app.clone().oneshot(sign_req).await.unwrap();
    assert_eq!(sign_resp.status(), StatusCode::OK);
    let sign_json = read_json(sign_resp).await;
    assert_eq!(sign_json["folder"], "rusdi-risa-2026/sessions/RR-482A");

    // Valid HMAC session sync commits READY + broadcasts Live Wall event.
    let session_id = Uuid::now_v7();
    let sync_req = signed_kiosk_post(
        &auth,
        "/v1/kiosk/sessions/sync",
        &json!({
            "id": session_id,
            "eventSlug": TEST_EVENT_SLUG,
            "kioskDeviceId": "kiosk-ballroom-01",
            "shortCode": "RR-482A",
            "captureMode": "strip_2x6",
            "templateId": "rr-ivory-gold-strip-01",
            "filterId": "warm-ivory-film",
            "allowLiveWall": true,
            "printCopiesRequested": 2,
            "printStatus": "PRINTED",
            "guestWishText": "Bahagia selalu Rusdi & Risa!",
            "signatureSvgPath": "M 12 40 Q 25 18 44 36",
            "capturedAt": "2026-12-29T11:42:15Z",
            "assets": [{
                "kind": "COMPOSITE_SOCIAL_WEBP",
                "cloudinaryPublicId": "rusdi-risa-2026/sessions/RR-482A/social",
                "secureUrl": "https://res.cloudinary.com/demo/image/upload/v1/social.webp",
                "format": "webp",
                "width": 600,
                "height": 1800,
                "byteSize": 294120
            }]
        }),
    );
    let sync_resp = app.clone().oneshot(sync_req).await.unwrap();
    let sync_status = sync_resp.status();
    let sync_json = read_json(sync_resp).await;
    assert_eq!(sync_status, StatusCode::OK, "sync failed: {sync_json}");
    assert_eq!(sync_json["status"], "READY");
    assert_eq!(sync_json["liveWallBroadcasted"], true);

    // Askama SSR micro-gallery < 8 KB with noindex header.
    let ssr = app
        .clone()
        .oneshot(Request::get("/p/RR-482A").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(ssr.status(), StatusCode::OK);
    assert_eq!(
        ssr.headers().get("x-robots-tag").unwrap(),
        "noindex, nofollow"
    );
    let html_bytes = ssr.into_body().collect().await.unwrap().to_bytes();
    assert!(html_bytes.len() < 8_192);

    // JSON gallery + email enqueue.
    let gal = app
        .clone()
        .oneshot(
            Request::get("/v1/gallery/RR-482A")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(gal.status(), StatusCode::OK);

    let email_resp = app
        .oneshot(
            Request::post("/v1/gallery/RR-482A/email")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"email":"tamu@example.com"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(email_resp.status(), StatusCode::ACCEPTED);
}

#[tokio::test]
async fn admin_pin_jwt_dashboard_moderation_settings_and_export() {
    let (state, auth) = build_test_state(Arc::new(AtomicBool::new(true)));
    let app = build_router(state);

    let bad_login = app
        .clone()
        .oneshot(
            Request::post("/v1/admin/auth/pin")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"eventSlug": TEST_EVENT_SLUG, "pin": "000000"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_login.status(), StatusCode::UNAUTHORIZED);

    let login = app
        .clone()
        .oneshot(
            Request::post("/v1/admin/auth/pin")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"eventSlug": TEST_EVENT_SLUG, "pin": TEST_ADMIN_PIN}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    let login_json = read_json(login).await;
    let bearer = format!("Bearer {}", login_json["accessToken"].as_str().unwrap());

    // Seed session so moderation has a target.
    let session_id = Uuid::now_v7();
    let sync_req = signed_kiosk_post(
        &auth,
        "/v1/kiosk/sessions/sync",
        &json!({
            "id": session_id,
            "eventSlug": TEST_EVENT_SLUG,
            "kioskDeviceId": "kiosk-ballroom-01",
            "shortCode": "RR-555K",
            "captureMode": "strip_2x6",
            "filterId": "natural-true",
            "allowLiveWall": true,
            "printCopiesRequested": 1,
            "printStatus": "NONE",
            "capturedAt": "2026-12-29T12:00:00Z",
            "assets": [{
                "kind": "COMPOSITE_SOCIAL_WEBP",
                "cloudinaryPublicId": "rusdi-risa-2026/sessions/RR-555K/social",
                "secureUrl": "https://res.cloudinary.com/demo/image/upload/v1/555.webp",
                "format": "webp",
                "width": 600,
                "height": 1800,
                "byteSize": 200000
            }]
        }),
    );
    let sync_resp = app.clone().oneshot(sync_req).await.unwrap();
    let sync_status = sync_resp.status();
    let sync_body = read_json(sync_resp).await;
    assert_eq!(
        sync_status,
        StatusCode::OK,
        "admin sync failed: {sync_body}"
    );

    let dash = app
        .clone()
        .oneshot(
            Request::get("/v1/admin/dashboard")
                .header(header::AUTHORIZATION, &bearer)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dash.status(), StatusCode::OK);

    let mod_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/v1/admin/sessions/{session_id}/moderation"))
                .header(header::AUTHORIZATION, &bearer)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"eventSlug": TEST_EVENT_SLUG, "status": "HIDDEN_BY_ADMIN"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mod_resp.status(), StatusCode::OK);

    let hidden_gal = app
        .clone()
        .oneshot(
            Request::get("/v1/gallery/RR-555K")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hidden_gal.status(), StatusCode::NOT_FOUND);

    let theme_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/v1/admin/events/{TEST_EVENT_SLUG}/settings"))
                .header(header::AUTHORIZATION, &bearer)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"activeTheme": "ballroom-nocturne"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(theme_resp.status(), StatusCode::OK);
    let theme_json = read_json(theme_resp).await;
    assert_eq!(theme_json["activeTheme"], "ballroom-nocturne");

    let manifest = app
        .oneshot(
            Request::get(format!(
                "/v1/admin/events/{TEST_EVENT_SLUG}/export-manifest"
            ))
            .header(header::AUTHORIZATION, &bearer)
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(manifest.status(), StatusCode::OK);
}

#[tokio::test]
async fn cloudinary_webhook_and_openapi_spec_work() {
    let (state, _) = build_test_state(Arc::new(AtomicBool::new(true)));
    let app = build_router(state);

    let body = br#"{"public_id":"rusdi-risa-2026/sessions/RR-482A/social"}"#;
    let ts = "1767008535";
    let mut h = Sha256::new();
    h.update(body);
    h.update(ts.as_bytes());
    h.update(TEST_CLD_SECRET.as_bytes());
    let valid_sig = hex::encode(h.finalize());

    let bad = app
        .clone()
        .oneshot(
            Request::post("/v1/webhooks/cloudinary")
                .header("x-cld-timestamp", ts)
                .header("x-cld-signature", "bad")
                .body(Body::from(&body[..]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::UNAUTHORIZED);

    let ok = app
        .clone()
        .oneshot(
            Request::post("/v1/webhooks/cloudinary")
                .header("x-cld-timestamp", ts)
                .header("x-cld-signature", valid_sig)
                .body(Body::from(&body[..]))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);

    let spec_resp = app
        .oneshot(Request::get("/openapi.json").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(spec_resp.status(), StatusCode::OK);
    let spec = read_json(spec_resp).await;
    assert!(spec["paths"]["/v1/kiosk/sessions/sync"].is_object());
    assert!(spec["paths"]["/v1/guest/media/upload"].is_object());
    assert!(spec["paths"]["/v1/guest/sessions/sync"].is_object());
    assert!(spec["paths"]["/p/{short_code}"].is_object());
}

#[tokio::test]
async fn guest_photo_and_voice_note_upload_sync_and_view_together() {
    let (state, _) = build_test_state(Arc::new(AtomicBool::new(true)));
    let app = build_router(state);

    // 1. Upload guest photo
    let photo_resp = app
        .clone()
        .oneshot(
            Request::post(
                "/v1/guest/media/upload?eventSlug=rusdi-risa-2026&shortCode=RR-923G&guestName=Budi%20Santoso&kind=COMPOSITE_SOCIAL_WEBP&format=webp",
            )
            .header(header::CONTENT_TYPE, "image/webp")
            .body(Body::from(vec![1u8, 2, 3, 4]))
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(photo_resp.status(), StatusCode::CREATED);
    let photo_json = read_json(photo_resp).await;
    assert_eq!(
        photo_json["objectKey"],
        "rusdi-risa-2026/guests/budi-santoso-RR-923G/budi-santoso-social.webp"
    );

    // 2. Upload guest voice note into the exact same guest folder
    let vn_resp = app
        .clone()
        .oneshot(
            Request::post(
                "/v1/guest/media/upload?eventSlug=rusdi-risa-2026&shortCode=RR-923G&guestName=Budi%20Santoso&kind=VOICE_NOTE_AUDIO&format=webm",
            )
            .header(header::CONTENT_TYPE, "audio/webm")
            .body(Body::from(vec![5u8, 6, 7, 8]))
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(vn_resp.status(), StatusCode::CREATED);
    let vn_json = read_json(vn_resp).await;
    assert_eq!(
        vn_json["objectKey"],
        "rusdi-risa-2026/guests/budi-santoso-RR-923G/budi-santoso-voice-note.webm"
    );

    // 3. Sync both assets together under one session
    let session_id = Uuid::now_v7();
    let sync_resp = app
        .clone()
        .oneshot(
            Request::post("/v1/guest/sessions/sync")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "id": session_id,
                        "eventSlug": TEST_EVENT_SLUG,
                        "kioskDeviceId": "mobile-web",
                        "shortCode": "RR-923G",
                        "guestName": "Budi Santoso",
                        "captureMode": "strip_2x6",
                        "templateId": "rr-sage-mauve-strip-3",
                        "filterId": "natural-true",
                        "allowLiveWall": true,
                        "printCopiesRequested": 1,
                        "printStatus": "NONE",
                        "capturedAt": "2027-01-18T11:00:00Z",
                        "assets": [
                            {
                                "kind": "COMPOSITE_SOCIAL_WEBP",
                                "cloudinaryPublicId": photo_json["objectKey"],
                                "secureUrl": photo_json["secureUrl"],
                                "format": "webp",
                                "width": 600,
                                "height": 1800,
                                "byteSize": 4
                            },
                            {
                                "kind": "VOICE_NOTE_AUDIO",
                                "cloudinaryPublicId": vn_json["objectKey"],
                                "secureUrl": vn_json["secureUrl"],
                                "format": "webm",
                                "width": 0,
                                "height": 0,
                                "byteSize": 4
                            }
                        ]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sync_resp.status(), StatusCode::OK);

    // 4. Unified JSON gallery returns guestName + voiceNoteUrl + photo asset together
    let gal_resp = app
        .clone()
        .oneshot(
            Request::get("/v1/gallery/RR-923G")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(gal_resp.status(), StatusCode::OK);
    let gal_json = read_json(gal_resp).await;
    assert_eq!(gal_json["guestName"], "Budi Santoso");
    assert_eq!(gal_json["voiceNoteUrl"], vn_json["secureUrl"]);

    // 5. SSR share page displays both guest name & audio player
    let ssr_resp = app
        .clone()
        .oneshot(Request::get("/p/RR-923G").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(ssr_resp.status(), StatusCode::OK);
    let html = String::from_utf8(
        ssr_resp
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("Budi Santoso"));
    assert!(html.contains("<audio controls"));
    assert!(html.len() < 8_192);

    // 6. Live wall snapshot returns guestName + voiceNoteUrl
    let wall_resp = app
        .oneshot(
            Request::get(format!("/v1/events/{TEST_EVENT_SLUG}/live-wall/snapshot"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(wall_resp.status(), StatusCode::OK);
    let wall_json = read_json(wall_resp).await;
    assert_eq!(wall_json["items"][0]["guestName"], "Budi Santoso");
    assert_eq!(wall_json["items"][0]["voiceNoteUrl"], vn_json["secureUrl"]);
}
