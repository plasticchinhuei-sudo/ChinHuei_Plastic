-- ChinHuei Plastic Migration 004: Composite Factory Order Form (Web <-> D1 <-> Desktop App)
PRAGMA foreign_keys = ON;

-- 1. Orders header metadata (Section I & IV + 5 standard deduction parameters D7..D11)
ALTER TABLE orders ADD COLUMN order_date TEXT NOT NULL DEFAULT '';
ALTER TABLE orders ADD COLUMN delivery_date TEXT NOT NULL DEFAULT '';
ALTER TABLE orders ADD COLUMN wall_thickness_note TEXT NOT NULL DEFAULT '';
ALTER TABLE orders ADD COLUMN frame_type_note TEXT NOT NULL DEFAULT '';
ALTER TABLE orders ADD COLUMN drawing_note TEXT NOT NULL DEFAULT '';
ALTER TABLE orders ADD COLUMN prepared_by TEXT NOT NULL DEFAULT 'Người lập biểu';
ALTER TABLE orders ADD COLUMN production_by TEXT NOT NULL DEFAULT 'Bộ phận sản xuất';
ALTER TABLE orders ADD COLUMN approved_by TEXT NOT NULL DEFAULT 'Tổng Giám đốc - LU KUO CHANG';
ALTER TABLE orders ADD COLUMN frame_thick REAL NOT NULL DEFAULT 27;
ALTER TABLE orders ADD COLUMN tech_gap REAL NOT NULL DEFAULT 7;
ALTER TABLE orders ADD COLUMN floor_gap REAL NOT NULL DEFAULT 10;
ALTER TABLE orders ADD COLUMN hinge_gap REAL NOT NULL DEFAULT 4;
ALTER TABLE orders ADD COLUMN lock_gap REAL NOT NULL DEFAULT 4;

-- 2. Order line items (15-column factory specification B..P + auto/override tracking)
ALTER TABLE order_items ADD COLUMN opening_w REAL NOT NULL DEFAULT 0;
ALTER TABLE order_items ADD COLUMN opening_h REAL NOT NULL DEFAULT 0;
ALTER TABLE order_items ADD COLUMN wall_thick REAL NOT NULL DEFAULT 0;
ALTER TABLE order_items ADD COLUMN leaf_w REAL NOT NULL DEFAULT 0;
ALTER TABLE order_items ADD COLUMN leaf_h REAL NOT NULL DEFAULT 0;
ALTER TABLE order_items ADD COLUMN color_code TEXT NOT NULL DEFAULT '';
ALTER TABLE order_items ADD COLUMN open_dir TEXT NOT NULL DEFAULT '';
ALTER TABLE order_items ADD COLUMN lock_type TEXT NOT NULL DEFAULT '';
ALTER TABLE order_items ADD COLUMN board_size TEXT NOT NULL DEFAULT '';
ALTER TABLE order_items ADD COLUMN frame_type TEXT NOT NULL DEFAULT '';
ALTER TABLE order_items ADD COLUMN frame_long REAL NOT NULL DEFAULT 0;
ALTER TABLE order_items ADD COLUMN frame_short REAL NOT NULL DEFAULT 0;
ALTER TABLE order_items ADD COLUMN frame_long_override REAL DEFAULT NULL;
ALTER TABLE order_items ADD COLUMN frame_short_override REAL DEFAULT NULL;
