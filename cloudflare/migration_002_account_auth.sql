-- ChinHuei Plastic Migration 002: Independent Account Login (ID + Password bound to HWID)
PRAGMA foreign_keys = ON;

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

CREATE INDEX IF NOT EXISTS idx_user_devices_lookup ON user_devices(user_id, machine_hwid);
