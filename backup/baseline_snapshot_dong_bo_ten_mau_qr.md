# Baseline Snapshot — Đồng bộ 17 mẫu Catalogue 2027, Quy tắc 2.1/2.3 & Hệ QR

- **Backup thư viện cũ (134 mẫu):** `F:\ChinHuei_Plastic\backup\door_library_backup_134_legacy.json` (`1,308,348` bytes)
- **Thư viện mới (17 mẫu parametric CNC từ `Catalogue Option 02.pdf` theo Quy tắc 2.1):**
  `W1, T01, T02, T03, T04, C1, C2, LS1, E1, E2, E3, F1, F2, F3, F4, V1, V2` trong `F:\ChinHuei_Plastic\rust\mn-door-model\assets\door_library.json`
- **Bảng Mã màu 2.3 (đúng thứ tự 27 mã thuần, bỏ nhãn `CH05..CH15`, giữ đủ `DC02`):**
  `T05, S12, S15, W06, W18, W20, W23, W24, W36, W39, W40, W43, W45, W71, DW06, DY01, DY02, DY06, DC02, DC03, DB01, DB02, DB03, DB05, CHERRY, GREY, BLACK`
- **SSOT Quy tắc mã `KIỂU-KHUNG-RỘNGCAO-MÀU`:**
  - Rust: `F:\ChinHuei_Plastic\rust\mn-door-model\src\catalog_code.rs` (4 khung `100/122/160/202` + `Đặt riêng`, 27 màu chuẩn 2.3, `Value = 0`, alias đọc ngược legacy `T03A/B`, `F1A..D`, `CH05..CH15`)
  - Cloudflare: `F:\ChinHuei_Plastic\cloudflare\src\workflow_backend.ts` & `F:\ChinHuei_Plastic\cloudflare\src\order_ui.ts`
- **Đơn hàng, Sản phẩm, Excel & QR:**
  - Rust Desktop: `orders_tab.rs`, `state.rs`, `order_xlsx.rs`, `qr_label_print.rs`, `production_order_gate.rs`, `main.rs`
  - Cloudflare Web & PWA: `order_ui.ts`, `index.ts`, `mobile_pwa_ui.ts`, `xlsx_export.ts`
