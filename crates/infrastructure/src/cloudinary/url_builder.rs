/// Inserts the single locked named transformation (`t_rr_wall_thumb`) after `/upload/`.
pub fn insert_wall_thumbnail(secure_url: &str, named_transform: &str) -> String {
    let marker = "/upload/";
    let token = format!("{named_transform}/");
    let Some(idx) = secure_url.find(marker) else {
        return secure_url.to_owned();
    };
    let insert_at = idx + marker.len();
    let rest = &secure_url[insert_at..];
    if rest.starts_with(&token) {
        return secure_url.to_owned();
    }
    format!("{}{token}{rest}", &secure_url[..insert_at])
}

/// Inserts `fl_attachment:<sanitized_stem>/` after `/upload/` (zero extra transforms).
pub fn insert_attachment_download(secure_url: &str, filename: &str) -> String {
    let marker = "/upload/";
    let Some(idx) = secure_url.find(marker) else {
        return secure_url.to_owned();
    };
    let stem = filename.rsplit_once('.').map_or(filename, |(base, _)| base);
    let clean: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let final_name = if clean.is_empty() {
        "Rusdi-Risa-Photo"
    } else {
        clean.as_str()
    };
    let insert_at = idx + marker.len();
    format!(
        "{}fl_attachment:{final_name}/{}",
        &secure_url[..insert_at],
        &secure_url[insert_at..]
    )
}
