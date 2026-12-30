use api::templates::{GuestGalleryPendingTemplate, GuestGalleryTemplate};
use askama::Template;

#[test]
fn guest_gallery_renders_under_8kb_and_auto_escapes_xss() {
    let tpl = GuestGalleryTemplate {
        couple_names: "Rusdi & Risa".to_owned(),
        hashtag: "#RusdiRisaForever".to_owned(),
        short_code: "RR-482A".to_owned(),
        guest_name: Some("Budi Santoso".to_owned()),
        voice_note_url: Some("https://storage.test.neon.tech/uploads/vn.webm".to_owned()),
        primary_image_url:
            "https://res.cloudinary.com/demo/image/upload/v1/rusdi-risa-2026/sessions/RR-482A/social.webp"
                .to_owned(),
        primary_download_url:
            "https://res.cloudinary.com/demo/image/upload/fl_attachment:Rusdi-Risa-RR-482A/v1/rusdi-risa-2026/sessions/RR-482A/social.webp"
                .to_owned(),
        whatsapp_share_url: "https://wa.me/?text=Kenangan%20Rusdi%20%26%20Risa".to_owned(),
        guest_wish_text: Some("Bahagia selalu! <script>alert(1)</script>".to_owned()),
        signature_svg_path: Some("M 12 40 Q 25 18 44 36".to_owned()),
    };

    let html = tpl.render().expect("render guest gallery template");
    assert!(
        html.len() < 8_192,
        "Expected SSR HTML < 8192 bytes, got {} bytes",
        html.len()
    );
    assert!(html.contains("noindex, nofollow"));
    assert!(html.contains("fl_attachment:Rusdi-Risa-RR-482A"));
    assert!(html.contains("https://wa.me/?text="));
    assert!(html.contains("M 12 40 Q 25 18 44 36"));
    assert!(html.contains("Budi Santoso"));
    assert!(html.contains("<audio controls"));
    assert!(html.contains("https://storage.test.neon.tech/uploads/vn.webm"));
    assert!(!html.contains("<script>alert(1)</script>"));
    assert!(
        html.contains("&lt;script&gt;alert(1)&lt;/script&gt;")
            || html.contains("&#60;script&#62;alert(1)&#60;/script&#62;"),
        "Expected escaped script tag in rendered HTML"
    );
    println!("GUEST_GALLERY_HTML_BYTES={}", html.len());
}

#[test]
fn guest_gallery_pending_renders_auto_refresh_and_copy() {
    let tpl = GuestGalleryPendingTemplate {
        couple_names: "Rusdi & Risa".to_owned(),
        hashtag: "#RusdiRisaForever".to_owned(),
        short_code: "RR-777K".to_owned(),
    };

    let html = tpl.render().expect("render pending template");
    assert!(html.contains("http-equiv=\"refresh\""));
    assert!(html.contains("content=\"10\""));
    assert!(html.contains("RR-777K"));
    assert!(html.contains("Kenangan Anda sedang dikirim dari booth"));
}
