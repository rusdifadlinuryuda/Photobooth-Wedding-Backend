-- no-transaction
-- ============================================================================
-- Migration 0006: Guest Name & Voice Note Audio Support
-- ============================================================================

ALTER TYPE asset_kind_enum ADD VALUE IF NOT EXISTS 'VOICE_NOTE_AUDIO';

ALTER TABLE photo_sessions
    ADD COLUMN IF NOT EXISTS guest_name VARCHAR(120);

ALTER TABLE photo_sessions
    DROP CONSTRAINT IF EXISTS photo_sessions_template_id_fkey;
