-- ============================================================================
-- Migration 0002: Photobooth Templates & Photo Sessions
-- ============================================================================

CREATE TABLE photobooth_templates (
    id                  VARCHAR(64) PRIMARY KEY,
    event_id            UUID NOT NULL REFERENCES wedding_events(id) ON DELETE CASCADE,
    version             VARCHAR(16) NOT NULL DEFAULT '2.0.0',
    name                VARCHAR(120) NOT NULL,
    category            VARCHAR(32) NOT NULL,
    format_type         VARCHAR(24) NOT NULL,
    slot_count          SMALLINT NOT NULL CHECK (slot_count BETWEEN 1 AND 6),
    enabled             BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order          SMALLINT NOT NULL DEFAULT 100,
    spec_json           JSONB NOT NULL,
    usage_count         INTEGER NOT NULL DEFAULT 0,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TYPE capture_mode_enum AS ENUM (
    'strip_2x6',
    'postcard_4r',
    'boomerang_gif',
    'video_greeting'
);

CREATE TYPE session_status_enum AS ENUM (
    'PENDING_UPLOAD',
    'READY',
    'FAILED'
);

CREATE TYPE moderation_status_enum AS ENUM (
    'APPROVED',
    'HIDDEN_BY_GUEST',
    'HIDDEN_BY_ADMIN'
);

CREATE TABLE photo_sessions (
    id                      UUID PRIMARY KEY,
    event_id                UUID NOT NULL REFERENCES wedding_events(id) ON DELETE CASCADE,
    kiosk_device_id         VARCHAR(64) NOT NULL,
    short_code              VARCHAR(12) NOT NULL UNIQUE,
    access_token            VARCHAR(32) NOT NULL,
    capture_mode            capture_mode_enum NOT NULL,
    template_id             VARCHAR(64) REFERENCES photobooth_templates(id),
    filter_id               VARCHAR(48) NOT NULL DEFAULT 'natural-true',
    status                  session_status_enum NOT NULL DEFAULT 'PENDING_UPLOAD',
    moderation_status       moderation_status_enum NOT NULL DEFAULT 'APPROVED',
    allow_live_wall         BOOLEAN NOT NULL DEFAULT TRUE,
    print_copies_requested  SMALLINT NOT NULL DEFAULT 0,
    print_status            VARCHAR(24) NOT NULL DEFAULT 'NONE',
    guest_wish_text         VARCHAR(280),
    signature_svg_path      TEXT,
    captured_at             TIMESTAMPTZ NOT NULL,
    synced_at               TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    download_count          INTEGER NOT NULL DEFAULT 0
);
