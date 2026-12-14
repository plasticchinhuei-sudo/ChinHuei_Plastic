-- ChinHuei Plastic Migration 005: 3-Way Synchronized Production Workflow, QR Order Units, Defect Tracking & Warehouse Batches
-- Note: Extra workflow rollup columns on `orders` are added idempotently via PRAGMA table_info(orders) in `ensureWorkflowTables`.
PRAGMA foreign_keys = ON;

-- 1. Custom per-user stage permissions (fine-grained override beyond role defaults)
CREATE TABLE IF NOT EXISTS user_stage_permissions (
  user_id INTEGER NOT NULL,
  stage_code TEXT NOT NULL,
  can_confirm INTEGER NOT NULL DEFAULT 1,
  can_report_issue INTEGER NOT NULL DEFAULT 1,
  can_resolve_issue INTEGER NOT NULL DEFAULT 0,
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  PRIMARY KEY (user_id, stage_code),
  FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

-- 2. Physical units / leaves per order (1 row = 1 physical door leaf + 1 immutable QR token)
CREATE TABLE IF NOT EXISTS order_units (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  order_id INTEGER NOT NULL,
  order_item_id INTEGER NOT NULL,
  item_stt INTEGER NOT NULL DEFAULT 1,
  unit_index INTEGER NOT NULL,
  unit_total INTEGER NOT NULL,
  unit_code TEXT NOT NULL UNIQUE,
  qr_token TEXT NOT NULL UNIQUE,
  door_code TEXT NOT NULL DEFAULT '',
  leaf_w REAL NOT NULL DEFAULT 0,
  leaf_h REAL NOT NULL DEFAULT 0,
  opening_w REAL NOT NULL DEFAULT 0,
  opening_h REAL NOT NULL DEFAULT 0,
  wall_thick REAL NOT NULL DEFAULT 0,
  color_code TEXT NOT NULL DEFAULT '',
  open_dir TEXT NOT NULL DEFAULT '',
  lock_type TEXT NOT NULL DEFAULT '',
  frame_type TEXT NOT NULL DEFAULT '',
  frame_long REAL NOT NULL DEFAULT 0,
  frame_short REAL NOT NULL DEFAULT 0,
  nesting_sheet_no INTEGER NOT NULL DEFAULT 0,
  gcode_file TEXT NOT NULL DEFAULT '',
  current_stage TEXT NOT NULL DEFAULT 'cnc_cut',
  completed_stages_json TEXT NOT NULL DEFAULT '[]',
  unit_status TEXT NOT NULL DEFAULT 'pending',
  open_issue_id INTEGER DEFAULT NULL,
  last_actor_id INTEGER DEFAULT NULL,
  last_actor_name TEXT NOT NULL DEFAULT '',
  last_action_at TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_order_units_order ON order_units(order_id, item_stt, unit_index);
CREATE INDEX IF NOT EXISTS idx_order_units_qr ON order_units(qr_token);
CREATE INDEX IF NOT EXISTS idx_order_units_status ON order_units(unit_status, current_stage);

-- 3. Immutable step scan & action audit log
CREATE TABLE IF NOT EXISTS unit_step_events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  client_event_id TEXT UNIQUE,
  order_id INTEGER NOT NULL,
  unit_id INTEGER DEFAULT NULL,
  stage_code TEXT NOT NULL,
  action TEXT NOT NULL,
  actor_user_id INTEGER DEFAULT NULL,
  actor_name TEXT NOT NULL DEFAULT '',
  note TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_unit_step_events_order ON unit_step_events(order_id, id DESC);
CREATE INDEX IF NOT EXISTS idx_unit_step_events_unit ON unit_step_events(unit_id, id DESC);

-- 4. Defect reports with optional R2 photo
CREATE TABLE IF NOT EXISTS unit_issues (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  order_id INTEGER NOT NULL,
  unit_id INTEGER NOT NULL,
  unit_code TEXT NOT NULL DEFAULT '',
  stage_code TEXT NOT NULL,
  category TEXT NOT NULL,
  severity TEXT NOT NULL DEFAULT 'rework',
  description TEXT NOT NULL DEFAULT '',
  photo_r2_key TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'open',
  reported_by INTEGER DEFAULT NULL,
  reported_by_name TEXT NOT NULL DEFAULT '',
  reported_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  resolved_by INTEGER DEFAULT NULL,
  resolved_by_name TEXT NOT NULL DEFAULT '',
  resolution_action TEXT NOT NULL DEFAULT '',
  resolved_note TEXT NOT NULL DEFAULT '',
  resolved_at TEXT DEFAULT NULL,
  FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE,
  FOREIGN KEY (unit_id) REFERENCES order_units(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_unit_issues_order ON unit_issues(order_id, status, id DESC);

-- 5. Warehouse IN/OUT batch receipts (supports shortage tracking)
CREATE TABLE IF NOT EXISTS warehouse_batches (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  order_id INTEGER NOT NULL,
  batch_type TEXT NOT NULL CHECK (batch_type IN ('in', 'out')),
  expected_qty INTEGER NOT NULL DEFAULT 0,
  scanned_qty INTEGER NOT NULL DEFAULT 0,
  is_shortage INTEGER NOT NULL DEFAULT 0,
  shortage_reason TEXT NOT NULL DEFAULT '',
  unit_codes_json TEXT NOT NULL DEFAULT '[]',
  actor_user_id INTEGER DEFAULT NULL,
  actor_name TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_warehouse_batches_order ON warehouse_batches(order_id, id DESC);

-- 6. Delta sync stream for desktop & web dashboards
CREATE TABLE IF NOT EXISTS workflow_sync_events (
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  order_id INTEGER NOT NULL,
  event_type TEXT NOT NULL,
  summary TEXT NOT NULL DEFAULT '',
  actor_name TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

-- 7. Seed Factory Roles
INSERT OR IGNORE INTO roles (code, name, description) VALUES
  ('production_manager', 'Quản lý sản xuất', 'Theo dõi toàn xưởng, xử lý lỗi và duyệt chuyển bước linh hoạt'),
  ('sale', 'Nhân viên Sale', 'Tiếp nhận, gọi điện xác nhận đơn hàng & chốt Deadline'),
  ('cnc_operator', 'Nhân viên CNC', 'Quét QR xác nhận gia công cắt cánh tại máy CNC'),
  ('film_operator', 'Nhân viên Dán Film', 'Quét QR xác nhận công đoạn Dán Film bề mặt'),
  ('edge_operator', 'Nhân viên Dán Cạnh', 'Quét QR xác nhận công đoạn Dán Cạnh'),
  ('lock_operator', 'Nhân viên Khoan Khóa', 'Quét QR xác nhận công đoạn Khoan lỗ khóa'),
  ('clean_pack_operator', 'Nhân viên Vệ sinh & Đóng gói', 'Quét QR xác nhận công đoạn Vệ sinh và Đóng gói'),
  ('warehouse_staff', 'Thủ Kho', 'Quét QR Nhập Kho và Xuất Kho theo đơn hàng');

-- 8. Seed Workflow Permissions
INSERT OR IGNORE INTO permissions (code, description) VALUES
  ('workflow.sale.confirm', 'Sale xác nhận đơn hàng & chốt Deadline'),
  ('workflow.tech.prepare', 'Kỹ thuật triển khai SX, sinh mã QR & in tem'),
  ('workflow.step.cnc', 'Xác nhận bước Cắt CNC'),
  ('workflow.step.film', 'Xác nhận bước Dán Film'),
  ('workflow.step.edge', 'Xác nhận bước Dán Cạnh'),
  ('workflow.step.lock', 'Xác nhận bước Khoan lỗ khóa'),
  ('workflow.step.clean', 'Xác nhận bước Vệ sinh'),
  ('workflow.step.pack', 'Xác nhận bước Đóng gói'),
  ('workflow.warehouse.in', 'Xác nhận Nhập Kho bằng QR'),
  ('workflow.warehouse.out', 'Xác nhận Xuất Kho bằng QR'),
  ('workflow.issue.report', 'Báo lỗi sự cố bằng QR & chụp ảnh'),
  ('workflow.issue.resolve', 'Xử lý, mở khóa hoặc trả về công đoạn trước'),
  ('workflow.dashboard.view', 'Xem tiến độ đơn hàng toàn xưởng');

-- 9. Role -> Permission mapping
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'super_admin';

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'production_manager'
  AND (p.code IN ('app.use', 'gcode.export') OR p.code LIKE 'workflow.%');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'dealer_admin'
  AND p.code IN ('workflow.sale.confirm', 'workflow.dashboard.view');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'technician'
  AND p.code IN ('workflow.tech.prepare', 'workflow.step.cnc', 'workflow.issue.report', 'workflow.issue.resolve', 'workflow.dashboard.view');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'sale'
  AND p.code IN ('app.use', 'workflow.sale.confirm', 'workflow.dashboard.view');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'cnc_operator'
  AND p.code IN ('app.use', 'workflow.step.cnc', 'workflow.issue.report', 'workflow.dashboard.view');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'film_operator'
  AND p.code IN ('app.use', 'workflow.step.film', 'workflow.issue.report', 'workflow.dashboard.view');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'edge_operator'
  AND p.code IN ('app.use', 'workflow.step.edge', 'workflow.issue.report', 'workflow.dashboard.view');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'lock_operator'
  AND p.code IN ('app.use', 'workflow.step.lock', 'workflow.issue.report', 'workflow.dashboard.view');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'clean_pack_operator'
  AND p.code IN ('app.use', 'workflow.step.clean', 'workflow.step.pack', 'workflow.issue.report', 'workflow.dashboard.view');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'warehouse_staff'
  AND p.code IN ('app.use', 'workflow.warehouse.in', 'workflow.warehouse.out', 'workflow.issue.report', 'workflow.dashboard.view');
