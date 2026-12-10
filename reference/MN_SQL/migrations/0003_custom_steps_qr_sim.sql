-- MN_SQL Phase 3+ Upgrade: Custom Workflow Steps (1..20), QR Check-in Tokens & Simulated Staff

ALTER TABLE users ADD COLUMN is_simulated INTEGER NOT NULL DEFAULT 0;

ALTER TABLE work_items ADD COLUMN qr_token TEXT;
CREATE UNIQUE INDEX IF NOT EXISTS idx_work_items_qr_token
    ON work_items (qr_token) WHERE qr_token IS NOT NULL;

ALTER TABLE work_item_steps ADD COLUMN step_code TEXT;
ALTER TABLE work_item_steps ADD COLUMN step_title TEXT;
ALTER TABLE work_item_steps ADD COLUMN requires_qc INTEGER NOT NULL DEFAULT 1;
ALTER TABLE work_item_steps ADD COLUMN qr_token TEXT;
CREATE UNIQUE INDEX IF NOT EXISTS idx_work_item_steps_qr_token
    ON work_item_steps (qr_token) WHERE qr_token IS NOT NULL;

UPDATE work_items SET qr_token = 'qr_' || id WHERE qr_token IS NULL;
UPDATE work_item_steps SET qr_token = 'qr_' || id WHERE qr_token IS NULL;
