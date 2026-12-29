-- ============================================================================
-- Migration 0003: Cloudinary Media Assets & Delivery Requests (UU PDP Safe)
-- ============================================================================

CREATE TYPE asset_kind_enum AS ENUM (
    'COMPOSITE_SOCIAL_WEBP',
    'COMPOSITE_PRINT_300DPI',
    'BOOMERANG_GIF',
    'VIDEO_GREETING'
);

CREATE TABLE media_assets (
    id                      UUID PRIMARY KEY,
    session_id              UUID NOT NULL REFERENCES photo_sessions(id) ON DELETE CASCADE,
    kind                    asset_kind_enum NOT NULL,
    cloudinary_public_id    VARCHAR(255) NOT NULL UNIQUE,
    cloudinary_asset_id     VARCHAR(64),
    secure_url              TEXT NOT NULL,
    resource_type           VARCHAR(16) NOT NULL DEFAULT 'image',
    format                  VARCHAR(16) NOT NULL,
    width                   INTEGER NOT NULL,
    height                  INTEGER NOT NULL,
    byte_size               INTEGER NOT NULL,
    checksum_sha256         VARCHAR(64),
    uploaded_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (session_id, kind)
);

CREATE TABLE delivery_requests (
    id                  UUID PRIMARY KEY,
    session_id          UUID NOT NULL REFERENCES photo_sessions(id) ON DELETE CASCADE,
    channel             VARCHAR(16) NOT NULL CHECK (channel IN ('EMAIL', 'WHATSAPP_LINK')),
    recipient_masked    VARCHAR(120) NOT NULL,
    recipient_ephemeral TEXT,
    status              VARCHAR(24) NOT NULL DEFAULT 'QUEUED'
                        CHECK (status IN ('QUEUED', 'SENT', 'FAILED', 'PURGED')),
    provider_used       VARCHAR(24),
    provider_msg_id     VARCHAR(128),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    sent_at             TIMESTAMPTZ
);
