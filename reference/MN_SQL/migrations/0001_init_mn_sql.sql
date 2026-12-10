-- MN_SQL Initial Schema (Cloudflare D1 / SQLite)
-- Modular multi-app core: auth, RBAC, 7-step workflow, QC, immutable audit, realtime sync events

PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS registered_apps (
    app_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    app_type TEXT NOT NULL CHECK (app_type IN ('WEB', 'PC_RUST', 'SKETCHUP_PLUGIN', 'EXTERNAL')),
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

INSERT OR IGNORE INTO registered_apps (app_id, name, app_type) VALUES
    ('mn_sql_web', 'MN_SQL Web Portal', 'WEB'),
    ('mn_sql_pc', 'MN_SQL Desktop App', 'PC_RUST'),
    ('mn_sketchup_plugin', 'SketchUp Plugin Connector', 'SKETCHUP_PLUGIN');

CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    google_sub TEXT UNIQUE,
    email TEXT NOT NULL UNIQUE,
    full_name TEXT NOT NULL,
    avatar_url TEXT,
    role TEXT NOT NULL DEFAULT 'VIEWER' CHECK (role IN ('ADMIN', 'MANAGER', 'OPERATOR', 'QC', 'VIEWER')),
    status TEXT NOT NULL DEFAULT 'PENDING' CHECK (status IN ('PENDING', 'ACTIVE', 'SUSPENDED')),
    permission_version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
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

INSERT OR IGNORE INTO workflow_templates (id, name, description, step_count, is_default) VALUES
    ('std_7_steps', 'Quy trình sản xuất chuẩn 7 bước', 'Quy trình mô phỏng chuẩn 7 công đoạn kèm kiểm định QC', 7, 1);

INSERT OR IGNORE INTO workflow_template_steps (workflow_id, step_no, code, title, requires_qc) VALUES
    ('std_7_steps', 1, 'B1', 'Tiếp nhận & Khởi tạo lệnh', 1),
    ('std_7_steps', 2, 'B2', 'Chuẩn bị vật tư / Phôi', 1),
    ('std_7_steps', 3, 'B3', 'Gia công thô / Cắt', 1),
    ('std_7_steps', 4, 'B4', 'Gia công tinh / Xử lý chi tiết', 1),
    ('std_7_steps', 5, 'B5', 'Lắp ráp / Hoàn thiện', 1),
    ('std_7_steps', 6, 'B6', 'Kiểm tra chất lượng tổng (QC Final)', 1),
    ('std_7_steps', 7, 'B7', 'Đóng gói & Xuất xưởng', 1);

CREATE TABLE IF NOT EXISTS user_step_permissions (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    app_id TEXT NOT NULL DEFAULT '*',
    workflow_id TEXT NOT NULL DEFAULT 'std_7_steps',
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
    app_id TEXT NOT NULL DEFAULT 'mn_sql_web' REFERENCES registered_apps(app_id),
    workflow_id TEXT NOT NULL DEFAULT 'std_7_steps' REFERENCES workflow_templates(id),
    external_ref TEXT,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    current_step INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'IN_PROGRESS', 'BLOCKED_DEFECT', 'COMPLETED', 'CANCELLED')),
    version INTEGER NOT NULL DEFAULT 1,
    created_by TEXT REFERENCES users(id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE IF NOT EXISTS work_item_steps (
    id TEXT PRIMARY KEY,
    work_item_id TEXT NOT NULL REFERENCES work_items(id) ON DELETE CASCADE,
    step_no INTEGER NOT NULL CHECK (step_no BETWEEN 1 AND 20),
    status TEXT NOT NULL CHECK (status IN ('LOCKED', 'READY', 'IN_PROGRESS', 'WAITING_QC', 'REWORK', 'BLOCKED_DEFECT', 'COMPLETED')),
    attempt_no INTEGER NOT NULL DEFAULT 1,
    last_operator_id TEXT REFERENCES users(id),
    last_qc_result TEXT CHECK (last_qc_result IN ('PASS', 'NOT_PASSED', 'DEFECT') OR last_qc_result IS NULL),
    last_qc_note TEXT,
    version INTEGER NOT NULL DEFAULT 1,
    started_at TEXT,
    completed_at TEXT,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (work_item_id, step_no)
);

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
    SELECT RAISE(ABORT, 'qc_records is immutable');
END;

CREATE TRIGGER IF NOT EXISTS trg_qc_records_no_delete
BEFORE DELETE ON qc_records
BEGIN
    SELECT RAISE(ABORT, 'qc_records is immutable');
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
    SELECT RAISE(ABORT, 'audit_logs is immutable');
END;

CREATE TRIGGER IF NOT EXISTS trg_audit_logs_no_delete
BEFORE DELETE ON audit_logs
BEGIN
    SELECT RAISE(ABORT, 'audit_logs is immutable');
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
