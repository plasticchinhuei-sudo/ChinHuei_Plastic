-- MN_SQL Phase 2 Migration: Short-lived one-time PKCE auth codes for PC / SketchUp broker login

CREATE TABLE IF NOT EXISTS pc_auth_codes (
    code_hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    code_challenge TEXT NOT NULL,
    client_source TEXT NOT NULL CHECK (client_source IN ('PC_DESKTOP', 'SKETCHUP_PLUGIN', 'EXTERNAL')),
    device_id TEXT,
    expires_at TEXT NOT NULL,
    consumed_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_pc_auth_codes_expires ON pc_auth_codes (expires_at);
