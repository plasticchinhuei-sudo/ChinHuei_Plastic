-- ChinHuei Composite Door Workflow D1 Schema (Independent from License DB)
-- Modeled on MN_SQL schema_ver = 1: RBAC, 7-step Composite ChinHuei workflow, QR check-in, QC & Audit logs, Realtime Sync

PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS registered_apps (
    app_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    app_type TEXT NOT NULL CHECK (app_type IN ('WEB', 'PC_RUST', 'SKETCHUP_PLUGIN', 'EXTERNAL')),
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

INSERT OR IGNORE INTO registered_apps (app_id, name, app_type) VALUES
    ('chinhuei_door_studio', 'CHIN HUEI Door Studio (PC)', 'PC_RUST'),
    ('chinhuei_workflow_web', 'CHIN HUEI Workflow Web Portal', 'WEB');

CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    google_sub TEXT UNIQUE,
    email TEXT NOT NULL UNIQUE,
    full_name TEXT NOT NULL,
    avatar_url TEXT,
    role TEXT NOT NULL DEFAULT 'VIEWER' CHECK (role IN ('ADMIN', 'MANAGER', 'OPERATOR', 'QC', 'VIEWER')),
    status TEXT NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'ACTIVE', 'SUSPENDED')),
    is_simulated INTEGER NOT NULL DEFAULT 0,
    permission_version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

-- Seed tai khoan Admin test mac dinh (admin / admin khi bat TEST_ADMIN_LOGIN_ENABLED)
INSERT OR IGNORE INTO users (
    id, google_sub, email, full_name, role, status, is_simulated, permission_version
) VALUES (
    'usr_admin_test', 'local:admin', 'admin@chinhuei.vn', 'ChinHuei Admin (Test)', 'ADMIN', 'ACTIVE', 0, 1
);

CREATE TABLE IF NOT EXISTS user_sessions (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    refresh_token_hash TEXT NOT NULL UNIQUE,
    client_source TEXT NOT NULL CHECK (client_source IN ('WEB', 'PC_DESKTOP', 'SKETCHUP_PLUGIN', 'EXTERNAL')),
    device_id TEXT,
    expires_at TEXT NOT NULL,
    revoked_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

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

CREATE TABLE IF NOT EXISTS workflow_templates (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT,
    step_count INTEGER NOT NULL,
    is_default INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS workflow_template_steps (
    workflow_id TEXT NOT NULL REFERENCES workflow_templates(id) ON DELETE CASCADE,
    step_no INTEGER NOT NULL CHECK (step_no BETWEEN 1 AND 20),
    code TEXT NOT NULL,
    title TEXT NOT NULL,
    requires_qc INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (workflow_id, step_no)
);

-- Dedicated default workflow for Composite ChinHuei (7 steps)
INSERT OR IGNORE INTO workflow_templates (id, name, description, step_count, is_default) VALUES
    (
        'chinhuei_composite_7_steps',
        'Quy trình sản xuất Cửa Nhựa Composite ChinHuei (7 bước)',
        'Quy trình chuẩn độc lập đồng bộ từ CHIN HUEI Door Studio đến xưởng sản xuất & QC',
        7,
        1
    );

INSERT OR IGNORE INTO workflow_template_steps (workflow_id, step_no, code, title, requires_qc) VALUES
    ('chinhuei_composite_7_steps', 1, 'B1', 'Tiếp nhận & Chốt đơn cửa Composite', 1),
    ('chinhuei_composite_7_steps', 2, 'B2', 'Thiết kế & Duyệt mẫu CAD 2D/3D', 1),
    ('chinhuei_composite_7_steps', 3, 'B3', 'Nesting phôi & Xuất G-code CNC', 1),
    ('chinhuei_composite_7_steps', 4, 'B4', 'Gia công CNC cánh & khung Composite', 1),
    ('chinhuei_composite_7_steps', 5, 'B5', 'Lắp ráp khung, nẹp, phụ kiện & Hoàn thiện', 1),
    ('chinhuei_composite_7_steps', 6, 'B6', 'Kiểm định chất lượng tổng (QC Final)', 1),
    ('chinhuei_composite_7_steps', 7, 'B7', 'Dán tem QR, Đóng gói & Xuất xưởng', 1);

CREATE TABLE IF NOT EXISTS user_step_permissions (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    app_id TEXT NOT NULL DEFAULT '*',
    workflow_id TEXT NOT NULL DEFAULT 'chinhuei_composite_7_steps',
    step_no INTEGER NOT NULL CHECK (step_no BETWEEN 1 AND 20),
    can_operate INTEGER NOT NULL DEFAULT 0,
    can_qc INTEGER NOT NULL DEFAULT 0,
    granted_by TEXT REFERENCES users(id),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (user_id, app_id, workflow_id, step_no)
);

CREATE TABLE IF NOT EXISTS work_items (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    app_id TEXT NOT NULL DEFAULT 'chinhuei_door_studio' REFERENCES registered_apps(app_id),
    workflow_id TEXT NOT NULL DEFAULT 'chinhuei_composite_7_steps' REFERENCES workflow_templates(id),
    external_ref TEXT,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    current_step INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'IN_PROGRESS', 'BLOCKED_DEFECT', 'COMPLETED', 'CANCELLED')),
    version INTEGER NOT NULL DEFAULT 1,
    qr_token TEXT,
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

-- Seed tai khoan Admin test mac dinh (admin / admin khi bat TEST_ADMIN_LOGIN_ENABLED)
INSERT OR IGNORE INTO users (
    id, google_sub, email, full_name, role, status, is_simulated, permission_version
) VALUES (
    'usr_admin_test', 'local:admin', 'admin@chinhuei.vn', 'ChinHuei Admin (Test)', 'ADMIN', 'ACTIVE', 0, 1
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_work_items_qr_token
    ON work_items (qr_token) WHERE qr_token IS NOT NULL;

CREATE TABLE IF NOT EXISTS work_item_steps (
    id TEXT PRIMARY KEY,
    work_item_id TEXT NOT NULL REFERENCES work_items(id) ON DELETE CASCADE,
    step_no INTEGER NOT NULL CHECK (step_no BETWEEN 1 AND 20),
    step_code TEXT,
    step_title TEXT,
    requires_qc INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL CHECK (status IN ('LOCKED', 'READY', 'IN_PROGRESS', 'WAITING_QC', 'REWORK', 'BLOCKED_DEFECT', 'COMPLETED')),
    attempt_no INTEGER NOT NULL DEFAULT 1,
    last_operator_id TEXT REFERENCES users(id),
    last_qc_result TEXT CHECK (last_qc_result IN ('PASS', 'NOT_PASSED', 'DEFECT') OR last_qc_result IS NULL),
    last_qc_note TEXT,
    version INTEGER NOT NULL DEFAULT 1,
    qr_token TEXT,
    started_at TEXT,
    completed_at TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (work_item_id, step_no)
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_work_item_steps_qr_token
    ON work_item_steps (qr_token) WHERE qr_token IS NOT NULL;

CREATE TABLE IF NOT EXISTS qc_records (
    id TEXT PRIMARY KEY,
    work_item_id TEXT NOT NULL REFERENCES work_items(id),
    work_item_step_id TEXT NOT NULL REFERENCES work_item_steps(id),
    step_no INTEGER NOT NULL,
    attempt_no INTEGER NOT NULL,
    result TEXT NOT NULL CHECK (result IN ('PASS', 'NOT_PASSED', 'DEFECT')),
    defect_code TEXT,
    note TEXT NOT NULL DEFAULT '',
    inspector_id TEXT NOT NULL REFERENCES users(id),
    inspector_email TEXT NOT NULL,
    client_source TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TRIGGER IF NOT EXISTS trg_qc_records_no_update
BEFORE UPDATE ON qc_records
BEGIN
    SELECT RAISE(ABORT, 'qc_records is immutable in-place');
END;

CREATE TABLE IF NOT EXISTS audit_logs (
    id TEXT PRIMARY KEY,
    work_item_id TEXT,
    step_no INTEGER,
    app_id TEXT NOT NULL,
    actor_user_id TEXT NOT NULL,
    actor_email TEXT NOT NULL,
    actor_name TEXT NOT NULL,
    actor_role_snapshot TEXT NOT NULL,
    client_source TEXT NOT NULL,
    device_id TEXT,
    action TEXT NOT NULL,
    before_json TEXT,
    after_json TEXT,
    note TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TRIGGER IF NOT EXISTS trg_audit_logs_no_update
BEFORE UPDATE ON audit_logs
BEGIN
    SELECT RAISE(ABORT, 'audit_logs is immutable in-place');
END;

CREATE TABLE IF NOT EXISTS sync_events (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id TEXT NOT NULL UNIQUE,
    workspace_id TEXT NOT NULL DEFAULT 'default',
    app_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    payload_json TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE INDEX IF NOT EXISTS idx_work_items_app_status
    ON work_items (app_id, status);

CREATE INDEX IF NOT EXISTS idx_work_item_steps_item
    ON work_item_steps (work_item_id, step_no);

CREATE INDEX IF NOT EXISTS idx_qc_records_step
    ON qc_records (work_item_step_id, created_at);

CREATE INDEX IF NOT EXISTS idx_audit_logs_item_time
    ON audit_logs (work_item_id, created_at);

CREATE INDEX IF NOT EXISTS idx_sync_events_ws_seq
    ON sync_events (workspace_id, seq);
