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
      <div style="font-size:11.5px;color:#d1d5db;margin-top:2px;">Cổng Quản Trị Server Độc Lập (Tài khoản · Phân quyền · Cập nhật Server)</div>
    </div>
    <div class="login-body">
      <form id="adminAccountForm">
        <div style="margin-bottom:8px;">
          <label for="adminAccountId">Gmail Quản trị (Super Admin)</label>
          <input id="adminAccountId" type="email" placeholder="plasticchinhuei@gmail.com" autocomplete="username" required />
        </div>
        <div style="margin-bottom:12px;">
          <label for="adminPassword">Mật khẩu</label>
          <input id="adminPassword" type="password" placeholder="Nhập mật khẩu..." autocomplete="current-password" required />
        </div>
        <div style="display:flex;justify-content:flex-end;">
          <button id="loginAccountBtn" class="btn btn-red" type="submit" style="width:100%;">Đăng nhập Quản trị</button>
        </div>
      </form>
      <div id="loginErr" style="color:var(--danger);font-size:12px;margin-top:8px;"></div>
    </div>
  </div>

  <div id="appView" class="hidden">
    <header class="topbar">
      <div class="brand-box">
        <div class="brand-title">CHIN HUEI</div>
        <div class="brand-sub">SERVER ADMIN <span id="adminWhoBadge" style="margin-left:6px;color:#fecaca;"></span></div>
      </div>
      <nav class="nav-tabs">
        <button class="nav-tab active" data-tab="rbac">1. Quản Lý Đăng Ký &amp; Cấp Quyền</button>
        <button class="nav-tab" data-tab="releases">2. Auto Update (Server)</button>
        <button class="nav-tab" data-tab="audit">3. Nhật Ký</button>
      </nav>
      <div class="top-actions">
        <a class="btn btn-sm" href="/track" target="_blank">📊 Theo dõi SX (/track)</a>
        <a class="btn btn-sm" href="/m" target="_blank">📱 Quét QR (/m)</a>
        <a class="btn btn-sm" href="/orders" target="_blank">Web Lên Đơn (/orders)</a>
        <a class="btn btn-sm" href="/register" target="_blank">Trang Đăng Ký (/register)</a>
        <button id="refreshBtn" class="btn btn-sm" type="button">Làm mới</button>
        <button id="logoutBtn" class="btn btn-sm btn-danger" type="button">Thoát</button>
      </div>
    </header>

    <main class="container">
      <!-- TAB 1: RBAC & USERS -->
      <section id="tab-rbac">
        <div class="card">
          <div style="display:flex;justify-content:space-between;align-items:center;gap:10px;flex-wrap:wrap;margin-bottom:10px;">
            <h2 class="card-title" style="margin:0;border:none;padding:0;">Danh Sách Gmail Đăng Ký &amp; Cấp Quyền</h2>
            <div id="userFilterBar" style="display:flex;gap:6px;flex-wrap:wrap;">
              <button type="button" class="btn btn-sm btn-navy" data-uf="all">Tất cả</button>
              <button type="button" class="btn btn-sm" data-uf="viewer">⏳ Chờ cấp quyền (Chỉ Xem)</button>
              <button type="button" class="btn btn-sm" data-uf="unverified">✉ Chưa XN Gmail</button>
              <button type="button" class="btn btn-sm" data-uf="granted">✓ Đã cấp quyền</button>
            </div>
          </div>
          <div style="overflow-x:auto;">
            <table>
              <thead>
                <tr>
                  <th>ID</th>
                  <th>Gmail / Tài khoản</th>
                  <th>Họ tên / SĐT</th>
                  <th>Xác nhận Gmail</th>
                  <th>Vai trò (Quyền)</th>
                  <th>Trạng thái</th>
                  <th>Cập nhật &amp; Cấp quyền</th>
                </tr>
              </thead>
              <tbody id="usersBody"></tbody>
            </table>
          </div>
        </div>

        <div class="card">
          <h2 class="card-title">Tạo Tài Khoản Nhân Sự Trực Tiếp</h2>
          <form id="userForm" class="grid-form">
            <div>
              <label>Gmail / Tài khoản</label>
              <input id="uEmail" type="email" required minlength="3" placeholder="VD: nhanvien@gmail.com" />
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
          <h2 class="card-title">Ma Trận Phân Quyền Theo Vai Trò (RBAC)</h2>
          <div id="rolesContainer"></div>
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

  <div id="stagePermModal" class="hidden" style="position:fixed;inset:0;background:rgba(0,0,0,0.5);z-index:80;display:flex;align-items:center;justify-content:center;padding:16px;">
    <div class="card" style="width:100%;max-width:560px;margin:0;">
      <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:10px;">
        <h3 style="margin:0;color:var(--navy);">Phân Công Đoạn Theo Nhân Sự</h3>
        <button id="closeStageModalBtn" class="btn btn-sm" type="button">Đóng</button>
      </div>
      <div id="stageModalUserLabel" style="margin-bottom:10px;font-weight:700;"></div>
      <div id="stageModalBoxes" class="perm-grid" style="margin-bottom:10px;"></div>
      <label class="perm-item" style="margin-bottom:12px;">
        <input type="checkbox" id="stageCanResolve" />
        <span><strong>Quyền xử lý / mở khóa lỗi</strong> (cho sửa tại chỗ hoặc trả cắt CNC)</span>
      </label>
      <div style="display:flex;justify-content:space-between;gap:8px;">
        <button id="resetStagePermsBtn" class="btn btn-sm" type="button">Khôi phục theo Role mặc định</button>
        <button id="saveStagePermsBtn" class="btn btn-sm btn-navy" type="button">Lưu phân công đoạn</button>
      </div>
    </div>
  </div>

  <div id="toast" class="toast"></div>

  <script>
    (function () {
      var SESSION_KEY = 'chinhuei_account_session_v1';
      var AUTH_KEY = 'chinhuei_order_auth_v1';
      var HWID_KEY = 'chinhuei_web_hwid_v1';

      function getHwid() {
        var h = '';
        try { h = localStorage.getItem(HWID_KEY) || ''; } catch (e) {}
        if (!h) {
          h = 'web_' + Math.random().toString(36).slice(2) + Date.now().toString(36);
          try { localStorage.setItem(HWID_KEY, h); } catch (e) {}
        }
        return h;
      }
      function loadAccountSession() {
        try {
          var s = JSON.parse(localStorage.getItem(SESSION_KEY) || 'null');
          return s && s.account_id && s.proof ? s : null;
        } catch (e) { return null; }
      }

      var state = {
        session: loadAccountSession(),
        adminInfo: null,
        userFilter: 'all',
        data: null
      };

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
        var authHeaders = {};
        if (state.session && state.session.account_id && state.session.proof) {
          authHeaders['X-Account-Id'] = state.session.account_id;
          authHeaders['X-Account-Hwid'] = state.session.machine_hwid || getHwid();
          authHeaders['X-Account-Proof'] = state.session.proof;
        }
        var headers = Object.assign(authHeaders, opts.headers || {});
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
          api('/api/v1/admin/me'),
          api('/api/v1/admin/roles'),
          api('/api/v1/admin/users'),
          api('/api/v1/admin/releases'),
          api('/api/v1/admin/audit?limit=50')
        ]);
        state.adminInfo = results[0].admin || null;
        if (state.adminInfo && el('adminWhoBadge')) {
          el('adminWhoBadge').textContent = '· ' + (state.adminInfo.fullName || state.adminInfo.accountId) + ' (' + state.adminInfo.roleCode + ')';
        }
        state.data = {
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

        var uRoleSel = el('uRole');
        uRoleSel.innerHTML = d.rolesPayload.roles.map(function (r) {
          return '<option value="' + r.id + '">' + esc(r.name) + ' (' + esc(r.code) + ')</option>';
        }).join('');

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
        var filteredUsers = (d.users || []).filter(function (u) {
          if (state.userFilter === 'viewer') return u.role_code === 'viewer';
          if (state.userFilter === 'unverified') return Number(u.email_verified) !== 1;
          if (state.userFilter === 'granted') return u.role_code !== 'viewer';
          return true;
        });
        el('usersBody').innerHTML = filteredUsers.map(function (u) {
          var isViewer = u.role_code === 'viewer';
          var isVerified = Number(u.email_verified) === 1;
          var roleOpts = d.rolesPayload.roles.map(function (r) {
            return '<option value="' + r.id + '"' + (r.id === u.role_id ? ' selected' : '') + '>' + esc(r.name) + '</option>';
          }).join('');
          var stOpts = ['active', 'suspended', 'disabled'].map(function (s) {
            return '<option value="' + s + '"' + (s === u.status ? ' selected' : '') + '>' + s + '</option>';
          }).join('');
          var verifyCell = isVerified
            ? '<span class="badge badge-active">✓ Đã XN Gmail</span>'
            : '<span class="badge badge-suspended">⏳ Chưa XN Gmail</span><br><button class="btn btn-sm btn-navy" style="margin-top:4px;" onclick="window.__verifyUserEmail(' + u.id + ')">✓ Duyệt Gmail</button>';
          var roleBadge = isViewer
            ? '<div style="margin-top:4px;"><span class="badge badge-suspended">Chỉ xem (chờ cấp quyền)</span></div>'
            : '';
          return '<tr>' +
            '<td>' + u.id + '</td>' +
            '<td class="mono">' + esc(u.email) + '</td>' +
            '<td><strong>' + esc(u.full_name) + '</strong><br><small style="color:var(--muted)">' + esc(u.phone) + '</small></td>' +
            '<td>' + verifyCell + '</td>' +
            '<td><select id="ur-' + u.id + '">' + roleOpts + '</select>' + roleBadge + '</td>' +
            '<td><select id="us-' + u.id + '">' + stOpts + '</select></td>' +
            '<td>' +
              '<button class="btn btn-sm btn-navy" onclick="window.__saveUser(' + u.id + ')">Lưu</button> ' +
              '<button class="btn btn-sm" onclick="window.__openStagePerms(' + u.id + ')">Phân công đoạn</button> ' +
              '<button class="btn btn-sm" onclick="window.__resetPass(' + u.id + ')">Đổi Pass</button>' +
            '</td>' +
          '</tr>';
        }).join('') || '<tr><td colspan="7" style="color:var(--muted);">Không có tài khoản nào phù hợp bộ lọc.</td></tr>';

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

      window.__verifyUserEmail = async function (userId) {
        try {
          await api('/api/v1/admin/users/' + userId + '/verify-email', { method: 'POST', body: {} });
          toast('✓ Đã xác nhận Gmail cho tài khoản #' + userId);
          await loadAll();
        } catch (e) { toast(e.message, true); }
      };
      document.querySelectorAll('#userFilterBar [data-uf]').forEach(function (btn) {
        btn.addEventListener('click', function () {
          state.userFilter = btn.getAttribute('data-uf') || 'all';
          document.querySelectorAll('#userFilterBar [data-uf]').forEach(function (b) {
            b.className = b === btn ? 'btn btn-sm btn-navy' : 'btn btn-sm';
          });
          renderAll();
        });
      });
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
      var editingStageUserId = 0;
      window.__openStagePerms = async function (userId) {
        try {
          editingStageUserId = userId;
          var res = await api('/api/v1/admin/users/' + userId + '/stages');
          el('stageModalUserLabel').textContent = res.user.full_name + ' (' + res.user.email + ') · Role: ' + res.user.role_name + (res.has_custom_override ? ' [Đã tùy chỉnh]' : ' [Theo Role]');
          var allowed = res.allowed_stages || [];
          el('stageModalBoxes').innerHTML = (res.stages_meta || []).map(function (st) {
            var chk = allowed.indexOf(st.code) !== -1 ? 'checked' : '';
            return '<label class="perm-item"><input type="checkbox" data-stage="' + esc(st.code) + '" ' + chk + ' /><span><strong>' + esc(st.label) + '</strong><br><small style="color:var(--muted)">' + esc(st.roleLabel) + '</small></span></label>';
          }).join('');
          el('stageCanResolve').checked = !!res.can_resolve_issue;
          el('stagePermModal').classList.remove('hidden');
        } catch (e) { toast(e.message, true); }
      };
      el('closeStageModalBtn').addEventListener('click', function () { el('stagePermModal').classList.add('hidden'); });
      el('saveStagePermsBtn').addEventListener('click', async function () {
        if (!editingStageUserId) return;
        var stages = [];
        document.querySelectorAll('#stageModalBoxes input[data-stage]').forEach(function (b) { if (b.checked) stages.push(b.getAttribute('data-stage')); });
        try {
          await api('/api/v1/admin/users/' + editingStageUserId + '/stages', {
            method: 'PUT',
            body: { stages: stages, can_resolve_issue: el('stageCanResolve').checked }
          });
          el('stagePermModal').classList.add('hidden');
          toast('Đã lưu phân công đoạn cho nhân sự #' + editingStageUserId);
        } catch (e) { toast(e.message, true); }
      });
      el('resetStagePermsBtn').addEventListener('click', async function () {
        if (!editingStageUserId) return;
        try {
          await api('/api/v1/admin/users/' + editingStageUserId + '/stages', {
            method: 'PUT',
            body: { reset_to_role_default: true }
          });
          el('stagePermModal').classList.add('hidden');
          toast('Đã khôi phục quyền công đoạn theo Role mặc định');
        } catch (e) { toast(e.message, true); }
      });
      window.__toggleRelease = async function (relId, pub) {
        try {
          await api('/api/v1/admin/releases/' + relId, { method: 'PATCH', body: { is_published: pub === 1 } });
          toast('Đã cập nhật trạng thái bản phát hành');
          await loadAll();
        } catch (e) { toast(e.message, true); }
      };

      async function tryEnterAccountAdmin(silent) {
        if (!state.session || !state.session.proof) return false;
        try {
          await loadAll();
          el('loginView').classList.add('hidden');
          el('appView').classList.remove('hidden');
          return true;
        } catch (e) {
          if (!silent) {
            el('loginErr').textContent = e.message;
          }
          return false;
        }
      }

      el('adminAccountForm').addEventListener('submit', async function (ev) {
        ev.preventDefault();
        el('loginErr').textContent = '';
        var acc = el('adminAccountId').value.trim();
        var pass = el('adminPassword').value;
        try {
          var res = await fetch('/api/v1/auth/login', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              account_id: acc,
              password: pass,
              machine_hwid: getHwid(),
              machine_name: 'ChinHuei Server Admin'
            })
          });
          var data = await res.json();
          if (!res.ok || !data.ok) throw new Error(data.error || 'Sai tài khoản hoặc mật khẩu');
          var canAdmin = (data.access && data.access.admin_panel) || data.role === 'super_admin';
          if (!canAdmin) {
            throw new Error('Tài khoản "' + data.account_id + '" (vai trò: ' + (data.role || 'viewer') + ') không có quyền vào Trang Quản Trị.');
          }
          data.machine_hwid = getHwid();
          state.session = data;
          var ser = JSON.stringify(data);
          localStorage.setItem(SESSION_KEY, ser);
          localStorage.setItem(AUTH_KEY, ser);
          el('adminPassword').value = '';
          await tryEnterAccountAdmin(false);
        } catch (err) {
          el('loginErr').textContent = err.message;
        }
      });

      el('logoutBtn').addEventListener('click', function () {
        state.session = null;
        localStorage.removeItem(SESSION_KEY);
        localStorage.removeItem(AUTH_KEY);
        state.adminInfo = null;
        el('appView').classList.add('hidden');
        el('loginView').classList.remove('hidden');
      });
      el('refreshBtn').addEventListener('click', function () { loadAll().then(function () { toast('Đã làm mới dữ liệu'); }); });

      document.querySelectorAll('.nav-tab').forEach(function (btn) {
        btn.addEventListener('click', function () {
          document.querySelectorAll('.nav-tab').forEach(function (b) { b.classList.remove('active'); });
          btn.classList.add('active');
          var target = btn.getAttribute('data-tab');
          ['rbac', 'releases', 'audit'].forEach(function (t) {
            el('tab-' + t).classList.toggle('hidden', t !== target);
          });
        });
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

      if (state.session) {
        tryEnterAccountAdmin(true);
      }
    })();
  </script>
</body>
</html>
`;
