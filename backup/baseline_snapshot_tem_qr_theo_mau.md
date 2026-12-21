# Baseline Snapshot — Sửa Lỗi Trắng Trang Tem QR & Khớp 1:1 Ảnh Mẫu

## 1. Nguyên nhân gốc (Root Cause)
- `qr_label_print.rs` gọi thẳng `window.MnQrSvg.toSvg(qrVal, 240)` không có `try/catch`.
- Khi `door_code` là tiếng Việt dài (vd `"Cửa phẳng hút huỳnh (Huỳnh cổ điển 6 ô)"`), `qr_url` sau URL-encode vượt ngưỡng **213 byte** (Version 10 Level M của `assets/qr-svg.js`) → ném exception `"QR payload exceeds Version 10 M capacity"` làm sập vòng `items.map(...)` → `#grid` trắng trơn dù tiêu đề báo `Tổng 6 tem`.
- Giao diện tem cũ còn thanh `.stages` 6 ô ở đáy, gắn `[PHẲNG]`/`[CNC]`/`· Tấm #` vào header và thiếu khung bo góc `.qr-card`.

## 2. `[SCOPE_WHITELIST]`
1. `F:\ChinHuei_Plastic\backup\baseline_snapshot_tem_qr_theo_mau.md`
2. `F:\ChinHuei_Plastic\rust\app\src\qr_label_print.rs`

## 3. Tiêu chí kiểm chứng
- `cargo test -p mn-door-app` 100% PASS (65/65, 0 warning).
- Kiểm chứng JS runtime bằng `node` với 6 tem (gồm URL tiếng Việt `> 250` bytes): `0` exception, render đủ `6` `<div class="label">` và `6` `<svg>` QR.
- Đồng bộ `dist\ChinHuei_Door_Studio.exe` và `%LOCALAPPDATA%\Programs\ChinHuei_Door_Studio\ChinHuei_Door_Studio.exe` khớp byte 100%.
