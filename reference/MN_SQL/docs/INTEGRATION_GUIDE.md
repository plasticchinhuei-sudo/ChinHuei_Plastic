# Hướng dẫn Lắp Ghép & Tích Hợp `MN_SQL` Đa Nền Tảng

`MN_SQL` là module lõi chuẩn hóa dùng chung cho **App Web**, **App PC** và **Plugin SketchUp**, đồng bộ tức thì 3 chiều qua **Cloudflare Edge (`mn-sql-api` + D1 `mn-sql-db` + Durable Object `MnSqlSyncHubDO`)**.

---

## 1. Kiến trúc Đồng bộ & Hạ tầng Cô lập

```mermaid
flowchart LR
    WEB["App Web Khác (mn-sql-sdk.js)"] <-->|"HTTPS + WSS"| CF["Cloudflare: mn-sql-api"]
    PC["App PC MN_SQL (Tauri v2 + mn_sql_sdk)"] <-->|"HTTPS + WSS + SQLite Cache"| CF
    SU["Plugin SketchUp (Ruby + HtmlDialog)"] <-->|"Local IPC 127.0.0.1:47821 (SSO)"| PC
    OTHER["App PC Khác (Rust / C# / Electron)"] <-->|"mn_sql_sdk hoặc 127.0.0.1:47821"| PC
    CF <--> D1[("D1: mn-sql-db")]
    CF <--> DO["Durable Object: MnSqlSyncHubDO"]
```

- **Endpoint Production:** `https://mn-sql-api.ntoan-pham.workers.dev`
- **Google OAuth Client ID (public):** `681909314287-s84ei2dogvv5l8331miaagt11a6csl0k.apps.googleusercontent.com`
- **Lưu ý kích hoạt Google Login trên Web:** Thêm origin `https://mn-sql-api.ntoan-pham.workers.dev` (và domain web ngoài nếu có) vào Google Cloud Console -> Credentials -> **Authorized JavaScript origins**.

---

## 2. Hợp đồng API & Sự kiện Realtime (`schema_ver = 1`)

### Các Endpoint Chính (`/api/v1/*`)
| Nhóm | Method & Path | Chức năng |
| :--- | :--- | :--- |
| **Auth** | `GET /api/v1/auth/config` | Lấy `google_client_id`, `dev_auth_enabled` |
| | `POST /api/v1/auth/google` | Đăng nhập Gmail (verify Google JWKS RS256) |
| | `POST /api/v1/auth/pc/code` / `exchange` | Đổi mã PKCE S256 1 lần cho App PC / SketchUp |
| | `POST /api/v1/auth/refresh` / `logout` / `GET /api/v1/auth/me` | Làm mới JWT (rotation), đăng xuất, xem profile + quyền live |
| **RBAC** | `GET /api/v1/admin/users`, `PATCH /api/v1/admin/users/:id` | Admin duyệt `ACTIVE`/`SUSPENDED` và gán `role` |
| | `PUT /api/v1/admin/users/:id/permissions` | Cấp quyền theo `(app_id, workflow_id, step_no [1..7], can_operate, can_qc)` |
| **7 Bước & QC** | `POST /api/v1/work-items`, `GET /api/v1/work-items`, `GET /api/v1/work-items/:id` | Tạo lệnh 7 bước (`B1..B7`), xem chi tiết + lịch sử QC + Audit |
| | `POST /api/v1/work-items/:id/steps/:step_no/action` | `START`, `FINISH`, `SUBMIT_QC` (`PASS` / `NOT_PASSED` / `DEFECT`), `RESOLVE_DEFECT` kèm `expected_version` (`409` nếu xung đột) |
| **Realtime** | `GET /api/v1/sync/ws` | WebSocket Hibernation đẩy tức thì mọi `SyncEventEnvelope` |
| | `GET /api/v1/sync/delta?since_seq=<n>` | Bù đủ 100% sự kiện khi rớt mạng hoặc lệch `seq` |

---

## 3. Cách Lắp Ghép Vào 3 Hệ Phần Mềm

### A. Lắp vào App Web khác (`connectors/web_js/mn-sql-sdk.js`)
```html
<script src="/connectors/web_js/mn-sql-sdk.js"></script>
<script>
  const client = new window.MnSqlSdk.MnSqlClient({
    baseUrl: "https://mn-sql-api.ntoan-pham.workers.dev",
    appId: "mn_design_web",
    clientSource: "WEB"
  });
  client.on("event", (ev) => {
    console.log("Realtime sync seq:", ev.seq, ev.event_type, ev.payload);
  });
</script>
```

### B. Lắp vào App PC khác (Rust Crate hoặc Local IPC `127.0.0.1:47821`)
1. **App viết bằng Rust:** Thêm dependency vào `Cargo.toml`:
   ```toml
   mn_sql_sdk = { path = "D:/MN_SQL/crates/mn_sql_sdk" }
   mn_sql_protocol = { path = "D:/MN_SQL/crates/mn_sql_protocol" }
   ```
   Khởi tạo `LocalCache::open(...)` + `OsKeyringStore::desktop_default()` + `MnSqlEngine::new(...)`.
2. **App viết bằng C# / C++ / Electron / Python:** Kết nối qua **Local Bridge của `mn_sql_desktop.exe`** tại `http://127.0.0.1:47821`:
   - Đọc token xác thực cục bộ tại `%LOCALAPPDATA%\MN_SQL\bridge_token` (Windows) hoặc `~/Library/Application Support/MN_SQL/bridge_token` (macOS).
   - Gửi kèm header `X-MN-Bridge-Token: <token>` khi gọi `/api/v1/*` hoặc kết nối `ws://127.0.0.1:47821/local/v1/events?bridge_token=<token>` -> tự động dùng chung phiên Gmail, Keyring và SQLite offline cache của Desktop.

### C. Lắp vào Plugin SketchUp (`connectors/sketchup_ruby/`)
- Nạp file `connectors/sketchup_ruby/mn_sql_connector.rb` trong plugin (tách biệt hoàn toàn khỏi Public SSOT Settings của `mn_design`/`mn_gcode`/`mn_class`):
  ```ruby
  require 'D:/MN_SQL/connectors/sketchup_ruby/mn_sql_connector.rb'

  MN_SQL_Connector.on_event do |ev|
    puts "[MN_SQL SketchUp] seq=#{ev['seq']} #{ev['event_type']}"
  end

  MN_SQL_Connector.open_dialog
  ```
- Để đẩy lệnh mới trực tiếp từ model đang mở trên SketchUp:
  ```ruby
  MN_SQL_Connector.push_model_order('SKP-2026-01', 'Tủ bếp trên')
  ```

---

## 4. Khởi chạy & Kiểm thử Nhanh Tại Máy
- **Chạy App PC Native:** `D:\MN_SQL\target\release\mn_sql_desktop.exe`
- **Chạy kiểm tra kết nối nhanh:** `D:\MN_SQL\target\release\mn_sql_desktop.exe --smoke-check`
- **Chạy test toàn workspace Rust:** `cargo test --workspace` (trong `D:\MN_SQL`)
