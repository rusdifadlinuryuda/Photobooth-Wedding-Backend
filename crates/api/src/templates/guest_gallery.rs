use askama::Template;

#[derive(Debug, Clone, Template)]
#[template(path = "guest_gallery.html")]
pub struct GuestGalleryTemplate {
    pub couple_names: String,
    pub hashtag: String,
    pub short_code: String,
    pub guest_name: Option<String>,
    pub voice_note_url: Option<String>,
    pub primary_image_url: String,
    pub primary_download_url: String,
    pub whatsapp_share_url: String,
    pub guest_wish_text: Option<String>,
    pub signature_svg_path: Option<String>,
}

#[derive(Debug, Clone, Template)]
#[template(path = "guest_gallery_pending.html")]
pub struct GuestGalleryPendingTemplate {
    pub couple_names: String,
    pub hashtag: String,
    pub short_code: String,
}
