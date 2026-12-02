# Hướng Dẫn Đồng Bộ Cloudflare Độc Lập — ChinHuei Plastic

Thư mục này được thiết kế **tách biệt 100% khỏi hệ thống MN**, khóa cứng vào tài khoản Cloudflare riêng của ChinHuei:
- **Account ID:** `fb45ceed52285b8cfb4e7b83b44dd45c`
- **Dashboard:** https://dash.cloudflare.com/fb45ceed52285b8cfb4e7b83b44dd45c/home
- **Nguyên tắc cô lập:** Tuyệt đối **KHÔNG** chạy `wrangler login` toàn cục. Mọi thao tác đều đi qua `.\cf.ps1` đọc API Token từ file cục bộ `.env` (đã chặn trong `.gitignore`).

---

## Kiến trúc 5 module trên Cloudflare

| Chức năng | Dịch vụ Cloudflare | Thành phần đã chuẩn bị |
| :--- | :--- | :--- |
| **1. Chứa file Auto Update** | **Cloudflare R2** (`chinhuei-updates`) | Lưu `ChinHuei_Door_Studio.exe`, `ChinHuei_Door_Studio_Setup.exe`; metadata & SHA-256 lưu ở bảng `app_releases` |
| **2. Database tập trung** | **Cloudflare D1** (`chinhuei-db`) | SQLite Serverless định nghĩa sẵn trong `schema.sql` |
| **3. Cấp Key** | **Cloudflare Worker** (`chinhuei-api`) + D1 | Bảng `licenses` + `audit_logs` sinh/gia hạn/thu hồi key |
| **4. Quản lý phân quyền (RBAC)** | **D1 + Worker JWT/Token** | Bảng `roles`, `permissions`, `role_permissions`, `users` (`super_admin`, `dealer_admin`, `technician`, `viewer`) |
| **5. License & Thiết bị (HWID)** | **D1 + Worker Verify API** | Bảng `license_devices` ràng buộc `machine_hwid`, kiểm tra `max_devices`, `expires_at`, trạng thái `active/revoked` |

---

## Bước 1: Tạo Scoped API Token trên Cloudflare Dashboard

1. Đăng nhập tài khoản ChinHuei tại: https://dash.cloudflare.com/fb45ceed52285b8cfb4e7b83b44dd45c/home
2. Vào **My Profile** (góc trên bên phải) -> **API Tokens** -> **Create Token** -> chọn **Create Custom Token**.
3. Đặt tên Token: `ChinHuei-Door-Studio-Sync` và cấp **đúng 4 quyền** sau:
   - `Account` -> **Workers Scripts** -> `Edit`
   - `Account` -> **D1** -> `Edit`
   - `Account` -> **Workers R2 Storage** -> `Edit`
   - `Account` -> **Account Settings** -> `Read`
4. Tại mục **Account Resources**: chọn `Include` -> **Specific account** -> chọn đúng tài khoản `fb45ceed52285b8cfb4e7b83b44dd45c`.
5. Bấm **Continue to summary** -> **Create Token**, copy chuỗi Token vừa tạo. *(Không dán token này lên Git hay khung chat.)*

---

## Bước 2: Lưu Token cục bộ vào `cloudflare\.env`

Mở PowerShell tại `F:\ChinHuei_Plastic\cloudflare`:
```powershell
Copy-Item .env.example .env
notepad .env
```
Dán Token vào dòng:
```env
CLOUDFLARE_API_TOKEN=<TOKEN_VUA_TAO>
```
*(Giữ nguyên `CLOUDFLARE_ACCOUNT_ID=fb45ceed52285b8cfb4e7b83b44dd45c`.)*

---

## Bước 3: Kiểm tra kết nối & khởi tạo D1 + R2

Chạy lần lượt trong `F:\ChinHuei_Plastic\cloudflare`:
```powershell
# 1. Xác nhận đúng Account ID fb45ceed52285b8cfb4e7b83b44dd45c
.\cf.ps1 whoami

# 2. Tạo D1 Database (chinhuei-db) và R2 Bucket (chinhuei-updates)
.\cf.ps1 init-resources
```
Sau bước 2, copy `database_id` được in ra điền vào:
- `cloudflare\wrangler.jsonc` (thay `FILL_AFTER_D1_CREATE`)
- `cloudflare\.env` (`D1_DATABASE_ID=...`)

---

## Bước 4: Đẩy cấu trúc bảng Database lên D1

```powershell
# Tạo bảng trên local test trước (tùy chọn)
.\cf.ps1 migrate-local

# Tạo bảng chính thức trên Cloudflare D1
.\cf.ps1 migrate-remote
```

Sau khi hoàn thành Bước 3 & 4, báo lại để triển khai Worker API (`src/index.ts`), trang quản trị cấp key/phân quyền và tích hợp Auto Update + License Check trực tiếp vào `ChinHuei_Door_Studio`.
