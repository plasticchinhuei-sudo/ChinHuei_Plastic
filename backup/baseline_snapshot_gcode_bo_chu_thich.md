# Baseline Snapshot — Chỉ xuất G-code thuần, bỏ toàn bộ chú thích tự sinh

## 1. Yêu cầu gốc
- Tại bảng G-code: chỉ xuất mã G-code thuần, không xuất các dòng chú thích tự sinh `(...)`.

## 2. `[SCOPE_WHITELIST]`
1. `F:\ChinHuei_Plastic\backup\baseline_snapshot_gcode_bo_chu_thich.md`
2. `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\post_processor.rs`
3. `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\lib.rs`
4. `F:\ChinHuei_Plastic\rust\app\src\nesting_gcode_tab.rs`

## 3. Callers & Khóa hồi quy
- `emit_sheet_gcode`:
  - `rust/app/src/nesting_gcode_tab.rs` (L397, L644, L664) — giữ nguyên chữ ký.
  - `rust/mn-gcode-engine/src/lib.rs` (`end_to_end_door_to_nesting_to_gcode_and_dxf`, `bottom_toolpath_mirrors_x_excludes_outer_cut_and_uses_bottom_templates`, `bottom_mark_square_compensates_tool_radius_and_respects_disable_rules`).
  - `rust/app/src/nesting_gcode_tab.rs` (`ensure_plan_up_to_date_caches_both_top_and_bottom_and_switches_gcode`).
- Giữ nguyên 100% header/footer/tool-change từ `CncProfile` và toàn bộ lệnh chuyển động `G00`/`G01`/`M03`/`M05`/`M30`.

## 4. Tiêu chí kiểm chứng
- `cargo test --workspace` 100% PASS.
- `cargo clippy -p mn-gcode-engine --all-targets -- -D warnings` 0 warnings/errors.
- Đồng bộ `dist\ChinHuei_Door_Studio.exe` và `%LOCALAPPDATA%\Programs\ChinHuei_Door_Studio\ChinHuei_Door_Studio.exe` khớp byte 100% qua `sync_desktop_app.ps1`.
