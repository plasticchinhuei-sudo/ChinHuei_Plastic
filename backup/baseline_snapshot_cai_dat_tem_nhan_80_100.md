# Baseline Snapshot: Tinh gọn Cài đặt Tem Nhãn (chỉ giữ 80×80 & 100×100 theo mẫu Chin Huei)

- **Ngày tạo:** 2026-12-21
- **Phạm vi khóa (`[SCOPE_WHITELIST]`):**
  - `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\label_settings.rs`
  - `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\settings.rs`
  - `F:\ChinHuei_Plastic\rust\mn-gcode-engine\src\lib.rs` (unit tests + export `SAMPLE_STICKER_FIELD_KEYS`)
  - `F:\ChinHuei_Plastic\rust\app\src\settings_tab.rs`
- **Không chạm:** `orders_tab.rs`, `production_order_gate.rs`, `qr_label_print.rs`, và mọi file ngoài `F:\ChinHuei_Plastic`.

## Hiện trạng trước khi sửa
1. `LabelSettingsStore::ensure_square_qr_presets()` chỉ chèn thêm `80×80` và `100×100` nếu thiếu, không xóa các mẫu cũ `Mẫu 1..5 (60×40)` nạp từ `mn_gcode.json` hoặc `mn_door_settings.json`.
2. `LabelSettingsStore::ensure_non_empty()` tự chèn lại đủ 14 trường ngành gỗ cũ từ `default_fields_for_60x40()` (`sheet_id`, `part_id`, `part_name`, `group_name`, `part_dimensions`, `company_name`, `company`, `project_name`, `room_name`, `sheet_thickness`, `package_bundle`, `product_number`, `part_count`, `horizontal_holes`).
3. `settings_tab.rs` hiển thị 19 mục trong `LABEL_MENU_ITEMS` (kèm `Sơ Đồ Nesting`, `Sơ Đồ Chi Tiết`, `Nẹp`, `Tạo tem phụ`, nút `+`, `Nhân bản`, `Nhập`, `Xóa`).
4. Preview `Xem Trước Mẫu Tem` chưa khớp bố cục tem mẫu Chin Huei (`CHIN HUEI · #...`, pill `D01-01/03`, `KH:` + `door_code`, khung `.qr-card` + mã định danh dưới QR, 4 dòng `KT Cánh`/`Mã Màu`/`Hướng Mở`/`Loại Khóa`).

## Ràng buộc bất biến
- `Value = 0`: `border_offset == 0.0`, `wrap_chars == 0` được giữ nguyên 100%, không bị ghi đè fallback.
- Tương thích ngược serde JSON với `C:\Users\Public\MN_Door\Settings\mn_door_settings.json` hiện có.
- Tương thích `QrLabelSize::from_template_dims` trong `nesting_gcode_tab.rs`.
- Sau khi sửa Rust: chạy `cargo test --workspace`, `cargo clippy -p mn-gcode-engine --all-targets -- -D warnings`, cưỡng bức tắt `ChinHuei_Door_Studio`, chạy `sync_desktop_app.ps1`, xác nhận khớp byte 100%.
