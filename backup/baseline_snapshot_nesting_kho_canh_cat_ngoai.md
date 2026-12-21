# Baseline Snapshot — Nesting Theo Khổ Cánh + Nút Tắt/Mở Cắt Ngoài & Lấy Gốc

## 1. Yêu cầu gốc
- **Nút bật/tắt đường cắt ngoài (`MN_OuterCut`) + cắt lấy gốc (`MN_Smarksquare`):** Cửa thường được cắt trước nên cần nút tắt/mở đồng bộ cả hai đường cắt hệ thống trong bảng Nesting - Gcode.
- **Nesting theo khổ cánh (`W × H`):** Cửa đã cắt hoàn thiện trước không nesting theo khổ rộng ván `1220` mà nesting theo khổ của từng cánh (ví dụ cánh `900 × 2200` → board `900 × 2200`, `edge_margin = 0`, `cut_gap = 0`, `part_spacing = 0`), chi tiết TOP và BOTTOM chung gốc `0,0` bên trái phía dưới.

## 2. `[SCOPE_WHITELIST]`
1. `F:\ChinHuei_Plastic\backup\baseline_snapshot_nesting_kho_canh_cat_ngoai.md`
2. `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\settings.rs`
3. `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\part_bridge.rs`
4. `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\toolpath.rs`
5. `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\post_processor.rs`
6. `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\lib.rs`
7. `F:\ChinHuei_Plastic\rust\app\src\nesting_gcode_tab.rs`

## 3. Ma trận callers & Khóa hồi quy
- **Callers bất biến chữ ký:**
  - `NestingRunConfig::from_profile`: `nesting_gcode_tab.rs`, `settings_tab.rs` (L182, L1226, L1334), `mn-gcode-engine/src/lib.rs` tests.
  - `build_nesting_job`, `build_sheet_toolpath_for_side`, `emit_sheet_filename`, `emit_sheet_gcode`: giữ nguyên chữ ký.
- **Không chạm:** `settings_tab.rs`, `mn-nesting-engine`.
- **Bảo toàn test cũ:** `CncProfile::default_composite_cnc()` giữ `nest_by_wing_size: false`, `skip_outer_cut: false`.
- **Tương thích JSON cũ & `Value = 0`:** `CncProfile.nest_by_wing_size` có `#[serde(default = "default_true", deserialize_with = "de_bool_true")]`; `edge_margin = 0.0`, `small_part_threshold = 0.0` giữ nguyên không fallback đè.

## 4. Chốt chọn Best-of-3 Research
- **Phương án thắng:** `KS-1` (ghép chốt an toàn từ `KS-2` & `KS-3`):
  - Đồng bộ 2 chiều `profile.skip_outer_cut` ↔ `layer_jobs` (`MN_OuterCut` + `MN_Smarksquare`), kể cả khi bấm `Xóa` ở bảng Bottom Jobs hoặc đổi profile.
  - `draw_sheet_backdrop` dùng `layout.edge_margin` thay vì `ng.nesting_cfg.edge_margin`.
  - Gom nhóm theo `(material, t_key, w_key, h_key)` với làm tròn `0.01 mm` (`* 100.0`) và `max(wing_w/h)` chống lệch float.
  - Đổi clamp `.max(100.0)` → `.max(10.0)` ở `toolpath.rs`, `post_processor.rs`, `build_diagram_cards`.
  - Chèn `_{W}x{H}` trong `emit_sheet_filename` khi `profile.nest_by_wing_size` và khử trùng tên file `.nc` trong `export_all_gcode`.
