# Baseline Snapshot — Release Publisher GUI 1-Click & Auto-Update Confirmation Popup

- **Ngày:** 2026-12-21
- **Chế độ:** `MocNguyenClass` (`Best-of-3 Research` -> Merged plan)
- **Phiên bản giữ nguyên:** `0.0.0.1` (`F:\ChinHuei_Plastic\VERSION`)

## Phạm vi file (`[SCOPE_WHITELIST]`)
1. `F:\ChinHuei_Plastic\backup\baseline_snapshot_release_publisher_autoupdate.md`
2. `F:\ChinHuei_Plastic\package_release.ps1`
3. `F:\ChinHuei_Plastic\cleanup_workspace.ps1`
4. `F:\ChinHuei_Plastic\rust\release-publisher\Cargo.toml`
5. `F:\ChinHuei_Plastic\rust\release-publisher\build.rs`
6. `F:\ChinHuei_Plastic\rust\release-publisher\src\main.rs`
7. `F:\ChinHuei_Plastic\rust\app\src\cloud_sync.rs`
8. `F:\ChinHuei_Plastic\rust\app\src\main.rs`

## Mục tiêu
- Build `dist\ChinHuei_Release_Publisher.exe` (Pure Rust `eframe 0.37`, `#![forbid(unsafe_code)]`, zero external DLLs) tự điền phiên bản kế tiếp, chạy nền `package_release.ps1` có rollback `VERSION`, lockfile chống chạy trùng, stream log UTF-8 realtime.
- Nâng cấp Auto-Update phía app nhân viên: tự bật popup xác nhận khi có bản mới, hỗ trợ `is_mandatory`, `dismissed_update_version`, chu kỳ kiểm tra (`0` = tắt theo `Value = 0`), chặn `sha256` rỗng, và cập nhật HKCU `DisplayVersion` trong `chinhuei_apply_update.cmd`.
