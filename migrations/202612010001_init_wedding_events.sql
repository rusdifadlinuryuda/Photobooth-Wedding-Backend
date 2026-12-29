-- ============================================================================
-- Migration 0001: Wedding Events Configuration (Multi-Event Ready)
-- ============================================================================

CREATE TABLE wedding_events (
    id                  UUID PRIMARY KEY,
    slug                VARCHAR(64) NOT NULL UNIQUE,
    couple_names        VARCHAR(120) NOT NULL,
    event_date          DATE NOT NULL,
    venue_name          VARCHAR(160) NOT NULL,
    hashtag             VARCHAR(64) NOT NULL,
    active_theme        VARCHAR(32) NOT NULL DEFAULT 'ivory-atelier'
                        CHECK (active_theme IN ('ivory-atelier', 'ballroom-nocturne')),
    max_print_copies    SMALLINT NOT NULL DEFAULT 2
                        CHECK (max_print_copies BETWEEN 1 AND 10),
    live_wall_enabled   BOOLEAN NOT NULL DEFAULT TRUE,
    admin_pin_hash      TEXT NOT NULL,
    kiosk_secret_hash   TEXT NOT NULL,
    retention_days      SMALLINT NOT NULL DEFAULT 30,
    config_json         JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

COMMENT ON TABLE wedding_events IS
    'Core wedding event settings for Lumina Atelier Booth (default: rusdi-risa-2026).';
