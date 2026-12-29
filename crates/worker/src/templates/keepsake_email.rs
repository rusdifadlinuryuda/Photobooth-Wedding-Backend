use askama::Template;
use domain::errors::DomainError;

#[derive(Debug, Clone, Template)]
#[template(path = "emails/keepsake_ready.html")]
pub struct KeepsakeEmailTemplate {
    pub couple_names: String,
    pub hashtag: String,
    pub short_code: String,
    pub share_url: String,
    pub preview_image_url: Option<String>,
}

/// Renders both email-safe HTML and a clean plain-text fallback body.
pub fn render_keepsake_email(tpl: &KeepsakeEmailTemplate) -> Result<(String, String), DomainError> {
    let html = tpl
        .render()
        .map_err(|e| DomainError::MailerError(format!("Email template render failed: {e}")))?;

    let text = format!(
        "{}\n{}\nKode Sesi: {}\n\nTerima kasih telah merayakan hari bahagia kami.\nBuka & simpan foto Anda di:\n{}\n\nLumina Atelier Booth — alamat email Anda tidak disimpan permanen setelah pengiriman.",
        tpl.couple_names, tpl.hashtag, tpl.short_code, tpl.share_url
    );

    Ok((html, text))
}
