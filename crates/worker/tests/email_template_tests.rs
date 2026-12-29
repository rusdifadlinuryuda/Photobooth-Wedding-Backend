use worker::templates::{KeepsakeEmailTemplate, render_keepsake_email};

#[test]
fn keepsake_email_renders_with_preview_and_escapes_html() {
    let tpl = KeepsakeEmailTemplate {
        couple_names: "Rusdi & Risa".to_owned(),
        hashtag: "#RusdiRisaForever".to_owned(),
        short_code: "RR-482A".to_owned(),
        share_url: "https://booth.rusdirisa.id/p/RR-482A".to_owned(),
        preview_image_url: Some(
            "https://res.cloudinary.com/demo/image/upload/t_rr_wall_thumb/social.webp".to_owned(),
        ),
    };

    let (html, text) = render_keepsake_email(&tpl).expect("render keepsake email");
    assert!(html.contains("Rusdi &amp; Risa") || html.contains("Rusdi &#38; Risa"));
    assert!(html.contains("RR-482A"));
    assert!(html.contains("t_rr_wall_thumb/social.webp"));
    assert!(html.contains("https://booth.rusdirisa.id/p/RR-482A"));
    assert!(html.contains("UU PDP"));
    assert!(text.contains("https://booth.rusdirisa.id/p/RR-482A"));
}

#[test]
fn keepsake_email_renders_cleanly_without_preview_image() {
    let tpl = KeepsakeEmailTemplate {
        couple_names: "Rusdi & Risa".to_owned(),
        hashtag: "#RusdiRisaForever".to_owned(),
        short_code: "RR-900B".to_owned(),
        share_url: "https://booth.rusdirisa.id/p/RR-900B".to_owned(),
        preview_image_url: None,
    };

    let (html, text) = render_keepsake_email(&tpl).expect("render keepsake email");
    assert!(!html.contains("<img "));
    assert!(html.contains("RR-900B"));
    assert!(text.contains("RR-900B"));
}
