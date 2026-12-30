pub const SELECT_ASSETS_BY_SESSION: &str = "\
    SELECT id, session_id, kind::text AS kind, cloudinary_public_id, cloudinary_asset_id, \
           secure_url, resource_type, format, width, height, byte_size, checksum_sha256, uploaded_at \
    FROM media_assets WHERE session_id = $1 ORDER BY uploaded_at ASC";

pub const SELECT_ASSETS_BY_SESSIONS: &str = "\
    SELECT id, session_id, kind::text AS kind, cloudinary_public_id, cloudinary_asset_id, \
           secure_url, resource_type, format, width, height, byte_size, checksum_sha256, uploaded_at \
    FROM media_assets WHERE session_id = ANY($1) ORDER BY uploaded_at ASC";

pub const UPSERT_SESSION: &str = "\
    INSERT INTO photo_sessions ( \
        id, event_id, kiosk_device_id, short_code, access_token, capture_mode, \
        template_id, filter_id, status, moderation_status, allow_live_wall, \
        print_copies_requested, print_status, guest_wish_text, signature_svg_path, \
        captured_at, synced_at, download_count, guest_name \
    ) VALUES ( \
        $1, $2, $3, $4, $5, $6::capture_mode_enum, $7, $8, $9::session_status_enum, \
        $10::moderation_status_enum, $11, $12, $13, $14, $15, $16, $17, $18, $19 \
    ) ON CONFLICT (id) DO UPDATE SET \
        kiosk_device_id = EXCLUDED.kiosk_device_id, \
        template_id = EXCLUDED.template_id, \
        filter_id = EXCLUDED.filter_id, \
        status = EXCLUDED.status, \
        moderation_status = EXCLUDED.moderation_status, \
        allow_live_wall = EXCLUDED.allow_live_wall, \
        print_copies_requested = EXCLUDED.print_copies_requested, \
        print_status = EXCLUDED.print_status, \
        guest_wish_text = EXCLUDED.guest_wish_text, \
        signature_svg_path = EXCLUDED.signature_svg_path, \
        guest_name = COALESCE(EXCLUDED.guest_name, photo_sessions.guest_name), \
        synced_at = EXCLUDED.synced_at \
    RETURNING id, event_id, kiosk_device_id, short_code, access_token, guest_name, \
              capture_mode::text AS capture_mode, template_id, filter_id, \
              status::text AS status, moderation_status::text AS moderation_status, \
              allow_live_wall, print_copies_requested, print_status, guest_wish_text, \
              signature_svg_path, captured_at, synced_at, download_count";

pub const UPSERT_ASSET: &str = "\
    INSERT INTO media_assets ( \
        id, session_id, kind, cloudinary_public_id, cloudinary_asset_id, secure_url, \
        resource_type, format, width, height, byte_size, checksum_sha256, uploaded_at \
    ) VALUES ( \
        $1, $2, $3::asset_kind_enum, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13 \
    ) ON CONFLICT (session_id, kind) DO UPDATE SET \
        cloudinary_public_id = EXCLUDED.cloudinary_public_id, \
        cloudinary_asset_id = EXCLUDED.cloudinary_asset_id, \
        secure_url = EXCLUDED.secure_url, \
        resource_type = EXCLUDED.resource_type, \
        format = EXCLUDED.format, \
        width = EXCLUDED.width, \
        height = EXCLUDED.height, \
        byte_size = EXCLUDED.byte_size, \
        checksum_sha256 = EXCLUDED.checksum_sha256, \
        uploaded_at = EXCLUDED.uploaded_at \
    RETURNING id, session_id, kind::text AS kind, cloudinary_public_id, cloudinary_asset_id, \
              secure_url, resource_type, format, width, height, byte_size, checksum_sha256, \
              uploaded_at";

pub const SELECT_SESSION_BY_ID: &str = "\
    SELECT id, event_id, kiosk_device_id, short_code, access_token, guest_name, \
           capture_mode::text AS capture_mode, template_id, filter_id, \
           status::text AS status, moderation_status::text AS moderation_status, \
           allow_live_wall, print_copies_requested, print_status, guest_wish_text, \
           signature_svg_path, captured_at, synced_at, download_count \
    FROM photo_sessions WHERE id = $1";

pub const SELECT_SESSION_BY_SHORT_CODE: &str = "\
    SELECT id, event_id, kiosk_device_id, short_code, access_token, guest_name, \
           capture_mode::text AS capture_mode, template_id, filter_id, \
           status::text AS status, moderation_status::text AS moderation_status, \
           allow_live_wall, print_copies_requested, print_status, guest_wish_text, \
           signature_svg_path, captured_at, synced_at, download_count \
    FROM photo_sessions WHERE short_code = $1";

pub const SELECT_LIVE_WALL_SNAPSHOT: &str = "\
    SELECT id, event_id, kiosk_device_id, short_code, access_token, guest_name, \
           capture_mode::text AS capture_mode, template_id, filter_id, \
           status::text AS status, moderation_status::text AS moderation_status, \
           allow_live_wall, print_copies_requested, print_status, guest_wish_text, \
           signature_svg_path, captured_at, synced_at, download_count \
    FROM photo_sessions \
    WHERE event_id = $1 AND status = 'READY' \
      AND allow_live_wall = TRUE AND moderation_status = 'APPROVED' \
    ORDER BY captured_at DESC LIMIT $2";

pub const SELECT_EXPORT_MANIFEST: &str = "\
    SELECT id, event_id, kiosk_device_id, short_code, access_token, guest_name, \
           capture_mode::text AS capture_mode, template_id, filter_id, \
           status::text AS status, moderation_status::text AS moderation_status, \
           allow_live_wall, print_copies_requested, print_status, guest_wish_text, \
           signature_svg_path, captured_at, synced_at, download_count \
    FROM photo_sessions WHERE event_id = $1 ORDER BY captured_at ASC";

pub const UPDATE_SESSION_MODERATION: &str = "\
    UPDATE photo_sessions SET moderation_status = $2::moderation_status_enum \
    WHERE id = $1 \
    RETURNING id, event_id, kiosk_device_id, short_code, access_token, guest_name, \
              capture_mode::text AS capture_mode, template_id, filter_id, \
              status::text AS status, moderation_status::text AS moderation_status, \
              allow_live_wall, print_copies_requested, print_status, guest_wish_text, \
              signature_svg_path, captured_at, synced_at, download_count";
