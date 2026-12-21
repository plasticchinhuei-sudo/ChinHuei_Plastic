# Baseline Snapshot — Tiền Tố STT (`01`, `02`, `03`...) & Hậu Tố Mặt Rút Gọn (`_T` / `_B`)

## 1. Yêu cầu gốc
- Thêm tiền tố STT `01`, `02`, `03`... cho tên file `.nc` (tương ứng số thứ tự tấm/cánh).
- Rút gọn hậu tố mặt: `Bottom = B`, `Top = T` (ví dụ `01_W1-100-7502200-W18_T.nc`, `01_W1-100-7502200-W18_B.nc`).

## 2. `[SCOPE_WHITELIST]`
1. `F:\ChinHuei_Plastic\backup\baseline_snapshot_ten_nc_stt_t_b.md`
2. `F:\ChinHuei_Plastic\rust\app\src\nesting_gcode_tab.rs`

## 3. Khóa hồi quy & Best-of-3 Research
- **Phương án thắng:** `KS-3` (padding động `total_sheets.max(global_sheet_no).to_string().len().max(2)`, bỏ lặp `_{piece_idx:02}` & `S{no:02}_`, strip `_BOTTOM` ở fallback) + helper `current_sheet_nc_filename` từ `KS-1` (đồng bộ 1:1 giữa xuất `.zip`, nút `Lưu .nc`, và nhãn `File:` trong UI).
- **Bất biến:** Giữ nguyên 100% `mn-gcode-engine::emit_sheet_filename` và toàn bộ crate `mn-gcode-engine`. Giữ nguyên `Value = 0` (`frame_depth = 0.0` không bịa `-100-`).
