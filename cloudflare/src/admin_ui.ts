export const ADMIN_HTML = `<!DOCTYPE html>
<html lang="vi">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>CHIN HUEI Door Studio — Quản Trị Server</title>
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
  <link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=Montserrat:wght@700&display=swap" rel="stylesheet" />
  <style>
    :root {
      --bg: #f4f5f7;
      --panel: #ffffff;
      --panel-sub: #f8f8f8;
      --ink: #262626;
      --muted: #6b7280;
      --line: #e1e1e1;
      --line-dark: #b8bdc4;
      --red: #e10009;
      --red-dark: #b80007;
      --red-soft: #fff1f2;
      --navy: #33449c;
      --navy-dark: #26337a;
      --navy-soft: #eef1fa;
      --nav-bg: #4a4f54;
      --nav-hover: #5e646b;
      --good: #16a34a;
      --good-bg: #eaf8f0;
      --danger: #b20000;
      --danger-bg: #fef2f2;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      background: var(--bg);
      color: var(--ink);
      font-family: 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
      font-size: 13px;
      line-height: 1.5;
    }
    .topbar {
      display: flex;
      align-items: stretch;
      background: var(--nav-bg);
      color: #fff;
      min-height: 54px;
      border-bottom: 2px solid #383c40;
    }
    .brand-box {
      background: #fff;
      color: var(--ink);
      padding: 8px 18px;
      display: flex;
      flex-direction: column;
      justify-content: center;
      border-right: 1px solid var(--line);
      border-bottom: 2px solid var(--red);
      margin-bottom: -2px;
      min-width: 230px;
    }
    .brand-title {
      font-family: 'Montserrat', sans-serif;
      font-weight: 700;
      font-size: 15px;
      color: var(--red);
      letter-spacing: 0.02em;
      line-height: 1.1;
    }
    .brand-sub {
      font-size: 10px;
      font-weight: 700;
      color: var(--navy-dark);
      letter-spacing: 0.06em;
      margin-top: 2px;
    }
    .nav-tabs {
      display: flex;
      flex: 1;
      overflow-x: auto;
    }
    .nav-tab {
      border: 0;
      background: transparent;
      color: rgba(255, 255, 255, 0.86);
      font-family: 'Montserrat', sans-serif;
      font-weight: 700;
      font-size: 12px;
      letter-spacing: 0.03em;
      text-transform: uppercase;
      padding: 0 20px;
      cursor: pointer;
      border-right: 1px solid rgba(255, 255, 255, 0.12);
      white-space: nowrap;
    }
    .nav-tab:hover { background: var(--nav-hover); color: #fff; }
    .nav-tab.active { background: var(--red); color: #fff; }
    .top-actions {
      display: flex;
      align-items: center;
      padding: 0 14px;
      gap: 8px;
    }
    .btn {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 6px;
      padding: 7px 13px;
      border-radius: 5px;
      border: 1px solid var(--line-dark);
      background: #fff;
      color: var(--ink);
      font-weight: 600;
      font-size: 12px;
      cursor: pointer;
      text-decoration: none;
    }
    .btn:hover { border-color: var(--navy); color: var(--navy); background: var(--navy-soft); }
    .btn-red {
      background: var(--red);
      border-color: var(--red-dark);
      color: #fff;
      font-family: 'Montserrat', sans-serif;
      font-weight: 700;
      text-transform: uppercase;
      font-size: 11.5px;
      letter-spacing: 0.03em;
    }
    .btn-red:hover { background: var(--red-dark); border-color: var(--red-dark); color: #fff; }
    .btn-navy {
      background: var(--navy);
      border-color: var(--navy-dark);
      color: #fff;
    }
    .btn-navy:hover { background: var(--navy-dark); border-color: var(--navy-dark); color: #fff; }
    .btn-danger {
      color: var(--danger);
      border-color: #fca5a5;
      background: #fff;
    }
    .btn-danger:hover { background: var(--danger-bg); border-color: var(--danger); color: var(--danger); }
    .btn-sm { padding: 4px 9px; font-size: 11.5px; }
    .container { max-width: 1280px; margin: 18px auto; padding: 0 16px; }
    .card {
      background: var(--panel);
      border: 1px solid var(--line);
      border-radius: 8px;
      padding: 16px;
      margin-bottom: 16px;
    }
    .card-title {
      font-family: 'Montserrat', sans-serif;
      font-weight: 700;
      font-size: 14px;
      text-transform: uppercase;
      color: var(--ink);
      margin: 0 0 12px 0;
      padding-bottom: 8px;
      border-bottom: 2px solid var(--red);
      display: inline-block;
    }
    .grid-form {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
      gap: 10px;
      align-items: end;
    }
    label { display: block; font-size: 11.5px; font-weight: 600; color: var(--muted); margin-bottom: 4px; }
    input, select {
      width: 100%;
      padding: 7px 9px;
      border: 1px solid var(--line-dark);
      border-radius: 5px;
      font-family: inherit;
      font-size: 12.5px;
      background: #fff;
      color: var(--ink);
    }
    input:focus, select:focus { outline: none; border-color: var(--navy); box-shadow: 0 0 0 2px var(--navy-soft); }
    table { width: 100%; border-collapse: collapse; font-size: 12.5px; }
    th, td { text-align: left; padding: 8px 10px; border-bottom: 1px solid var(--line); vertical-align: top; }
    th { background: var(--panel-sub); font-weight: 700; color: var(--muted); font-size: 11px; text-transform: uppercase; }
    .mono { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 12px; }
    .badge {
      display: inline-block;
      padding: 2px 8px;
      border-radius: 4px;
      font-size: 11px;
      font-weight: 700;
    }
    .badge-active { background: var(--good-bg); color: var(--good); }
    .badge-suspended { background: #fef3c7; color: #b45309; }
    .badge-revoked, .badge-disabled { background: var(--danger-bg); color: var(--danger); }
    .badge-navy { background: var(--navy-soft); color: var(--navy-dark); }
    .badge-red { background: var(--red-soft); color: var(--red); }
    .login-wrap {
      max-width: 420px;
      margin: 72px auto;
      background: #fff;
      border: 1px solid var(--line);
      border-radius: 8px;
      overflow: hidden;
    }
    .login-head {
      background: var(--nav-bg);
      color: #fff;
      padding: 16px 20px;
      border-bottom: 3px solid var(--red);
    }
    .login-body { padding: 20px; }
    .toast {
      position: fixed;
      right: 16px;
      bottom: 16px;
      background: var(--ink);
      color: #fff;
      padding: 10px 14px;
      border-radius: 6px;
      font-size: 12.5px;
      z-index: 99;
      display: none;
    }
    .toast.err { background: var(--danger); }
    .hidden { display: none !important; }
    .device-chip {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      background: var(--panel-sub);
      border: 1px solid var(--line);
      border-radius: 4px;
      padding: 4px 8px;
      margin-bottom: 4px;
    }
    .perm-grid {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
      gap: 6px;
      margin-top: 8px;
    }
    .perm-item {
      display: flex;
      align-items: center;
      gap: 6px;
      padding: 5px 8px;
      border: 1px solid var(--line);
      border-radius: 5px;
      background: var(--panel-sub);
      font-size: 12px;
      cursor: pointer;
    }
    .perm-item input { width: auto; }
  </style>
</head>
<body>
  <div id="loginView" class="login-wrap">
    <div class="login-head">
      <div style="font-family:Montserrat,sans-serif;font-weight:700;font-size:15px;">CHIN HUEI DOOR STUDIO</div>
      <div style="font-size:11.5px;color:#d1d5db;margin-top:2px;">Cổng Quản Trị Server Độc Lập (Cơ sở dữ liệu · Lưu trữ · License · RBAC)</div>
    </div>
    <div class="login-body">
      <label for="adminKeyInput">Mã Quản Trị (ADMIN_API_KEY)</label>
      <input id="adminKeyInput" type="password" placeholder="Nhập Mã Quản Trị (ADMIN_API_KEY)" />
      <div style="margin-top:12px;display:flex;justify-content:flex-end;">
        <button id="loginBtn" class="btn btn-red" type="button">Đăng nhập quản trị</button>
      </div>
      <div id="loginErr" style="color:var(--danger);font-size:12px;margin-top:8px;"></div>
    </div>
  </div>

  <div id="appView" class="hidden">
    <header class="topbar">
      <div class="brand-box">
        <div class="brand-title">CHIN HUEI</div>
        <div class="brand-sub">SERVER ADMIN</div>
      </div>
      <nav class="nav-tabs">
        <button class="nav-tab active" data-tab="licenses">1. Cấp Key &amp; License</button>
        <button class="nav-tab" data-tab="rbac">2. Tài Khoản &amp; Phân Quyền</button>
        <button class="nav-tab" data-tab="releases">3. Auto Update (Server)</button>
        <button class="nav-tab" data-tab="audit">4. Nhật Ký</button>
      </nav>
      <div class="top-actions">
        <a class="btn btn-sm" href="/orders" target="_blank">Web Lên Đơn (/orders)</a>
        <a class="btn btn-sm" href="/register" target="_blank">Trang Đăng Ký (/register)</a>
        <button id="refreshBtn" class="btn btn-sm" type="button">Làm mới</button>
        <button id="logoutBtn" class="btn btn-sm btn-danger" type="button">Thoát</button>
      </div>
    </header>

    <main class="container">
      <!-- TAB 1: LICENSES -->
      <section id="tab-licenses">
        <div class="card">
          <h2 class="card-title">Cấp License Key Mới</h2>
          <form id="issueForm" class="grid-form">
            <div>
              <label>Tên khách hàng / Xưởng</label>
              <input id="licCustomer" required placeholder="VD: Xưởng Nhựa ChinHuei HCM" />
            </div>
            <div>
              <label>Số điện thoại</label>
              <input id="licPhone" placeholder="09xx..." />
            </div>
            <div>
              <label>Gói License</label>
              <select id="licPlan">
                <option value="standard">Standard</option>
                <option value="pro" selected>Pro</option>
                <option value="enterprise">Enterprise</option>
                <option value="trial">Trial</option>
              </select>
            </div>
            <div>
              <label>Số máy tối đa</label>
              <input id="licMaxDevices" type="number" min="1" max="100" value="1" />
            </div>
            <div>
              <label>Thời hạn (ngày, 0 = vĩnh viễn)</label>
              <input id="licDays" type="number" min="0" value="365" />
            </div>
            <div>
              <label>Gán tài khoản (tùy chọn)</label>
              <select id="licUserId"><option value="">-- Không gán --</option></select>
            </div>
            <div>
              <label>Ghi chú</label>
              <input id="licNote" placeholder="Hợp đồng / ghi chú..." />
            </div>
            <div>
              <button class="btn btn-red" style="width:100%;" type="submit">+ Cấp Key Ngay</button>
            </div>
          </form>
          <div id="issuedBanner" class="hidden" style="margin-top:12px;padding:10px 12px;background:var(--good-bg);border:1px solid var(--good);border-radius:6px;display:flex;align-items:center;justify-content:space-between;gap:10px;">
            <div><strong>Key vừa cấp:</strong> <span id="issuedKeyText" class="mono"></span></div>
            <button id="copyIssuedBtn" class="btn btn-sm btn-navy" type="button">Copy Key</button>
          </div>
        </div>

        <div class="card">
          <h2 class="card-title">Danh Sách License &amp; Thiết Bị (HWID)</h2>
          <div style="overflow-x:auto;">
            <table>
              <thead>
                <tr>
                  <th>License Key</th>
                  <th>Khách hàng</th>
                  <th>Gói / Máy</th>
                  <th>Hạn dùng</th>
                  <th>Trạng thái</th>
                  <th>Thiết bị kích hoạt</th>
                  <th>Thao tác</th>
                </tr>
              </thead>
              <tbody id="licensesBody"></tbody>
            </table>
          </div>
        </div>
      </section>

      <!-- TAB 2: RBAC & USERS -->
      <section id="tab-rbac" class="hidden">
        <div class="card">
          <h2 class="card-title">Ma Trận Phân Quyền (RBAC)</h2>
          <div id="rolesContainer"></div>
        </div>

        <div class="card">
          <h2 class="card-title">Tạo Tài Khoản Vận Hành</h2>
          <form id="userForm" class="grid-form">
            <div>
              <label>Tài khoản (ID / Email)</label>
              <input id="uEmail" type="text" required minlength="3" placeholder="VD: admin, nv01 hoặc email@..." />
            </div>
            <div>
              <label>Họ tên</label>
              <input id="uName" required placeholder="Nguyễn Văn A" />
            </div>
            <div>
              <label>Số điện thoại</label>
              <input id="uPhone" placeholder="09xx..." />
            </div>
            <div>
              <label>Mật khẩu</label>
              <input id="uPass" type="password" required minlength="4" placeholder="Tối thiểu 4 ký tự" />
            </div>
            <div>
              <label>Vai trò</label>
              <select id="uRole"></select>
            </div>
            <div>
              <button class="btn btn-navy" style="width:100%;" type="submit">+ Tạo Tài Khoản</button>
            </div>
          </form>
        </div>

        <div class="card">
          <h2 class="card-title">Danh Sách Tài Khoản</h2>
          <table>
            <thead>
              <tr>
                <th>ID</th>
                <th>Tài khoản (ID / Email)</th>
                <th>Họ tên / SĐT</th>
                <th>Vai trò</th>
                <th>Trạng thái</th>
                <th>Cập nhật</th>
              </tr>
            </thead>
            <tbody id="usersBody"></tbody>
          </table>
        </div>
      </section>

      <!-- TAB 3: AUTO UPDATE -->
      <section id="tab-releases" class="hidden">
        <div class="card">
          <h2 class="card-title">Danh Sách Phiên Bản Auto Update (Server)</h2>
          <p style="margin:0 0 12px 0;color:var(--muted);">
            Dùng công cụ phát hành nội bộ trên PC để đóng gói, tính SHA-256, tải <span class="mono">.exe</span> lên Server và công bố phiên bản mới.
          </p>
          <table>
            <thead>
              <tr>
                <th>Version</th>
                <th>Kênh</th>
                <th>SHA-256 / Size</th>
                <th>Ghi chú</th>
                <th>Phát hành</th>
                <th>Tải từ Server</th>
              </tr>
            </thead>
            <tbody id="releasesBody"></tbody>
          </table>
        </div>
      </section>

      <!-- TAB 4: AUDIT -->
      <section id="tab-audit" class="hidden">
        <div class="card">
          <h2 class="card-title">Nhật Ký Hệ Thống (50 Hoạt Động Gần Nhất)</h2>
          <table>
            <thead>
              <tr>
                <th>Thời gian (UTC)</th>
                <th>Hành động</th>
                <th>Đối tượng</th>
                <th>Chi tiết</th>
                <th>IP</th>
              </tr>
            </thead>
            <tbody id="auditBody"></tbody>
          </table>
        </div>
      </section>
    </main>
  </div>

  <div id="toast" class="toast"></div>

  <script>
    (function () {
      var KEY_STORAGE = 'chinhuei_admin_key';
      var state = { key: sessionStorage.getItem(KEY_STORAGE) || '', data: null };

      function el(id) { return document.getElementById(id); }
      function toast(msg, isErr) {
        var t = el('toast');
        t.textContent = msg;
        t.className = isErr ? 'toast err' : 'toast';
        t.style.display = 'block';
        clearTimeout(t._tm);
        t._tm = setTimeout(function () { t.style.display = 'none'; }, 2800);
      }
      function esc(s) {
        return String(s == null ? '' : s)
          .replace(/&/g, '&amp;')
          .replace(/</g, '&lt;')
          .replace(/>/g, '&gt;')
          .replace(/"/g, '&quot;');
      }
      async function api(path, opts) {
        opts = opts || {};
        var headers = Object.assign({ 'X-Admin-Key': state.key }, opts.headers || {});
        if (opts.body && typeof opts.body !== 'string') {
          headers['Content-Type'] = 'application/json';
          opts.body = JSON.stringify(opts.body);
        }
        var res = await fetch(path, Object.assign({}, opts, { headers: headers }));
        var json = await res.json().catch(function () { return {}; });
        if (!res.ok) {
          throw new Error(json.error || ('HTTP ' + res.status));
        }
        return json;
      }

      async function loadAll() {
        var results = await Promise.all([
          api('/api/v1/admin/licenses'),
          api('/api/v1/admin/roles'),
          api('/api/v1/admin/users'),
          api('/api/v1/admin/releases'),
          api('/api/v1/admin/audit?limit=50')
        ]);
        state.data = {
          licenses: results[0].licenses || [],
          rolesPayload: results[1],
          users: results[2].users || [],
          releases: results[3].releases || [],
          audit: results[4].logs || []
        };
        renderAll();
      }

      function renderAll() {
        var d = state.data;
        if (!d) return;

        // Populate selects
        var licUserSel = el('licUserId');
        licUserSel.innerHTML = '<option value="">-- Không gán --</option>' +
          d.users.map(function (u) {
            return '<option value="' + u.id + '">' + esc(u.full_name) + ' (' + esc(u.email) + ')</option>';
          }).join('');

        var uRoleSel = el('uRole');
        uRoleSel.innerHTML = d.rolesPayload.roles.map(function (r) {
          return '<option value="' + r.id + '">' + esc(r.name) + ' (' + esc(r.code) + ')</option>';
        }).join('');

        // Render licenses
        el('licensesBody').innerHTML = d.licenses.map(function (l) {
          var badgeCls = 'badge-' + l.status;
          var devs = (l.devices || []).map(function (dev) {
            return '<div class="device-chip">' +
              '<div><span class="mono">' + esc(dev.machine_hwid) + '</span>' +
              (dev.machine_name ? ' <small style="color:var(--muted)">(' + esc(dev.machine_name) + ')</small>' : '') +
              (dev.is_active ? '' : ' <span class="badge badge-disabled">Đã ngắt</span>') +
              '</div>' +
              '<button class="btn btn-sm btn-danger" onclick="window.__unbindDev(' + l.id + ',' + dev.id + ')">Gỡ máy</button>' +
            '</div>';
          }).join('');
          return '<tr>' +
            '<td class="mono"><strong>' + esc(l.license_key) + '</strong><br><button class="btn btn-sm" style="margin-top:4px;" onclick="window.__copyKey(\\'' + esc(l.license_key) + '\\')">Copy</button></td>' +
            '<td><strong>' + esc(l.customer_name) + '</strong><br><small style="color:var(--muted)">' + esc(l.customer_phone) + (l.note ? ' · ' + esc(l.note) : '') + '</small></td>' +
            '<td><span class="badge badge-navy">' + esc(l.plan) + '</span><br><small>Tối đa: ' + l.max_devices + ' máy</small></td>' +
            '<td>' + (l.expires_at ? esc(l.expires_at.slice(0, 10)) : '<em>Vĩnh viễn</em>') + '</td>' +
            '<td><span class="badge ' + badgeCls + '">' + esc(l.status) + '</span></td>' +
            '<td style="min-width:220px;">' + (devs || '<small style="color:var(--muted)">Chưa kích hoạt máy nào</small>') + '</td>' +
            '<td>' +
              '<div style="display:flex;flex-direction:column;gap:4px;">' +
              (l.status !== 'active' ? '<button class="btn btn-sm btn-navy" onclick="window.__setLicStatus(' + l.id + ',\\'active\\')">Kích hoạt</button>' : '') +
              (l.status === 'active' ? '<button class="btn btn-sm" onclick="window.__setLicStatus(' + l.id + ',\\'suspended\\')">Tạm khóa</button>' : '') +
              (l.status !== 'revoked' ? '<button class="btn btn-sm btn-danger" onclick="window.__setLicStatus(' + l.id + ',\\'revoked\\')">Thu hồi</button>' : '') +
              '</div>' +
            '</td>' +
          '</tr>';
        }).join('') || '<tr><td colspan="7" style="color:var(--muted);">Chưa có License nào.</td></tr>';

        // Render RBAC
        var allPerms = d.rolesPayload.permissions || [];
        el('rolesContainer').innerHTML = d.rolesPayload.roles.map(function (r) {
          var assigned = r.permissions || [];
          var checks = allPerms.map(function (p) {
            var checked = assigned.indexOf(p.code) !== -1 ? 'checked' : '';
            return '<label class="perm-item">' +
              '<input type="checkbox" data-role="' + r.id + '" value="' + esc(p.code) + '" ' + checked + ' />' +
              '<span><strong>' + esc(p.code) + '</strong><br><small style="color:var(--muted)">' + esc(p.description) + '</small></span>' +
            '</label>';
          }).join('');
          return '<div style="border:1px solid var(--line);border-radius:6px;padding:12px;margin-bottom:12px;">' +
            '<div style="display:flex;justify-content:space-between;align-items:center;gap:10px;">' +
              '<div><strong>' + esc(r.name) + '</strong> <span class="badge badge-navy">' + esc(r.code) + '</span><br><small style="color:var(--muted)">' + esc(r.description) + '</small></div>' +
              '<button class="btn btn-sm btn-navy" onclick="window.__saveRolePerms(' + r.id + ')">Lưu quyền</button>' +
            '</div>' +
            '<div class="perm-grid">' + checks + '</div>' +
          '</div>';
        }).join('');

        // Render Users
        el('usersBody').innerHTML = d.users.map(function (u) {
          var roleOpts = d.rolesPayload.roles.map(function (r) {
            return '<option value="' + r.id + '"' + (r.id === u.role_id ? ' selected' : '') + '>' + esc(r.name) + '</option>';
          }).join('');
          var stOpts = ['active', 'suspended', 'disabled'].map(function (s) {
            return '<option value="' + s + '"' + (s === u.status ? ' selected' : '') + '>' + s + '</option>';
          }).join('');
          return '<tr>' +
            '<td>' + u.id + '</td>' +
            '<td class="mono">' + esc(u.email) + '</td>' +
            '<td><strong>' + esc(u.full_name) + '</strong><br><small style="color:var(--muted)">' + esc(u.phone) + '</small></td>' +
            '<td><select id="ur-' + u.id + '">' + roleOpts + '</select></td>' +
            '<td><select id="us-' + u.id + '">' + stOpts + '</select></td>' +
            '<td>' +
              '<button class="btn btn-sm btn-navy" onclick="window.__saveUser(' + u.id + ')">Lưu</button> ' +
              '<button class="btn btn-sm" onclick="window.__resetPass(' + u.id + ')">Đổi Pass</button>' +
            '</td>' +
          '</tr>';
        }).join('') || '<tr><td colspan="6" style="color:var(--muted);">Chưa có tài khoản nào.</td></tr>';

        // Render Releases
        el('releasesBody').innerHTML = d.releases.map(function (rel) {
          var mb = (Number(rel.file_size || 0) / (1024 * 1024)).toFixed(2);
          return '<tr>' +
            '<td><strong class="mono">' + esc(rel.version) + '</strong></td>' +
            '<td><span class="badge badge-navy">' + esc(rel.channel) + '</span>' +
              (rel.is_mandatory ? ' <span class="badge badge-red">Bắt buộc</span>' : '') + '</td>' +
            '<td class="mono"><small>' + esc(rel.sha256) + '</small><br><small>' + mb + ' MB</small></td>' +
            '<td>' + esc(rel.release_notes) + '</td>' +
            '<td>' +
              '<span class="badge ' + (rel.is_published ? 'badge-active' : 'badge-suspended') + '">' +
                (rel.is_published ? 'Đang phát hành' : 'Bản nháp') +
              '</span><br>' +
              '<button class="btn btn-sm" style="margin-top:4px;" onclick="window.__toggleRelease(' + rel.id + ',' + (rel.is_published ? 0 : 1) + ')">' +
                (rel.is_published ? 'Ẩn bản này' : 'Công bố') +
              '</button>' +
            '</td>' +
            '<td>' +
              '<a class="btn btn-sm btn-navy" href="/api/v1/update/download/' + encodeURIComponent(rel.version) + '/exe">Tải .exe</a> ' +
              (rel.setup_r2_key ? '<a class="btn btn-sm" href="/api/v1/update/download/' + encodeURIComponent(rel.version) + '/setup">Tải Setup</a>' : '') +
            '</td>' +
          '</tr>';
        }).join('') || '<tr><td colspan="6" style="color:var(--muted);">Chưa có bản cập nhật nào trên Server.</td></tr>';

        // Render Audit
        el('auditBody').innerHTML = d.audit.map(function (a) {
          return '<tr>' +
            '<td class="mono"><small>' + esc(a.created_at) + '</small></td>' +
            '<td><span class="badge badge-navy">' + esc(a.action) + '</span></td>' +
            '<td>' + esc(a.target_type) + ' #' + esc(a.target_id) + '</td>' +
            '<td class="mono"><small>' + esc(a.detail_json) + '</small></td>' +
            '<td class="mono"><small>' + esc(a.ip_address) + '</small></td>' +
          '</tr>';
        }).join('') || '<tr><td colspan="5" style="color:var(--muted);">Chưa có nhật ký.</td></tr>';
      }

      window.__copyKey = function (k) {
        navigator.clipboard.writeText(k).then(function () { toast('Đã copy: ' + k); });
      };
      window.__setLicStatus = async function (id, status) {
        try {
          await api('/api/v1/admin/licenses/' + id, { method: 'PATCH', body: { status: status } });
          toast('Đã cập nhật trạng thái License');
          await loadAll();
        } catch (e) { toast(e.message, true); }
      };
      window.__unbindDev = async function (licId, devId) {
        try {
          await api('/api/v1/admin/licenses/' + licId + '/devices/' + devId, { method: 'DELETE' });
          toast('Đã gỡ thiết bị khỏi License');
          await loadAll();
        } catch (e) { toast(e.message, true); }
      };
      window.__saveRolePerms = async function (roleId) {
        try {
          var boxes = document.querySelectorAll('input[data-role="' + roleId + '"]');
          var perms = [];
          boxes.forEach(function (b) { if (b.checked) perms.push(b.value); });
          await api('/api/v1/admin/roles/' + roleId + '/permissions', { method: 'PUT', body: { permissions: perms } });
          toast('Đã lưu phân quyền cho vai trò #' + roleId);
          await loadAll();
        } catch (e) { toast(e.message, true); }
      };
      window.__saveUser = async function (userId) {
        try {
          var role_id = Number(el('ur-' + userId).value);
          var status = el('us-' + userId).value;
          await api('/api/v1/admin/users/' + userId, { method: 'PATCH', body: { role_id: role_id, status: status } });
          toast('Đã cập nhật tài khoản #' + userId);
          await loadAll();
        } catch (e) { toast(e.message, true); }
      };
      window.__resetPass = async function (userId) {
        var newPass = prompt('Nhập mật khẩu mới cho tài khoản #' + userId + ' (tối thiểu 4 ký tự):');
        if (!newPass) return;
        if (newPass.length < 4) { toast('Mật khẩu phải >= 4 ký tự', true); return; }
        try {
          await api('/api/v1/admin/users/' + userId, { method: 'PATCH', body: { password: newPass } });
          toast('Đã đổi mật khẩu cho tài khoản #' + userId);
        } catch (e) { toast(e.message, true); }
      };
      window.__toggleRelease = async function (relId, pub) {
        try {
          await api('/api/v1/admin/releases/' + relId, { method: 'PATCH', body: { is_published: pub === 1 } });
          toast('Đã cập nhật trạng thái bản phát hành');
          await loadAll();
        } catch (e) { toast(e.message, true); }
      };

      async function tryLogin(key) {
        state.key = key.trim();
        if (!state.key) { el('loginErr').textContent = 'Vui lòng nhập ADMIN_API_KEY.'; return; }
        el('loginErr').textContent = '';
        try {
          await loadAll();
          sessionStorage.setItem(KEY_STORAGE, state.key);
          el('loginView').classList.add('hidden');
          el('appView').classList.remove('hidden');
        } catch (e) {
          sessionStorage.removeItem(KEY_STORAGE);
          state.key = '';
          el('loginErr').textContent = 'Không hợp lệ: ' + e.message;
        }
      }

      el('loginBtn').addEventListener('click', function () { tryLogin(el('adminKeyInput').value); });
      el('adminKeyInput').addEventListener('keydown', function (ev) { if (ev.key === 'Enter') tryLogin(el('adminKeyInput').value); });
      el('logoutBtn').addEventListener('click', function () {
        sessionStorage.removeItem(KEY_STORAGE);
        state.key = '';
        el('appView').classList.add('hidden');
        el('loginView').classList.remove('hidden');
      });
      el('refreshBtn').addEventListener('click', function () { loadAll().then(function () { toast('Đã làm mới dữ liệu'); }); });

      document.querySelectorAll('.nav-tab').forEach(function (btn) {
        btn.addEventListener('click', function () {
          document.querySelectorAll('.nav-tab').forEach(function (b) { b.classList.remove('active'); });
          btn.classList.add('active');
          var target = btn.getAttribute('data-tab');
          ['licenses', 'rbac', 'releases', 'audit'].forEach(function (t) {
            el('tab-' + t).classList.toggle('hidden', t !== target);
          });
        });
      });

      el('issueForm').addEventListener('submit', async function (ev) {
        ev.preventDefault();
        try {
          var days = Number(el('licDays').value || 0);
          var uid = el('licUserId').value ? Number(el('licUserId').value) : null;
          var res = await api('/api/v1/admin/licenses', {
            method: 'POST',
            body: {
              customer_name: el('licCustomer').value.trim(),
              customer_phone: el('licPhone').value.trim(),
              plan: el('licPlan').value,
              max_devices: Number(el('licMaxDevices').value || 1),
              expires_days: days > 0 ? days : null,
              user_id: uid,
              note: el('licNote').value.trim()
            }
          });
          el('issuedKeyText').textContent = res.license.license_key;
          el('issuedBanner').classList.remove('hidden');
          toast('Đã cấp key thành công!');
          await loadAll();
        } catch (e) { toast(e.message, true); }
      });

      el('copyIssuedBtn').addEventListener('click', function () {
        var k = el('issuedKeyText').textContent;
        if (k) window.__copyKey(k);
      });

      el('userForm').addEventListener('submit', async function (ev) {
        ev.preventDefault();
        try {
          await api('/api/v1/admin/users', {
            method: 'POST',
            body: {
              email: el('uEmail').value.trim(),
              full_name: el('uName').value.trim(),
              phone: el('uPhone').value.trim(),
              password: el('uPass').value,
              role_id: Number(el('uRole').value)
            }
          });
          el('userForm').reset();
          toast('Đã tạo tài khoản thành công!');
          await loadAll();
        } catch (e) { toast(e.message, true); }
      });

      if (state.key) {
        tryLogin(state.key);
      }
    })();
  </script>
</body>
</html>
`;
