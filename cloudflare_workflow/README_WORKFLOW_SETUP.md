# Hướng Dẫn Cài Đặt Backend Quy Trình Độc Lập CHIN HUEI Composite (`chinhuei-workflow-api`)

Backend này **hoàn toàn cô lập** với:
- `F:\ChinHuei_Plastic\cloudflare\` (License HWID + R2 Auto Update của Door Studio)
- `D:\MN_SQL\` (hệ thống tổng Mộc Nguyên)

## 1. Tạo Database D1 riêng cho Quy Trình ChinHuei
```powershell
cd F:\ChinHuei_Plastic\cloudflare_workflow
npm install
npx wrangler d1 create chinhuei-workflow-db
```
Lấy `database_id` được in ra và thay vào `REPLACE_WITH_D1_DATABASE_ID` trong `wrangler.jsonc`.

## 2. Cấu hình Secrets & Google OAuth
```powershell
npx wrangler secret put JWT_SECRET
# (Tùy chọn cho test local/dev)
npx wrangler secret put DEV_AUTH_ENABLED
```
Trong `wrangler.jsonc`, cập nhật:
- `GOOGLE_CLIENT_ID`: Client ID Google OAuth dùng cho đăng nhập Gmail trên Web & Door Studio.
- `BOOTSTRAP_ADMIN_EMAIL`: Email Gmail Admin đầu tiên tự động được duyệt `ADMIN` + `ACTIVE`.

## 3. Chạy Migration & Deploy
```powershell
npx wrangler d1 migrations apply chinhuei-workflow-db --remote
.\deploy_workflow.ps1
```

## 4. Tài khoản Admin Test mặc định (`admin` / `admin`)
Để tiện kiểm thử ngay cả trên bản local (`wrangler dev`) và bản deploy thử nghiệm:
- **Tài khoản:** `admin`
- **Mật khẩu:** `admin`
- **Email/Vai trò ánh xạ:** `admin@chinhuei.vn` (`ADMIN` / `ACTIVE`)
- Endpoint xác thực: `POST /api/v1/auth/password-login` (bật bởi `TEST_ADMIN_LOGIN_ENABLED=true` trong `wrangler.jsonc` / `.dev.vars`).
- **Lưu ý bảo mật khi chạy Production thật:** Đặt `"TEST_ADMIN_LOGIN_ENABLED": "false"` trong `wrangler.jsonc` (hoặc override bằng secret) và redeploy.

## 5. Kết nối từ CHIN HUEI Door Studio
1. Mở **Tab 4 (`Cài Đặt`) -> `Đồng bộ Quy trình`**.
2. Bật `Bật đồng bộ MN_SQL` (`sync_enabled = 1`) nếu muốn kết nối server, hoặc giữ `0` để test trực tiếp chế độ Offline (cả 2 chế độ đều hỗ trợ đăng nhập test `admin` / `admin`).
3. Nhập `Server URL` = URL Worker vừa deploy (`https://chinhuei-workflow-api.<subdomain>.workers.dev`) hoặc `http://127.0.0.1:8787` khi chạy `npm run dev`.
4. Bấm **Lưu cấu hình Module**, nhập `admin` / `admin` và bấm **Đăng nhập**.
