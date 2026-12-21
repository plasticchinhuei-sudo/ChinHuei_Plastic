# Baseline Snapshot — Đóng gói, Mã hóa, Trình cài đặt v0.0.0.1

- **Ngày:** 2026-12-21
- **Phiên bản phát hành:** `0.0.0.1` (`F:\ChinHuei_Plastic\VERSION`)
- **Chữ ký số:** Không
- **Kênh phát hành:** `dist\` + Cloudflare R2/D1 + GitHub backup (`origin main`, tag `v0.0.0.1`)

## Hiện trạng trước khi sửa
- `dist\ChinHuei_Door_Studio.exe`: `27,671,040 bytes` (chưa có `[profile.release]`, chưa strip/lto/remap-path-prefix)
- `dist\ChinHuei_Door_Studio_Setup.exe`: `45,346,816 bytes` (build 12/02/2026, nhúng thô không nén/mã hóa)
- `license.json` & `mn_sql_session.json`: lưu plaintext JSON
- `DEFAULT_API_BASE`, `DEFAULT_WORKFLOW_API_URL`, `CHINHUEI_HWID|`, `qr-svg.js`: plaintext trong binary
- `compare_semver`: chỉ so 3 thành phần (`[u32; 3]`)

## Phạm vi file (`[SCOPE_WHITELIST]`)
1. `F:\ChinHuei_Plastic\VERSION`
2. `F:\ChinHuei_Plastic\rust\Cargo.toml`
3. `F:\ChinHuei_Plastic\rust\app\build.rs`
4. `F:\ChinHuei_Plastic\rust\app\src\main.rs`
5. `F:\ChinHuei_Plastic\rust\app\src\cloud_sync.rs`
6. `F:\ChinHuei_Plastic\rust\app\src\qr_label_print.rs`
7. `F:\ChinHuei_Plastic\rust\mn-sql-module\build.rs`
8. `F:\ChinHuei_Plastic\rust\mn-sql-module\src\config.rs`
9. `F:\ChinHuei_Plastic\rust\installer\Cargo.toml`
10. `F:\ChinHuei_Plastic\rust\installer\build.rs`
11. `F:\ChinHuei_Plastic\rust\installer\src\main.rs`
12. `F:\ChinHuei_Plastic\sync_desktop_app.ps1`
13. `F:\ChinHuei_Plastic\cleanup_workspace.ps1`
14. `F:\ChinHuei_Plastic\package_release.ps1`
