-- ChinHuei Plastic Standalone D1 Schema
-- Modules: RBAC (roles/permissions), Users, License Keys, Devices (HWID), Auto Update Releases (R2), Audit Logs

PRAGMA foreign_keys = ON;

-- 1. Quản lý phân quyền (RBAC)
CREATE TABLE IF NOT EXISTS roles (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  code TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  description TEXT DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE IF NOT EXISTS permissions (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  code TEXT NOT NULL UNIQUE,
  description TEXT DEFAULT ''
);

CREATE TABLE IF NOT EXISTS role_permissions (
  role_id INTEGER NOT NULL,
  permission_id INTEGER NOT NULL,
  PRIMARY KEY (role_id, permission_id),
  FOREIGN KEY (role_id) REFERENCES roles(id) ON DELETE CASCADE,
  FOREIGN KEY (permission_id) REFERENCES permissions(id) ON DELETE CASCADE
);

-- 2. Người dùng & tài khoản vận hành
CREATE TABLE IF NOT EXISTS users (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  email TEXT NOT NULL UNIQUE,
  full_name TEXT NOT NULL,
  phone TEXT DEFAULT '',
  password_hash TEXT NOT NULL,
  role_id INTEGER NOT NULL,
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'suspended', 'disabled')),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  FOREIGN KEY (role_id) REFERENCES roles(id)
);

-- 3. Cấp key & License
CREATE TABLE IF NOT EXISTS licenses (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  license_key TEXT NOT NULL UNIQUE,
  plan TEXT NOT NULL DEFAULT 'standard' CHECK (plan IN ('trial', 'standard', 'pro', 'enterprise')),
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'suspended', 'revoked', 'expired')),
  user_id INTEGER,
  customer_name TEXT NOT NULL DEFAULT '',
  customer_phone TEXT DEFAULT '',
  max_devices INTEGER NOT NULL DEFAULT 1,
  issued_by INTEGER,
  issued_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  expires_at TEXT,
  note TEXT DEFAULT '',
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE SET NULL,
  FOREIGN KEY (issued_by) REFERENCES users(id) ON DELETE SET NULL
);

-- 4. Thiết bị kích hoạt theo HWID
CREATE TABLE IF NOT EXISTS license_devices (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  license_id INTEGER NOT NULL,
  machine_hwid TEXT NOT NULL,
  machine_name TEXT DEFAULT '',
  os_info TEXT DEFAULT '',
  app_version TEXT DEFAULT '',
  activated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  last_seen_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  is_active INTEGER NOT NULL DEFAULT 1,
  UNIQUE (license_id, machine_hwid),
  FOREIGN KEY (license_id) REFERENCES licenses(id) ON DELETE CASCADE
);

-- 5. Quản lý phiên bản Auto Update (file lưu trên R2)
CREATE TABLE IF NOT EXISTS app_releases (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  version TEXT NOT NULL,
  channel TEXT NOT NULL DEFAULT 'stable' CHECK (channel IN ('stable', 'beta')),
  exe_r2_key TEXT NOT NULL,
  setup_r2_key TEXT DEFAULT '',
  sha256 TEXT NOT NULL,
  file_size INTEGER NOT NULL DEFAULT 0,
  release_notes TEXT DEFAULT '',
  is_mandatory INTEGER NOT NULL DEFAULT 0,
  is_published INTEGER NOT NULL DEFAULT 0,
  published_by INTEGER,
  published_at TEXT,
  UNIQUE (version, channel),
  FOREIGN KEY (published_by) REFERENCES users(id) ON DELETE SET NULL
);

-- 6. Nhật ký kiểm toán
CREATE TABLE IF NOT EXISTS audit_logs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  actor_user_id INTEGER,
  action TEXT NOT NULL,
  target_type TEXT NOT NULL,
  target_id TEXT DEFAULT '',
  detail_json TEXT DEFAULT '{}',
  ip_address TEXT DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  FOREIGN KEY (actor_user_id) REFERENCES users(id) ON DELETE SET NULL
);

-- 7. Thiết bị đăng nhập theo tài khoản ID + Pass (HWID)
CREATE TABLE IF NOT EXISTS user_devices (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id INTEGER NOT NULL,
  machine_hwid TEXT NOT NULL,
  machine_name TEXT DEFAULT '',
  os_info TEXT DEFAULT '',
  app_version TEXT DEFAULT '',
  activated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  last_seen_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  is_active INTEGER NOT NULL DEFAULT 1,
  UNIQUE (user_id, machine_hwid),
  FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

-- Indexes
CREATE INDEX IF NOT EXISTS idx_users_email ON users(email);
CREATE INDEX IF NOT EXISTS idx_licenses_key ON licenses(license_key);
CREATE INDEX IF NOT EXISTS idx_licenses_status ON licenses(status);
CREATE INDEX IF NOT EXISTS idx_license_devices_lookup ON license_devices(license_id, machine_hwid);
CREATE INDEX IF NOT EXISTS idx_user_devices_lookup ON user_devices(user_id, machine_hwid);
CREATE INDEX IF NOT EXISTS idx_app_releases_channel_pub ON app_releases(channel, is_published);
CREATE INDEX IF NOT EXISTS idx_audit_logs_created ON audit_logs(created_at);

-- Seed Roles
INSERT OR IGNORE INTO roles (code, name, description) VALUES
  ('super_admin', 'Quản trị hệ thống', 'Toàn quyền quản lý phân quyền, cấp key, thu hồi license và phát hành bản cập nhật'),
  ('dealer_admin', 'Quản lý đại lý', 'Cấp và quản lý license khách hàng theo phạm vi được giao'),
  ('technician', 'Kỹ thuật viên', 'Sử dụng đầy đủ phần mềm thiết kế & xuất G-code CNC'),
  ('viewer', 'Xem chỉ đọc', 'Xem thông tin đơn hàng và mẫu cửa');

-- Seed Permissions
INSERT OR IGNORE INTO permissions (code, description) VALUES
  ('license.issue', 'Cấp mới và gia hạn License Key'),
  ('license.revoke', 'Thu hồi hoặc tạm khóa License Key'),
  ('license.view', 'Xem danh sách License Key và thiết bị'),
  ('user.manage', 'Tạo, sửa và khóa tài khoản người dùng'),
  ('role.manage', 'Phân quyền vai trò RBAC'),
  ('release.publish', 'Tải lên và phát hành bản Auto Update'),
  ('app.use', 'Đăng nhập và sử dụng CHIN HUEI Door Studio'),
  ('gcode.export', 'Xuất G-code CNC và DXF/OBJ sản xuất');

-- Seed Role <-> Permission mapping
INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'super_admin';

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'dealer_admin'
  AND p.code IN ('license.issue', 'license.revoke', 'license.view', 'app.use', 'gcode.export');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'technician'
  AND p.code IN ('license.view', 'app.use', 'gcode.export');

INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id FROM roles r, permissions p
WHERE r.code = 'viewer'
  AND p.code IN ('app.use');

-- 8. Đơn đặt hàng từ Web App & đồng bộ Door Studio
CREATE TABLE IF NOT EXISTS orders (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  order_code TEXT NOT NULL UNIQUE,
  project_name TEXT NOT NULL,
  customer_name TEXT NOT NULL,
  customer_phone TEXT DEFAULT '',
  customer_address TEXT DEFAULT '',
  note TEXT DEFAULT '',
  total_amount REAL NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'new' CHECK (status IN ('new', 'in_production', 'completed', 'cancelled')),
  created_by_user_id INTEGER,
  created_by_account TEXT DEFAULT '',
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
  FOREIGN KEY (created_by_user_id) REFERENCES users(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS order_items (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  order_id INTEGER NOT NULL,
  stt INTEGER NOT NULL,
  door_code TEXT NOT NULL,
  qty REAL NOT NULL DEFAULT 1,
  unit TEXT NOT NULL DEFAULT 'Bộ',
  line_total REAL NOT NULL DEFAULT 0,
  note TEXT DEFAULT '',
  FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_orders_code ON orders(order_code);
CREATE INDEX IF NOT EXISTS idx_orders_created ON orders(created_at);
CREATE INDEX IF NOT EXISTS idx_order_items_order ON order_items(order_id, stt);
