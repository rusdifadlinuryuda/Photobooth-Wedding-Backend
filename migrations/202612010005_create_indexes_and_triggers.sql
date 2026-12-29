-- ============================================================================
-- Migration 0005: Strategic Partial Indexes & updated_at Trigger
-- ============================================================================

CREATE INDEX idx_sessions_live_wall
    ON photo_sessions (event_id, captured_at DESC)
    WHERE status = 'READY'
      AND allow_live_wall = TRUE
      AND moderation_status = 'APPROVED';

CREATE INDEX idx_sessions_short_code
    ON photo_sessions (short_code);

CREATE INDEX idx_media_assets_session
    ON media_assets (session_id);

CREATE INDEX idx_outbox_pending_run
    ON outbox_jobs (run_after ASC)
    WHERE status = 'PENDING';

CREATE OR REPLACE FUNCTION set_updated_at_timestamp()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER trg_wedding_events_updated_at
    BEFORE UPDATE ON wedding_events
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at_timestamp();

CREATE TRIGGER trg_photobooth_templates_updated_at
    BEFORE UPDATE ON photobooth_templates
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at_timestamp();
