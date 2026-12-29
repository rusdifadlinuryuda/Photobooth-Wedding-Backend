-- ============================================================================
-- Migration 0004: Transactional Outbox Queue & Kiosk Heartbeats
-- ============================================================================

CREATE TABLE outbox_jobs (
    id                  UUID PRIMARY KEY,
    job_type            VARCHAR(48) NOT NULL,
    payload             JSONB NOT NULL,
    status              VARCHAR(20) NOT NULL DEFAULT 'PENDING'
                        CHECK (status IN ('PENDING', 'PROCESSING', 'DONE', 'DEAD')),
    attempts            SMALLINT NOT NULL DEFAULT 0,
    max_attempts        SMALLINT NOT NULL DEFAULT 5,
    run_after           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    locked_at           TIMESTAMPTZ,
    last_error          TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE kiosk_heartbeats (
    kiosk_device_id     VARCHAR(64) PRIMARY KEY,
    event_id            UUID NOT NULL REFERENCES wedding_events(id) ON DELETE CASCADE,
    printer_status      VARCHAR(24) NOT NULL,
    paper_remaining     INTEGER NOT NULL DEFAULT 0,
    camera_connected    BOOLEAN NOT NULL DEFAULT TRUE,
    pending_sync_count  INTEGER NOT NULL DEFAULT 0,
    avg_fps             REAL NOT NULL DEFAULT 60.0,
    storage_used_pct    REAL NOT NULL DEFAULT 0.0,
    last_seen_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
