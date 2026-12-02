# Hướng dẫn triển khai PWA Web Push iOS trên Cloudflare (`F:\App_Door\pwa_push`)

Bộ khung này chạy hoàn toàn trên **Cloudflare Workers + Static Assets + D1 (gói miễn phí)**, cho phép iPhone (iOS **16.4+**) nhận thông báo đẩy chính chủ qua chuẩn **Web Push (VAPID)** mà **không cần App Store hay tài khoản Apple Developer \$99/năm**.

---

## 1. Cấu trúc thư mục

```text
F:\App_Door\pwa_push\
├── package.json            # Dependencies & scripts (dev, deploy, vapid, check)
├── tsconfig.json           # Cấu hình TypeScript strict cho Workers
├── wrangler.jsonc          # Cấu hình Worker + Static Assets + D1 database
├── schema.sql              # Bảng SQLite D1 lưu push_subscriptions
├── .dev.vars.example       # Mẫu biến bí mật khi chạy local (wrangler dev)
├── scripts\
│   ├── gen-vapid.mjs       # Sinh cặp khóa VAPID P-256 miễn phí
│   └── self-check.mjs      # Kiểm tra đóng gói VAPID + AES-128-GCM offline
├── src\
│   └── index.ts            # API Worker (/api/vapid-key, /api/subscribe, /api/push, /api/test-self)
└── public\
    ├── _headers            # Tắt cache cho /sw.js và /manifest.json
    ├── manifest.json       # Khai báo PWA standalone
    ├── sw.js               # Service Worker xử lý sự kiện push & notificationclick
    ├── index.html          # Giao diện cài đặt & test thông báo trên iPhone
    ├── style.css           # Giao diện tối giản, hỗ trợ safe-area iOS
    ├── app.js              # Phát hiện Safari / Standalone, xin quyền & đăng ký Push
    └── icons\              # icon-180.png, icon-192.png, icon-512.png
```

---

## 2. Quy trình Deploy lên Cloudflare (từ đầu đến cuối)

Mở PowerShell tại `F:\App_Door\pwa_push\`:

### Bước 1 — Cài đặt gói và đăng nhập Cloudflare
```powershell
cd F:\App_Door\pwa_push
npm install
npx wrangler login
```

### Bước 2 — Tạo D1 Database và khởi tạo bảng
```powershell
npx wrangler d1 create mn-door-push-db
```
Copy `database_id` vừa in ra, dán thay thế dòng `"database_id": "REPLACE_WITH_YOUR_D1_DATABASE_ID"` trong [wrangler.jsonc](file:///F:/App_Door/pwa_push/wrangler.jsonc). Sau đó chạy tạo bảng:
```powershell
npm run db:init:remote
```

### Bước 3 — Sinh khóa VAPID & nạp Secrets
```powershell
npm run vapid
```
Nạp 3 biến bí mật lên Cloudflare (dán lần lượt giá trị `VAPID_PUBLIC_KEY`, `VAPID_PRIVATE_KEY` vừa sinh và một chuỗi mật khẩu `API_SECRET` tự chọn cho app PC gọi vào):
```powershell
npx wrangler secret put VAPID_PUBLIC_KEY
npx wrangler secret put VAPID_PRIVATE_KEY
npx wrangler secret put API_SECRET
```
*(Tùy chọn: sửa `VAPID_SUBJECT` trong `wrangler.jsonc` thành email thật của anh).*

### Bước 4 — Kiểm tra và Deploy
```powershell
npm run typecheck
npm run check
npm run deploy
```
Sau khi `deploy` xong, Wrangler sẽ trả về URL HTTPS dạng `https://mn-door-pwa-push.<subdomain>.workers.dev`.

---

## 3. Hướng dẫn cài & test trên iPhone thật (iOS 16.4+)

1. Mở URL `https://mn-door-pwa-push.<subdomain>.workers.dev` bằng **Safari** trên iPhone *(không mở qua trình duyệt trong Zalo/Facebook)*.
2. Bấm nút **Chia sẻ (Share)** ở thanh dưới Safari $\rightarrow$ chọn **Thêm vào MH chính (Add to Home Screen)**.
3. Thoát Safari, bấm mở icon **MN Door** vừa tạo ngoài Màn hình chính.
4. Nhập `User ID` (mặc định `default`), bấm **Bật thông báo** $\rightarrow$ chọn **Cho phép (Allow)** trên popup hệ thống iOS.
5. Bấm **Test nổ thông báo (trễ 5s)** rồi **bấm nút nguồn khóa màn hình iPhone ngay**. Sau 5 giây, iPhone sẽ đổ chuông và hiện banner thông báo ngay ngoài màn hình khóa.

---

## 4. Cách App PC Rust (`MN_Door`) hoặc Script bắn thông báo

### Test nhanh bằng PowerShell
```powershell
$headers = @{
  "Authorization" = "Bearer <API_SECRET_CUA_ANH>"
  "Content-Type"  = "application/json"
}
$body = @{
  userId = "default"
  title  = "MN Door - Hoan tat xu ly"
  body   = "Don hang cua #1024 da cat xong."
  url    = "/"
  badge  = 1
} | ConvertTo-Json

Invoke-RestMethod -Method Post -Uri "https://mn-door-pwa-push.<subdomain>.workers.dev/api/push" -Headers $headers -Body $body
```

### Gọi từ Rust (`reqwest`)
```rust
// Cargo.toml: reqwest = { version = "0.12", features = ["json"] }, serde_json = "1"
pub async fn send_pwa_push(
    worker_url: &str,
    api_secret: &str,
    user_id: &str,
    title: &str,
    body: &str,
) -> Result<(), reqwest::Error> {
    let client = reqwest::Client::new();
    let payload = serde_json::json!({
        "userId": user_id,
        "title": title,
        "body": body,
        "url": "/",
        "badge": 1
    });

    client
        .post(format!("{worker_url}/api/push"))
        .bearer_auth(api_secret)
        .json(&payload)
        .send()
        .await?
        .error_for_status()?;

    Ok(())
}
```

---

## 5. Checklist 5 lỗi hay gặp trên iOS Web Push

1. **Không thấy popup xin quyền thông báo trên iPhone:**
   - Phải dùng **iOS 16.4 trở lên**.
   - Phải mở từ **icon ngoài Home Screen**, không mở trong tab Safari thường hay webview Zalo/Facebook.
   - `Notification.requestPermission()` phải nằm bên trong thao tác click nút thật.
2. **Apple trả lỗi `400` khi gửi Push:**
   - Thiếu header `TTL` (trong `src/index.ts` đã ép sẵn `TTL` mặc định `86400`, hoặc nhận `ttl >= 0`).
3. **Nổ vài lần rồi iOS tự tắt Push không báo nữa:**
   - Trong `sw.js`, mọi sự kiện `push` **bắt buộc** gọi `event.waitUntil(self.registration.showNotification(...))`. Không được nhận push ngầm mà không hiển thị thông báo.
4. **Đổi `VAPID_PUBLIC_KEY` mới bị lỗi khi gửi cho máy cũ:**
   - Mỗi subscription gắn chết với `VAPID_PUBLIC_KEY` lúc đăng ký. Nếu đổi key mới, người dùng cần bấm **Tắt / Hủy đăng ký** rồi bấm **Bật thông báo** lại.
5. **Apple trả `404` hoặc `410 Gone`:**
   - Người dùng đã xóa icon khỏi Home Screen hoặc tắt quyền trong Cài đặt iPhone. `src/index.ts` đã tự động xóa endpoint chết này khỏi D1.
