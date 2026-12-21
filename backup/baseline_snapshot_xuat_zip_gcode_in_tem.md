# Baseline Snapshot — Đóng Gói Xuất G-code & Tem In Thành 1 File `.zip` Chuẩn Mã Cửa

## 1. Yêu cầu gốc
- Khi tải/xuất G-code ở tab Nesting - Gcode phải nén `.zip` thành **1 file duy nhất** gồm 2 thư mục:
  1. `Gcode/`: chứa các file `.nc` đặt tên theo mã đơn hàng / quy ước mã cửa (`W1-100-7502200`, `KIỂU-KHUNG-RỘNGCAO(-MÀU)`).
  2. `In_Tem/`: chứa file HTML in tem QR độc lập (nhúng `qr-svg.js`, đúng khổ tem `80×80mm`/`100×100mm` & `sheet_no`).

## 2. `[SCOPE_WHITELIST]`
1. `F:\ChinHuei_Plastic\backup\baseline_snapshot_xuat_zip_gcode_in_tem.md`
2. `F:\ChinHuei_Plastic\rust\app\src\orders_tab.rs` (mở `pub(crate) mod order_xlsx;`)
3. `F:\ChinHuei_Plastic\rust\app\src\order_xlsx.rs` (mở `pub(crate) fn zip_store`)
4. `F:\ChinHuei_Plastic\rust\app\src\nesting_gcode_tab.rs` (helpers chuẩn hóa mã cửa/ZIP/tem + cập nhật `export_all_gcode`, nút `Xuất G-code (.zip)`, nút in tem nhanh + unit tests)

## 3. Khóa hồi quy & Best-of-3 Research
- **Phương án thắng:** `KS-1` (ghép bổ sung chốt `Value = 0` cho `opening_dims()` từ `KS-2` và nâng cấp mã kiểu đơn từ `KS-3`).
- **Không sửa:** `mn-gcode-engine` (`emit_sheet_filename`, `emit_sheet_gcode`), `qr_label_print.rs`, `main.rs`, `order_workflow_tab.rs`, `production_order_gate.rs`.
- **Giữ nguyên contract:** `last_exported_nc_files: Vec<String>`, `last_exported_sheet_count: usize`, `export_current_sheet_gcode`.
- **Sửa lỗi ngầm đi kèm:** Loại bỏ `pid.starts_with(&qi.id)` gây nhầm `door_1` với `door_10_p1` bằng `parse_placement_queue_ref` (`rsplit_once("_p")`); không nhận `"Composite"` làm mã màu khi Free Studio dựng mã qua `build_product_code`; tôn trọng `Value = 0` (`frame_depth <= 0` hoặc `width/height <= 0`).
