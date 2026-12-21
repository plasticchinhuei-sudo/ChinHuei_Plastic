# Baseline Snapshot: Tự động lưu thông số khi tắt/mở lại & Xóa Mã Máy tại G-code

- **Ngày tạo:** 2026-12-21
- **Phạm vi khóa (`[SCOPE_WHITELIST]`):**
  - `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\toolpath.rs`
  - `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\settings.rs`
  - `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\lib.rs`
  - `F:\ChinHuei_Plastic\rust\app\src\nesting_gcode_tab.rs`
  - `F:\ChinHuei_Plastic\rust\app\src\settings_tab.rs`
  - `F:\ChinHuei_Plastic\rust\app\src\state.rs`
  - `F:\ChinHuei_Plastic\rust\app\src\main.rs`
- **Không chạm:** `orders_tab.rs`, `production_order_gate.rs`, `post_processor.rs`, `qr_label_print.rs`, và mọi file ngoài `F:\ChinHuei_Plastic`.

## Nguyên nhân gốc
1. `MnDoorApp::on_exit` (`main.rs:500`) chỉ gọi `self.ui_layout.flush_if_dirty()`, không lưu `MnDoorSettingsFile` hay mẫu cửa đang chỉnh.
2. Mọi chỉnh sửa trong Cài Đặt (`Dao cụ`, `Header & Footer`, `Cụm Khoan`, `Tem Nhãn`, danh sách máy CNC, `Load File.NC`) chỉ lưu khi bấm nút `Lưu` thủ công.
3. Chỉnh sửa trong Nesting & G-code (`Khổ cánh`/`Khổ ván`, `Cắt ngoài + Lấy gốc`, chọn máy CNC trong Preview, và bảng `Cài Đặt Đường Dao` `layer_jobs`) chỉ nằm trên RAM; `CncProfile` chưa có trường `saved_layer_jobs`.
4. Giao diện Cài Đặt G-code còn dropdown mã máy `M.01`..`M.05` (`cnc_machine_code_cb` tại `settings_tab.rs:1277-1301`) và token `[May]` (`[M.01] (Mã máy)`) trong `draw_file_name_parts_editor`.

## Ràng buộc bất biến
- `Value = 0`: bảo toàn `0` / `0.0` (`depth_mm`, `feed_override`, `pocket_offset`, `border_offset`, v.v.) qua serde JSON.
- Tương thích ngược `mn_door_settings.json` hiện có (`#[serde(default)]`).
- Không ghi đè thư viện mẫu cửa khi đang ở chế độ `OrderWorkspace` (`prod_gate.is_order_workspace()`).
- Sau khi sửa Rust: `cargo test --workspace`, `cargo clippy -p mn-gcode-engine --all-targets -- -D warnings`, cưỡng bức tắt app, chạy `sync_desktop_app.ps1` và xác nhận khớp byte 100%.
