import { PINNED_TOP_NAV_CSS, renderPinnedTopNav } from './shared_nav';

export const MOBILE_MANIFEST_JSON = JSON.stringify(
  {
    name: 'CHIN HUEI Xưởng QR',
    short_name: 'ChinHuei QR',
    start_url: '/m',
    display: 'standalone',
    background_color: '#f4f5f7',
    theme_color: '#e10009',
    orientation: 'portrait',
    icons: [],
  },
  null,
  2,
);

export const MOBILE_SW_JS = `self.addEventListener('install', function (e) {
  self.skipWaiting();
});
self.addEventListener('activate', function (e) {
  e.waitUntil(self.clients.claim());
});
self.addEventListener('notificationclick', function (e) {
  e.notification.close();
  var target = (e.notification.data && e.notification.data.url) || '/m';
  e.waitUntil(self.clients.openWindow(target));
});`;

export const MOBILE_PWA_HTML = `<!DOCTYPE html>
<html lang="vi">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no, viewport-fit=cover" />
  <meta name="apple-mobile-web-app-capable" content="yes" />
  <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent" />
  <meta name="theme-color" content="#e10009" />
  <link rel="manifest" href="/m/manifest.json" />
  <title>CHIN HUEI — App Web Quét QR Xưởng</title>
  <style>
    :root {
      --bg: #f1f5f9;
      --card: #ffffff;
      --ink: #0f172a;
      --muted: #64748b;
      --line: #cbd5e1;
      --red: #e10009;
      --navy: #14375a;
      --green: #16a34a;
      --amber: #d97706;
      --blue: #1d4ed8;
    }
    * { box-sizing: border-box; -webkit-tap-highlight-color: transparent; }
    body {
      margin: 0;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      background: var(--bg);
      color: var(--ink);
      padding-bottom: 62px;
      font-size: 13px;
    }
    .topbar {
      position: sticky; top: 50px; z-index: 20;
      height: 44px;
      background: linear-gradient(90deg, #0f172a, #1e293b);
      color: #fff;
      padding: 0 10px;
      display: flex; align-items: center; justify-content: space-between; gap: 6px;
      border-bottom: 2px solid var(--red);
    }
    .topbar .brand { display: flex; flex-direction: column; min-width: 0; }
    .topbar .brand strong { font-size: 13px; letter-spacing: .2px; white-space: nowrap; }
    .topbar .brand small { font-size: 10.5px; color: #cbd5e1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .top-actions { display: flex; gap: 5px; align-items: center; flex-shrink: 0; }
    .wrap { max-width: 520px; margin: 0 auto; padding: 8px 8px 12px; }
    .card {
      background: var(--card);
      border: 1px solid var(--line);
      border-radius: 12px;
      padding: 10px 11px;
      margin-bottom: 8px;
      box-shadow: 0 2px 6px rgba(15, 23, 42, .05);
    }
    .hidden { display: none !important; }
    label { display: block; font-size: 12px; font-weight: 700; color: var(--muted); margin-bottom: 4px; }
    input, select, textarea {
      width: 100%; border: 1.5px solid var(--line); border-radius: 9px; padding: 9px 10px;
      font-size: 14px; font-family: inherit; background: #fff; color: var(--ink);
    }
    textarea { min-height: 68px; }
    .btn {
      display: inline-flex; align-items: center; justify-content: center; gap: 5px;
      border: 1.5px solid var(--line); border-radius: 10px;
      padding: 9px 12px; font-size: 13.5px; font-weight: 800;
      cursor: pointer; background: #fff; color: var(--ink); width: 100%;
    }
    .btn:active { transform: scale(.98); }
    .btn-primary { background: var(--blue); border-color: var(--blue); color: #fff; }
    .btn-red { background: var(--red); border-color: var(--red); color: #fff; }
    .btn-good { background: var(--green); border-color: var(--green); color: #fff; }
    .btn-warn { background: #fff7ed; border-color: #f59e0b; color: #b45309; }
    .btn-sm { padding: 5px 9px; font-size: 11.5px; width: auto; border-radius: 8px; }
    .btn-xs { padding: 3px 7px; font-size: 11px; width: auto; border-radius: 7px; font-weight: 700; }

    .pill {
      display: inline-flex; align-items: center; padding: 2px 7px; border-radius: 999px;
      font-size: 10.5px; font-weight: 800; background: #e2e8f0; color: #334155; white-space: nowrap;
    }
    .pill-good { background: #dcfce7; color: #15803d; }
    .pill-warn { background: #fef3c7; color: #b45309; }
    .pill-red { background: #fee2e2; color: #b91c1c; }

    .scan-head-row {
      display: flex; justify-content: space-between; align-items: center; gap: 6px;
      padding-bottom: 6px; border-bottom: 1px dashed #e2e8f0;
    }
    .scan-head-left { display: flex; align-items: center; gap: 5px; min-width: 0; }
    .ord-code { font-size: 13.5px; font-weight: 900; color: var(--navy); white-space: nowrap; }
    .wing-title { font-size: 16.5px; font-weight: 900; color: var(--red); margin-top: 6px; line-height: 1.2; }
    .wing-meta { font-size: 11.5px; color: #334155; margin-top: 2px; line-height: 1.3; }

    .lot-bar { margin-top: 7px; }
    .lot-head {
      display: flex; justify-content: space-between; align-items: center; gap: 6px;
      font-size: 11px; font-weight: 800; color: var(--navy); margin-bottom: 4px;
    }
    .wing-strip {
      display: flex; gap: 5px; overflow-x: auto; padding-bottom: 2px;
      -webkit-overflow-scrolling: touch; scrollbar-width: none;
    }
    .wing-strip::-webkit-scrollbar { display: none; }
    .wing-chip {
      flex: 0 0 auto; display: inline-flex; align-items: center; gap: 4px;
      padding: 5px 8px; border-radius: 8px; border: 1.5px solid #cbd5e1;
      background: #f8fafc; color: var(--ink); font-size: 11.5px; font-weight: 800; cursor: pointer;
    }
    .wing-chip.sel { background: #eff6ff; border-color: #2563eb; color: #1e40af; }
    .wing-chip.has-tick { border-color: #16a34a; }
    .wing-chip.sel.has-tick { background: #dcfce7; border-color: #15803d; color: #14532d; }
    .wing-chip.err { background: #fef2f2; border-color: #ef4444; color: #b91c1c; opacity: .75; }

    .stage-sec-head {
      display: flex; justify-content: space-between; align-items: center;
      margin-top: 8px; margin-bottom: 5px;
      font-size: 11px; font-weight: 800; color: var(--navy);
    }
    .stage-grid-compact { display: grid; grid-template-columns: repeat(2, 1fr); gap: 6px; }
    .stage-box {
      height: 46px; border: 1.5px solid var(--line); border-radius: 9px;
      padding: 5px 8px; text-align: left; background: #fff; cursor: pointer;
      display: flex; flex-direction: column; justify-content: space-between;
    }
    .stage-box-top { font-size: 12px; font-weight: 800; color: var(--ink); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .stage-box-sub { font-size: 10.5px; font-weight: 800; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .stage-box.done-all { background: #dcfce7; border-color: #16a34a; }
    .stage-box.done-all .stage-box-top { color: #14532d; }
    .stage-box.done-all .stage-box-sub { color: #15803d; }
    .stage-box.sel { background: #dbeafe; border-color: #2563eb; box-shadow: inset 0 0 0 1px #2563eb; }
    .stage-box.sel .stage-box-top { color: #1e3a8a; }
    .stage-box.sel .stage-box-sub { color: #1d4ed8; }
    .stage-box.locked { opacity: .48; cursor: not-allowed; background: #f8fafc; }

    .wh-mini-strip {
      display: flex; align-items: center; justify-content: space-between; gap: 6px;
      margin-top: 7px; padding: 5px 8px; border-radius: 8px;
      background: #f8fafc; border: 1px dashed var(--line); font-size: 11px;
    }
    .action-bar-compact {
      display: grid; grid-template-columns: 1.75fr 1fr; gap: 7px; margin-top: 8px;
    }
    .action-bar-compact .btn { min-height: 44px; padding: 8px 10px; font-size: 13px; border-radius: 10px; }

    .cam-box {
      position: relative; background: #020617; border-radius: 12px; overflow: hidden;
      min-height: 220px; display: flex; align-items: center; justify-content: center;
    }
    .cam-box.square { aspect-ratio: 1 / 1; max-height: 310px; width: 100%; }
    video { width: 100%; height: 100%; object-fit: cover; display: block; }
    .scan-frame {
      position: absolute; width: 64%; height: 64%;
      border: 2.5px solid #22c55e; border-radius: 14px;
      box-shadow: 0 0 0 9999px rgba(2, 6, 23, .44); pointer-events: none;
    }

    .bottom-nav {
      position: fixed; bottom: 0; left: 0; right: 0; z-index: 25;
      height: 52px; background: #fff; border-top: 1px solid var(--line);
      display: grid; grid-template-columns: repeat(3, 1fr);
      padding-bottom: env(safe-area-inset-bottom, 0px);
    }
    .nav-btn {
      border: none; background: transparent; padding: 4px;
      font-size: 11px; font-weight: 700; color: var(--muted);
      cursor: pointer; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 1px;
    }
    .nav-btn.active { color: var(--red); }

    .toast {
      position: fixed; top: 50px; left: 50%; transform: translateX(-50%); z-index: 80;
      padding: 8px 14px; border-radius: 10px; font-weight: 800; font-size: 12.5px;
      color: #fff; box-shadow: 0 8px 20px rgba(0, 0, 0, .24);
      max-width: 92vw; text-align: center; pointer-events: none;
    }
    .toast.ok { background: #15803d; }
    .toast.err { background: #b91c1c; }

    .modal-bg {
      position: fixed; inset: 0; background: rgba(15, 23, 42, .82); z-index: 60;
      display: flex; align-items: center; justify-content: center; padding: 12px;
    }
    .modal-card {
      background: #fff; border-radius: 14px; max-width: 440px; width: 100%;
      padding: 13px; max-height: 92vh; overflow: auto;
    }
    .scanner-card {
      background: #0f172a; color: #fff; border: 1.5px solid #334155;
      border-radius: 16px; max-width: 430px; width: 100%; padding: 12px;
    }
    .cat-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; margin-bottom: 10px; }
    .cat-btn {
      padding: 8px; border: 1.5px solid var(--line); border-radius: 8px;
      background: #fff; font-weight: 700; font-size: 12px; cursor: pointer;
    }
    .cat-btn.active { border-color: var(--red); background: #fef2f2; color: var(--red); }
    .wh-row {
      display: flex; justify-content: space-between; align-items: center;
      padding: 7px 9px; border: 1px solid #e2e8f0; border-radius: 8px; margin-bottom: 5px;
    }
    .wh-row.scanned { border-color: #16a34a; background: #f0fdf4; }
    .wh-row.err { border-color: #ef4444; background: #fef2f2; }
    .callout {
      border-radius: 10px; border: 1.5px solid #bfdbfe; background: #eff6ff; padding: 9px 10px;
    }
    .callout-title { font-size: 11px; font-weight: 800; color: #1e40af; }
    .issue-alert {
      margin-top: 7px; padding: 7px 9px; border-radius: 9px;
      background: #fef2f2; border: 1.5px solid #ef4444; font-size: 11.5px;
    }
${PINNED_TOP_NAV_CSS}
  </style>
</head>
<body>
${renderPinnedTopNav('qr')}
  <div class="topbar">
    <div class="brand">
      <strong>CHIN HUEI QR</strong>
      <small id="actorSubtitle">Chưa đăng nhập</small>
    </div>
    <div class="top-actions">
      <button id="topScanBtn" class="btn btn-xs btn-red hidden" type="button">📷 Quét QR</button>
      <button id="logoutBtn" class="btn btn-xs hidden" style="background:#475569;border-color:#64748b;color:#fff;" type="button">Thoát</button>
    </div>
  </div>

  <div id="toastBox" class="toast hidden"></div>

  <!-- LOGIN VIEW -->
  <div id="loginView" class="wrap">
    <div class="card" style="padding:14px;">
      <h2 style="margin:0 0 6px;font-size:17px;color:var(--red);">Đăng Nhập Nhân Sự Xưởng</h2>
      <p style="margin:0 0 10px;color:var(--muted);font-size:12.5px;">Đăng nhập 1 lần để quét QR xác nhận công đoạn hoặc báo lỗi.</p>
      <div id="pendingScanBanner" class="hidden callout" style="margin-bottom:10px;"></div>
      <form id="loginForm">
        <div style="margin-bottom:9px;">
          <label>Gmail / Tài khoản</label>
          <input id="loginId" autocomplete="username" placeholder="vd: tenban@gmail.com" required />
        </div>
        <div style="margin-bottom:12px;">
          <label>Mật khẩu</label>
          <input id="loginPass" type="password" autocomplete="current-password" placeholder="Nhập mật khẩu" required />
        </div>
        <button class="btn btn-red" type="submit">Đăng Nhập &amp; Bắt Đầu</button>
      </form>
      <div id="loginErr" style="color:var(--red);font-weight:700;margin-top:8px;font-size:12.5px;"></div>
      <div style="margin-top:10px;padding-top:8px;border-top:1px solid #e2e8f0;display:flex;justify-content:flex-start;font-size:12px;">
        <a href="/register" style="color:var(--blue);font-weight:700;text-decoration:none;">Chưa có tài khoản? Đăng ký Gmail →</a>
      </div>
    </div>
  </div>

  <!-- APP VIEW -->
  <div id="appView" class="wrap hidden">
    <input id="qrImageInput" type="file" accept="image/*" capture="environment" class="hidden" />

    <!-- TAB 1: COMPACT 1-SCREEN SCAN -->
    <section id="tabScan">
      <div id="emptyScanState" class="card" style="padding:14px 12px;text-align:center;">
        <div style="font-size:13.5px;font-weight:900;color:var(--navy);margin-bottom:8px;">QUÉT TEM CÁNH CỬA NHỰA</div>
        <button id="heroScanBtn" class="btn btn-primary" type="button" style="min-height:52px;font-size:15px;">📷 BẤM QUÉT MÃ QR CÁNH CỬA</button>
        <div style="display:grid;grid-template-columns:1fr auto;gap:6px;margin-top:9px;">
          <input id="manualTokenInput" placeholder="Nhập mã đơn, cánh hoặc mã SP (vd: W1-100-7502200-W06)..." style="font-size:13px;padding:8px 9px;" />
          <button id="lookupBtn" class="btn btn-sm" type="button" style="height:37px;">Tìm</button>
        </div>
        <button id="emptyPhotoBtn" class="btn btn-sm" type="button" style="margin-top:8px;width:100%;">📸 Chọn Ảnh Tem QR Có Sẵn</button>
      </div>

      <div id="unitResultCard" class="card hidden" style="padding:9px 10px;"></div>
    </section>

    <!-- TAB 3: ALERTS & SYNC -->
    <section id="tabAlerts" class="hidden">
      <div class="card">
        <div style="display:flex;justify-content:space-between;align-items:center;gap:8px;">
          <div>
            <strong>Cảnh báo tức thời &amp; Đồng bộ</strong>
            <div style="font-size:11.5px;color:var(--muted);">Tự động đồng bộ mỗi 4 giây với Server &amp; App Desktop</div>
          </div>
          <button id="enableNotifBtn" class="btn btn-sm btn-primary" type="button">🔔 Bật</button>
        </div>
      </div>
      <div class="card">
        <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">
          <strong>Hoạt động mới nhất toàn xưởng</strong>
          <button id="refreshFeedBtn" class="btn btn-sm" type="button">Làm mới</button>
        </div>
        <div id="alertsFeed"><div style="color:var(--muted);font-size:12.5px;">Chưa có sự kiện mới.</div></div>
      </div>
    </section>
  </div>

  <!-- POPUP QR SCANNER MODAL -->
  <div id="qrScannerModal" class="modal-bg hidden">
    <div class="scanner-card">
      <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">
        <strong style="font-size:14px;">📷 QUÉT MÃ QR CÁNH CỬA</strong>
        <button id="closeScannerModalBtn" class="btn btn-xs" style="background:#334155;border-color:#475569;color:#fff;" type="button">✕ Đóng</button>
      </div>
      <div class="cam-box square" id="scanCamBox">
        <video id="scanVideo" playsinline muted class="hidden"></video>
        <div id="scanFrameOverlay" class="scan-frame hidden"></div>
        <div id="scanCamPlaceholder" style="color:#cbd5e1;text-align:center;padding:18px;font-size:12.5px;">
          Đang khởi động camera... Đưa tem QR vào giữa khung xanh.
        </div>
      </div>
      <div style="display:flex;gap:6px;margin-top:8px;">
        <button id="modalPhotoBtn" class="btn btn-sm" style="flex:1;background:#1e293b;border-color:#475569;color:#fff;" type="button">📸 Chọn Ảnh QR</button>
        <button id="torchBtn" class="btn btn-sm hidden" style="background:#1e293b;border-color:#475569;color:#fff;" type="button">🔦 Đèn</button>
      </div>
      <div style="display:grid;grid-template-columns:1fr auto;gap:6px;margin-top:8px;">
        <input id="modalManualInput" placeholder="Hoặc nhập mã nhanh..." style="background:#1e293b;border-color:#475569;color:#fff;font-size:13px;padding:7px 9px;" />
        <button id="modalLookupBtn" class="btn btn-sm btn-primary" type="button">Tìm</button>
      </div>
    </div>
  </div>

  <!-- ISSUE MODAL -->
  <div id="issueModal" class="modal-bg hidden">
    <div class="modal-card">
      <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">
        <strong style="font-size:15px;color:var(--red);">⚠ Báo Lỗi Công Đoạn</strong>
        <button id="closeIssueModalBtn" class="btn btn-sm" type="button">Đóng</button>
      </div>
      <div style="font-size:12.5px;margin-bottom:8px;color:var(--muted);">Cánh cửa: <strong id="issueUnitLabel" style="color:var(--ink);"></strong></div>
      <label>Chọn cánh gặp sự cố</label>
      <select id="issueUnitSelect" style="margin-bottom:9px;"></select>
      <label>Công đoạn xảy ra lỗi</label>
      <select id="issueStageSelect" style="margin-bottom:9px;"></select>
      <label>Loại lỗi</label>
      <div class="cat-grid" id="issueCats">
        <button type="button" class="cat-btn active" data-cat="Trầy xước bề mặt">Trầy xước bề mặt</button>
        <button type="button" class="cat-btn" data-cat="Sai kích thước CNC">Sai kích thước CNC</button>
        <button type="button" class="cat-btn" data-cat="Bong / Rộp Film">Bong / Rộp Film</button>
        <button type="button" class="cat-btn" data-cat="Hở / Lỗi chỉ cạnh">Hở / Lỗi chỉ cạnh</button>
        <button type="button" class="cat-btn" data-cat="Sai vị trí khóa">Sai vị trí khóa</button>
        <button type="button" class="cat-btn" data-cat="Lỗi khác">Lỗi khác</button>
      </div>
      <label>Mức độ xử lý</label>
      <select id="issueSeverity" style="margin-bottom:9px;">
        <option value="rework">Sửa lại tại công đoạn</option>
        <option value="remake_cnc">Hỏng nặng — Cần cắt lại từ CNC</option>
      </select>
      <label>Mô tả chi tiết lỗi</label>
      <textarea id="issueDesc" placeholder="Nhập mô tả vị trí lỗi..." style="margin-bottom:9px;"></textarea>
      <label>Chụp ảnh thực tế (tùy chọn)</label>
      <input id="issuePhotoInput" type="file" accept="image/*" capture="environment" style="padding:7px;margin-bottom:8px;" />
      <img id="issuePhotoPreview" class="hidden" style="max-width:100%;max-height:160px;border-radius:8px;margin-bottom:8px;border:1px solid var(--line);" />
      <button id="submitIssueBtn" class="btn btn-red" type="button">Gửi Báo Lỗi &amp; Khóa Cánh Này</button>
    </div>
  </div>

  <nav id="bottomNav" class="bottom-nav hidden">
    <button class="nav-btn active" data-tab="Scan">📷<span>Quét QR</span></button>
    <button class="nav-btn" data-tab="Alerts">🔔<span>Cảnh báo</span></button>
  </nav>

  <script src="/m/jsqr.js"></script>
  <script>
    (function () {
      var SESSION_KEY = 'chinhuei_account_session_v1';
      var HWID_KEY = 'chinhuei_web_hwid_v1';
      var PREFILL_TOKEN = ${JSON.stringify('__PREFILL_TOKEN__')};
      var NL = String.fromCharCode(10);
      var INITIAL_SCAN_QUERY = (function () {
        try {
          var sp = new URLSearchParams(window.location.search || '');
          var q = (sp.get('q') || '').trim();
          if (q) return q;
          var ord = (sp.get('ord') || '').trim();
          if (ord) {
            var wing = (sp.get('wing') || '').trim();
            var door = (sp.get('door') || '').trim();
            return ord + (wing ? ('|' + wing) : '') + (door ? ('|' + door) : '');
          }
        } catch (e) {}
        return (PREFILL_TOKEN && PREFILL_TOKEN !== '__PREFILL_TOKEN__') ? PREFILL_TOKEN : '';
      })();

      var CNC_STAGES = ['panel_cut','edge_banding','lock_drilling','cnc_cut','film_lamination','packing'];
      var FLAT_STAGES = ['panel_cut','edge_banding','lock_drilling','packing'];
      var WORKSHOP_STAGES = CNC_STAGES;
      function pipelineForUnit(u) {
        return (u && u.door_type === 'flat') ? FLAT_STAGES : CNC_STAGES;
      }
      function stageShortName(sc, doorType, idx) {
        var prefix = (idx !== undefined && idx >= 0) ? ((idx + 1) + '. ') : '';
        if (sc === 'lock_drilling') {
          if (doorType === 'flat') return prefix + 'Đục khóa';
          if (doorType === 'cnc') return prefix + 'Khoan khóa';
          return prefix + 'Khoan / Đục khóa';
        }
        var map = {
          panel_cut: 'Cắt tấm',
          edge_banding: 'Dán cạnh',
          cnc_cut: 'Chạy CNC',
          film_lamination: 'Hút da',
          packing: 'Đóng hộp TP'
        };
        return prefix + (map[sc] || sc);
      }
      var STAGE_LABELS = {
        sale_confirm: 'Nhận đơn',
        tech_prepare: 'Triển khai bản vẽ',
        panel_cut: 'Cắt tấm',
        edge_banding: 'Dán cạnh',
        lock_drilling: 'Khoan / Đục khóa',
        cnc_cut: 'Chạy CNC',
        film_lamination: 'Hút da',
        packing: 'Đóng hộp thành phẩm',
        done: 'Hoàn thành đóng hộp'
      };

      function el(id) { return document.getElementById(id); }
      function esc(s) { return String(s || '').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/"/g,'&quot;'); }
      function getHwid() {
        var h = localStorage.getItem(HWID_KEY);
        if (!h) {
          h = 'web_' + Math.random().toString(36).slice(2) + Date.now().toString(36);
          localStorage.setItem(HWID_KEY, h);
        }
        return h;
      }
      function loadSession() {
        try { return JSON.parse(localStorage.getItem(SESSION_KEY) || 'null'); } catch (e) { return null; }
      }
      function saveSession(s) { localStorage.setItem(SESSION_KEY, JSON.stringify(s)); }

      // Pre-unlocked shared AudioContext so iOS Safari allows "TIT" sound from async camera scan callback
      var sharedAudioCtx = null;
      function unlockAudio() {
        try {
          var AudioCtor = window.AudioContext || window.webkitAudioContext;
          if (!AudioCtor) return;
          if (!sharedAudioCtx) sharedAudioCtx = new AudioCtor();
          if (sharedAudioCtx.state === 'suspended') {
            sharedAudioCtx.resume().catch(function () {});
          }
        } catch (e) {}
      }
      document.addEventListener('touchstart', unlockAudio, { passive: true });
      document.addEventListener('click', unlockAudio, { passive: true });

      function playTone(freq, delaySec, durSec, waveType, peakGain) {
        if (!sharedAudioCtx) return;
        var t0 = sharedAudioCtx.currentTime + (delaySec || 0);
        var osc = sharedAudioCtx.createOscillator();
        var gain = sharedAudioCtx.createGain();
        osc.type = waveType || 'sine';
        osc.frequency.setValueAtTime(freq, t0);
        gain.gain.setValueAtTime(0.001, t0);
        gain.gain.exponentialRampToValueAtTime(peakGain || 0.22, t0 + 0.012);
        gain.gain.exponentialRampToValueAtTime(0.001, t0 + durSec);
        osc.connect(gain);
        gain.connect(sharedAudioCtx.destination);
        osc.start(t0);
        osc.stop(t0 + durSec + 0.015);
      }

      function playBeep(kind) {
        unlockAudio();
        try {
          if (sharedAudioCtx) {
            if (kind === 'scan') {
              playTone(1380, 0, 0.135, 'sine', 0.24);
            } else if (kind === 'confirm') {
              playTone(1180, 0, 0.085, 'sine', 0.20);
              playTone(1560, 0.125, 0.12, 'sine', 0.22);
            } else if (kind === 'error') {
              playTone(230, 0, 0.28, 'sawtooth', 0.18);
            }
          }
        } catch (e) {}
        if (navigator.vibrate) {
          if (kind === 'scan') navigator.vibrate(80);
          else if (kind === 'confirm') navigator.vibrate([60, 45, 90]);
          else if (kind === 'error') navigator.vibrate([180, 60, 180]);
        }
      }

      var toastTimer = null;
      function toast(msg, isErr) {
        var box = el('toastBox');
        box.textContent = msg;
        box.className = 'toast ' + (isErr ? 'err' : 'ok');
        clearTimeout(toastTimer);
        toastTimer = setTimeout(function () { box.classList.add('hidden'); }, 3000);
      }

      var state = {
        session: loadSession(),
        actor: null,
        currentScan: null,
        selectedUnitTokens: new Set(),
        selectedStages: new Set(),
        issueCat: 'Trầy xước bề mặt',
        issuePhotoB64: '',
        issuePhotoMime: 'image/jpeg',
        deltaSeq: 0,
        deltaInitialized: false,
        deltaInFlight: false,
        pollTimer: null,
        camStream: null,
        camMode: null,
        camTimer: null,
        torchOn: false,
        lastScannedVal: '',
        lastScannedAt: 0
      };

      async function api(path, opts) {
        opts = opts || {};
        var headers = { 'Content-Type': 'application/json' };
        if (state.session) {
          headers['X-Account-Id'] = state.session.account_id;
          headers['X-Account-Hwid'] = state.session.machine_hwid || getHwid();
          headers['X-Account-Proof'] = state.session.proof;
        }
        var res = await fetch(path, {
          method: opts.method || 'GET',
          headers: headers,
          body: opts.body ? JSON.stringify(opts.body) : undefined
        });
        var data = await res.json();
        if (!res.ok || data.ok === false) {
          var err = new Error(data.error || ('HTTP ' + res.status));
          err.payload = data;
          err.status = res.status;
          throw err;
        }
        return data;
      }

      function normalizeScanInput(raw) {
        var s = String(raw || '').trim();
        if (!s) return '';
        if (s.indexOf('ord=') !== -1) {
          try {
            var fakeUrl = s.indexOf('http') === 0
              ? s
              : (s.charAt(0) === '/'
                  ? ('https://x' + s)
                  : (s.charAt(0) === '?' ? ('https://x/' + s) : ('https://x/?' + s)));
            var u = new URL(fakeUrl);
            var ord = (u.searchParams.get('ord') || '').trim();
            var wing = (u.searchParams.get('wing') || '').trim();
            var door = (u.searchParams.get('door') || '').trim();
            if (ord) return ord + (wing ? ('|' + wing) : '') + (door ? ('|' + door) : '');
          } catch (e) {}
        }
        var slashIdx = s.indexOf('/s/');
        if (slashIdx !== -1) {
          var tail = s.slice(slashIdx + 3).split('?')[0].trim();
          try { tail = decodeURIComponent(tail); } catch (e) {}
          s = tail;
        }
        if (s.indexOf('|') !== -1) {
          var parts = s.split('|');
          if (parts.length >= 2) {
            var res = parts[0].trim() + (parts[1].trim() ? ('|' + parts[1].trim()) : '');
            if (parts.length >= 3 && parts[2].trim()) res += '|' + parts[2].trim();
            return res;
          }
        }
        return s;
      }

      function extractToken(raw) {
        return normalizeScanInput(raw);
      }

      function stopCamera() {
        clearInterval(state.camTimer);
        state.camTimer = null;
        if (state.camStream) {
          state.camStream.getTracks().forEach(function (t) { t.stop(); });
          state.camStream = null;
        }
        state.camMode = null;
        state.torchOn = false;
        el('scanVideo').classList.add('hidden');
        el('scanFrameOverlay').classList.add('hidden');
        el('scanCamPlaceholder').classList.remove('hidden');
        el('torchBtn').classList.add('hidden');
      }

      function closeScannerModal() {
        stopCamera();
        el('qrScannerModal').classList.add('hidden');
      }

      function openScannerModal() {
        unlockAudio();
        el('qrScannerModal').classList.remove('hidden');
        el('modalManualInput').value = '';
        startCamera('scan');
      }
      window.__openScanner = openScannerModal;

      async function startCamera(mode) {
        stopCamera();
        unlockAudio();
        if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
          el('scanCamPlaceholder').textContent = 'Thiết bị không hỗ trợ camera web — bấm Chọn Ảnh QR hoặc nhập mã bên dưới.';
          return;
        }
        try {
          var stream = await navigator.mediaDevices.getUserMedia({
            video: { facingMode: { ideal: 'environment' }, width: { ideal: 1280 }, height: { ideal: 720 } }
          });
          state.camStream = stream;
          state.camMode = mode;
          var videoEl = el('scanVideo');
          videoEl.srcObject = stream;
          await videoEl.play();
          el('scanVideo').classList.remove('hidden');
          el('scanFrameOverlay').classList.remove('hidden');
          el('scanCamPlaceholder').classList.add('hidden');
          var track = stream.getVideoTracks()[0];
          if (track && track.getCapabilities && track.getCapabilities().torch) {
            el('torchBtn').classList.remove('hidden');
          }

          var handleDecodedQr = async function (rawQrText) {
            var val = extractToken(rawQrText);
            var now = Date.now();
            if (val && (val !== state.lastScannedVal || now - state.lastScannedAt > 1800)) {
              state.lastScannedVal = val;
              state.lastScannedAt = now;
              closeScannerModal();
              playBeep('scan');
              el('manualTokenInput').value = val;
              await lookupUnit(val, { silent: true });
            }
          };

          if ('BarcodeDetector' in window) {
            var detector = new window.BarcodeDetector({ formats: ['qr_code'] });
            state.camTimer = setInterval(async function () {
              if (!state.camStream || videoEl.readyState < 2) return;
              try {
                var codes = await detector.detect(videoEl);
                if (codes && codes.length > 0 && codes[0].rawValue) {
                  await handleDecodedQr(codes[0].rawValue);
                }
              } catch (e) {}
            }, 200);
          } else if (typeof window.jsQR === 'function') {
            var scanCv = document.createElement('canvas');
            var scanCtx = scanCv.getContext('2d', { willReadFrequently: true });
            state.camTimer = setInterval(async function () {
              if (!state.camStream || videoEl.readyState < 2 || !videoEl.videoWidth) return;
              try {
                var maxDim = 420;
                var scale = Math.min(1, maxDim / Math.max(videoEl.videoWidth, videoEl.videoHeight));
                var cw = Math.max(120, Math.round(videoEl.videoWidth * scale));
                var ch = Math.max(120, Math.round(videoEl.videoHeight * scale));
                if (scanCv.width !== cw || scanCv.height !== ch) {
                  scanCv.width = cw;
                  scanCv.height = ch;
                }
                scanCtx.drawImage(videoEl, 0, 0, cw, ch);
                var imgData = scanCtx.getImageData(0, 0, cw, ch);
                var qrRes = window.jsQR(imgData.data, cw, ch, { inversionAttempts: 'attemptBoth' });
                if (qrRes && qrRes.data) {
                  await handleDecodedQr(qrRes.data);
                }
              } catch (e) {}
            }, 200);
          } else {
            toast('Thiết bị không hỗ trợ quét trực tiếp — hãy bấm Chọn Ảnh QR.', false);
          }
        } catch (err) {
          toast('Không mở được camera: ' + err.message, true);
        }
      }

      async function lookupUnit(raw, opts) {
        opts = opts || {};
        var tok = extractToken(raw);
        if (!tok) return;
        try {
          var data = await api('/api/v1/workflow/scan?q=' + encodeURIComponent(tok));
          if (data.latest_seq !== undefined) {
            state.deltaSeq = Math.max(state.deltaSeq, Number(data.latest_seq || 0));
          }
          var prevOrderId = state.currentScan && state.currentScan.order ? state.currentScan.order.id : null;
          var nextOrderId = data.order ? data.order.id : null;
          var sameOrder = prevOrderId && nextOrderId && prevOrderId === nextOrderId;

          state.currentScan = data;
          var orderUnits = (data.order_units && data.order_units.length) ? data.order_units : (data.unit ? [data.unit] : []);
          var isMgr = !!(data.actor_is_manager || (state.actor && state.actor.is_manager));
          var allowed = data.actor_allowed_stages || [];
          var nextSt = data.unit ? data.unit.next_expected_stage : '';
          if (!sameOrder) {
            state.selectedUnitTokens = new Set();
            state.selectedStages = new Set();
            if (WORKSHOP_STAGES.indexOf(nextSt) !== -1 && (isMgr || allowed.indexOf(nextSt) !== -1)) {
              state.selectedStages.add(nextSt);
            }
          } else if (opts.afterConfirm) {
            var activeSelUnits = orderUnits.filter(function (x) {
              return x.unit_status !== 'issue_open' && state.selectedUnitTokens.has(x.qr_token);
            });
            Array.from(state.selectedStages).forEach(function (sc) {
              var allDone = activeSelUnits.length > 0 && activeSelUnits.every(function (x) {
                return (x.completed_stages || []).indexOf(sc) !== -1;
              });
              if (allDone) state.selectedStages.delete(sc);
            });
            if (state.selectedStages.size === 0 && WORKSHOP_STAGES.indexOf(nextSt) !== -1 && (isMgr || allowed.indexOf(nextSt) !== -1)) {
              state.selectedStages.add(nextSt);
            }
          }
          if (data.unit && data.unit.unit_status !== 'issue_open' && !sameOrder) {
            state.selectedUnitTokens.add(data.unit.qr_token);
          } else if (data.unit && data.unit.unit_status !== 'issue_open' && state.selectedUnitTokens.size === 0) {
            state.selectedUnitTokens.add(data.unit.qr_token);
          }
          if (!opts.silent) {
            playBeep('scan');
          }
          el('emptyScanState').classList.add('hidden');
          renderScanCard(data);
          if (!opts.silent) {
            toast('✓ ' + (data.order ? data.order.order_code : '') + ' · ' + (data.unit ? data.unit.unit_code : ''));
          }
        } catch (err) {
          playBeep('error');
          toast(err.message, true);
          el('emptyScanState').classList.add('hidden');
          var card = el('unitResultCard');
          if (card) {
            card.classList.remove('hidden');
            card.innerHTML =
              '<div style="background:#fef2f2;border:2px solid #ef4444;border-radius:10px;padding:11px;">' +
                '<div style="font-weight:800;color:#b91c1c;">⚠ KHÔNG ĐỌC ĐƯỢC MÃ QR</div>' +
                '<div style="font-size:12.5px;margin-top:4px;color:#0f172a;">' + esc(err.message) + '</div>' +
                '<div style="font-size:11.5px;color:#64748b;margin-top:3px;word-break:break-all;">Mã: ' + esc(tok) + '</div>' +
                '<div style="display:grid;grid-template-columns:1fr 1fr;gap:7px;margin-top:9px;">' +
                  '<button type="button" class="btn btn-primary btn-sm" onclick="window.__openScanner()">📷 Quét lại</button>' +
                  '<button type="button" class="btn btn-sm" onclick="window.__retryScan()">↻ Thử lại</button>' +
                '</div>' +
              '</div>';
          }
        }
      }

      window.__retryScan = function () {
        lookupUnit(el('manualTokenInput').value || INITIAL_SCAN_QUERY, { silent: false });
      };

      window.__toggleUnit = function (token) {
        var d = state.currentScan;
        if (!d) return;
        var units = d.order_units || [d.unit];
        var found = units.find(function (x) { return x.qr_token === token; });
        if (!found || found.unit_status === 'issue_open') return;
        if (state.selectedUnitTokens.has(token)) state.selectedUnitTokens.delete(token);
        else state.selectedUnitTokens.add(token);
        renderScanCard(d);
      };

      window.__selectAllUnits = function () {
        var d = state.currentScan;
        if (!d) return;
        var units = d.order_units || [d.unit];
        state.selectedUnitTokens = new Set();
        units.forEach(function (x) {
          if (x.unit_status !== 'issue_open') state.selectedUnitTokens.add(x.qr_token);
        });
        renderScanCard(d);
      };

      window.__selectOnlyScanned = function () {
        var d = state.currentScan;
        if (!d || !d.unit) return;
        state.selectedUnitTokens = new Set();
        if (d.unit.unit_status !== 'issue_open') state.selectedUnitTokens.add(d.unit.qr_token);
        renderScanCard(d);
      };

      window.__toggleStage = function (stageCode) {
        var d = state.currentScan;
        if (!d) return;
        var allowed = d.actor_allowed_stages || [];
        var isMgr = !!(d.actor_is_manager || (state.actor && state.actor.is_manager));
        if (!isMgr && allowed.indexOf(stageCode) === -1) return;
        if (state.selectedStages.has(stageCode)) state.selectedStages.delete(stageCode);
        else state.selectedStages.add(stageCode);
        renderScanCard(d);
      };

      window.__goWarehouseWithUnit = async function (mode) {
        var d = state.currentScan;
        if (!d || !d.unit) return;
        closeScannerModal();
        state.whMode = mode === 'out' ? 'out' : 'in';
        el('whModeIn').className = state.whMode === 'in' ? 'btn btn-primary' : 'btn';
        el('whModeOut').className = state.whMode === 'out' ? 'btn btn-primary' : 'btn';
        document.querySelectorAll('.nav-btn').forEach(function (b) {
          b.classList.toggle('active', b.getAttribute('data-tab') === 'Warehouse');
        });
        ['Scan', 'Warehouse', 'Alerts'].forEach(function (t) {
          el('tab' + t).classList.toggle('hidden', t !== 'Warehouse');
        });
        await loadWarehouseOrders();
        el('whOrderSelect').value = String(d.unit.order_id);
        await loadWarehouseOrderTracking(d.unit.order_id);
        if (d.unit.unit_status !== 'issue_open') {
          state.whScannedTokens.add(d.unit.qr_token);
          renderWarehouseChecklist();
        }
      };

      function shortWingBadge(code) {
        var s = String(code || '');
        var idx = s.indexOf('-');
        return idx !== -1 ? s.slice(idx + 1) : s;
      }

      function renderScanCard(data) {
        var u = data.unit;
        var o = data.order || {};
        var orderUnits = (data.order_units && data.order_units.length) ? data.order_units : [u];
        var allowed = data.actor_allowed_stages || [];
        var isMgr = !!(data.actor_is_manager || (state.actor && state.actor.is_manager));
        var canResolve = !!(data.can_resolve_issue || (state.actor && state.actor.can_resolve_issue));

        var dlCls = o.deadline_state === 'overdue' ? 'pill-red' : (o.deadline_state === 'soon' ? 'pill-warn' : 'pill-good');

        var selectedUnits = orderUnits.filter(function (x) {
          return x.unit_status !== 'issue_open' && state.selectedUnitTokens.has(x.qr_token);
        });
        if (selectedUnits.length === 0 && u.unit_status !== 'issue_open' && state.selectedUnitTokens.size === 0) {
          state.selectedUnitTokens.add(u.qr_token);
          selectedUnits = [u];
        }

        // Row 3: horizontal wing strip when order has multiple wings
        var lotHtml = '';
        if (orderUnits.length > 1) {
          var chips = orderUnits.map(function (item) {
            var isErr = item.unit_status === 'issue_open';
            var isSel = state.selectedUnitTokens.has(item.qr_token);
            var doneArr = item.completed_stages || [];
            var itemPipe = pipelineForUnit(item);
            var wsDoneCount = itemPipe.filter(function (sc) { return doneArr.indexOf(sc) !== -1; }).length;
            var cls = 'wing-chip' + (isErr ? ' err' : (isSel ? ' sel' : '')) + (wsDoneCount > 0 ? ' has-tick' : '');
            var prefix = isErr ? '⚠' : (isSel ? '☑' : '☐');
            var tickMark = isErr ? '' : (' ' + (item.door_type === 'flat' ? 'Phẳng ' : 'CNC ') + wsDoneCount + '/' + itemPipe.length);
            return '<button type="button" class="' + cls + '" data-unit-tok="' + esc(item.qr_token) + '">' +
              prefix + ' ' + esc(shortWingBadge(item.unit_code)) + '<span style="font-size:10px;opacity:.85;">' + tickMark + '</span></button>';
          }).join('');
          lotHtml =
            '<div class="lot-bar">' +
              '<div class="lot-head">' +
                '<span>Lô ' + orderUnits.length + ' cánh · Đã chọn ' + selectedUnits.length + '</span>' +
                '<div style="display:flex;gap:4px;">' +
                  '<button type="button" class="btn btn-xs btn-primary" onclick="window.__selectAllUnits()">☑ Cả lô</button>' +
                  '<button type="button" class="btn btn-xs" onclick="window.__selectOnlyScanned()">Chỉ cánh này</button>' +
                '</div>' +
              '</div>' +
              '<div class="wing-strip">' + chips + '</div>' +
            '</div>';
        }

        // Open issue alert
        var issueHtml = '';
        if (data.open_issue) {
          var iss = data.open_issue;
          issueHtml =
            '<div class="issue-alert">' +
              '<div style="font-weight:900;color:#b91c1c;">⚠ ĐANG LỖI (' + esc(stageShortName(iss.stage_code, u.door_type, -1)) + '): ' + esc(iss.category) + '</div>' +
              (iss.description ? '<div style="color:#0f172a;margin-top:2px;">' + esc(iss.description) + '</div>' : '') +
              (canResolve
                ? '<div style="display:grid;grid-template-columns:1fr 1fr;gap:6px;margin-top:6px;">' +
                    '<button type="button" class="btn btn-good btn-xs" onclick="window.__resolveIssue(' + iss.id + ',&quot;rework_same_step&quot;)">✓ Đã sửa xong</button>' +
                    '<button type="button" class="btn btn-warn btn-xs" onclick="window.__resolveIssue(' + iss.id + ',&quot;return_to_stage&quot;)">↩ Trả Cắt tấm</button>' +
                  '</div>'
                : '') +
            '</div>';
        }

        var refUnits = selectedUnits.length > 0 ? selectedUnits : [u];
        var anyCnc = refUnits.some(function (x) { return x.door_type !== 'flat'; });
        var anyFlat = refUnits.some(function (x) { return x.door_type === 'flat'; });
        var visibleStages = anyCnc ? CNC_STAGES : FLAT_STAGES;
        var labelDoorMode = (anyCnc && anyFlat) ? 'mixed' : (anyCnc ? 'cnc' : 'flat');

        var uPipe = pipelineForUnit(u);
        var doneStageCountForScanned = uPipe.filter(function (sc) { return (u.completed_stages || []).indexOf(sc) !== -1; }).length;
        var stagesHtml = visibleStages.map(function (sc, idx) {
          var applicableSel = refUnits.filter(function (x) { return pipelineForUnit(x).indexOf(sc) !== -1; });
          var canAct = applicableSel.length > 0 && (isMgr || allowed.indexOf(sc) !== -1);
          var doneOnSelected = applicableSel.filter(function (x) { return (x.completed_stages || []).indexOf(sc) !== -1; }).length;
          var allDoneOnSel = applicableSel.length > 0 && doneOnSelected === applicableSel.length;
          var isSel = state.selectedStages.has(sc);

          var boxCls = 'stage-box';
          var subTxt = '○ Chờ làm';
          if (isSel) {
            boxCls += ' sel';
            subTxt = allDoneOnSel ? '✓ Đã làm (Chọn lại)' : '☑ Chọn xác nhận';
          } else if (allDoneOnSel) {
            boxCls += ' done-all';
            subTxt = '✓ Đã làm';
          } else if (doneOnSelected > 0) {
            boxCls += ' done-all';
            subTxt = '✓ Xong ' + doneOnSelected + '/' + applicableSel.length + ' cánh';
          } else if (!canAct) {
            boxCls += ' locked';
            subTxt = '🔒 Khóa quyền';
          }

          return '<button type="button" class="' + boxCls + '" ' +
            (canAct ? ('data-stage-code="' + sc + '"') : 'disabled') + '>' +
            '<div class="stage-box-top">' + esc(stageShortName(sc, labelDoorMode, idx)) + '</div>' +
            '<div class="stage-box-sub">' + esc(subTxt) + '</div>' +
          '</button>';
        }).join('');

        var selStagesArr = visibleStages.filter(function (sc) { return state.selectedStages.has(sc); });
        var confirmDisabled = selectedUnits.length === 0 || selStagesArr.length === 0;
        var confirmLabel = confirmDisabled
          ? 'Chọn công đoạn'
          : ('✓ XÁC NHẬN (' + selectedUnits.length + 'c · ' + selStagesArr.length + 'b)');
        var confirmBtnHtml = '<button type="button" class="btn ' + (confirmDisabled ? '' : 'btn-good') + '" ' +
          (confirmDisabled ? 'disabled style="opacity:0.55;cursor:not-allowed;"' : '') +
          ' onclick="window.__submitBatchConfirm(false)">' + esc(confirmLabel) + '</button>';

        var doorTypePill = u.door_type === 'flat'
          ? '<span class="pill" style="background:#eef2ff;color:#1e3a8a;">▭ Cửa phẳng (6 bước)</span>'
          : '<span class="pill" style="background:#fff1f2;color:#b91c1c;">⚙ Cửa chạy CNC (8 bước)</span>';

        var card = el('unitResultCard');
        card.classList.remove('hidden');
        card.innerHTML =
          '<div class="scan-head-row">' +
            '<div class="scan-head-left">' +
              '<span class="pill pill-good">✓ Đã quét</span>' +
              '<span class="ord-code">#' + esc(o.order_code || u.order_id) + '</span>' +
              doorTypePill +
            '</div>' +
            '<div style="display:flex;align-items:center;gap:4px;">' +
              '<span class="pill ' + dlCls + '">' + esc(o.deadline_label || '') + '</span>' +
              '<button type="button" class="btn btn-xs btn-primary" onclick="window.__openScanner()">📷 Quét khác</button>' +
            '</div>' +
          '</div>' +
          '<div class="wing-title">' + esc(u.unit_code) + ' · ' + esc(u.door_code) + '</div>' +
          '<div class="wing-meta">' +
            Math.round(u.leaf_w) + '×' + Math.round(u.leaf_h) + 'mm · Ô chờ: ' + (u.opening_w > 0 ? (Math.round(u.opening_w) + '×' + Math.round(u.opening_h)) : '—') +
            ' · ' + esc(u.frame_type || '—') + ' · Màu: <strong>' + esc(u.color_code || '—') + '</strong>' +
            ' · Mở: ' + esc(u.open_dir || '—') + ' · Khóa: ' + esc(u.lock_type || '—') +
            ' · KH: ' + esc(o.customer_name || '') +
          '</div>' +
          lotHtml +
          issueHtml +
          '<div class="stage-sec-head">' +
            '<span>CHỌN CÔNG ĐOẠN (TICK XANH = ĐÃ LÀM)</span>' +
            '<span style="color:#15803d;">' + doneStageCountForScanned + '/' + uPipe.length + ' bước xưởng</span>' +
          '</div>' +
          '<div class="stage-grid-compact">' + stagesHtml + '</div>' +
          '<div class="action-bar-compact">' +
            confirmBtnHtml +
            '<button type="button" class="btn btn-warn" onclick="window.__openIssueModal()">⚠ BÁO LỖI</button>' +
          '</div>';

        card.querySelectorAll('[data-unit-tok]').forEach(function (btn) {
          btn.addEventListener('click', function () {
            window.__toggleUnit(btn.getAttribute('data-unit-tok'));
          });
        });
        card.querySelectorAll('[data-stage-code]').forEach(function (btn) {
          btn.addEventListener('click', function () {
            window.__toggleStage(btn.getAttribute('data-stage-code'));
          });
        });
      }

      window.__submitBatchConfirm = async function (forceSkip) {
        var d = state.currentScan;
        if (!d || !d.order) return;
        unlockAudio();
        var unitTokens = Array.from(state.selectedUnitTokens);
        var stageCodes = WORKSHOP_STAGES.filter(function (sc) { return state.selectedStages.has(sc); });
        if (unitTokens.length === 0 || stageCodes.length === 0) {
          toast('Vui lòng chọn ít nhất 1 cánh và 1 công đoạn.', true);
          return;
        }
        try {
          var res = await api('/api/v1/workflow/orders/' + d.order.id + '/batch-confirm', {
            method: 'POST',
            body: {
              unit_tokens: unitTokens,
              stage_codes: stageCodes,
              force_skip: !!forceSkip,
              client_event_id: 'mob_' + Date.now() + '_' + Math.random().toString(36).slice(2, 7)
            }
          });
          if (res.latest_seq !== undefined) {
            state.deltaSeq = Math.max(state.deltaSeq, Number(res.latest_seq || 0));
          }
          playBeep('confirm');
          toast(res.already_done
            ? (res.message || 'Các bước đã chọn đều đã xác nhận trước đó.')
            : ('✓ Đã tick xong ' + res.applied_units + ' cánh (' + res.applied_events + ' bước)!'));
          await lookupUnit(d.unit.qr_token, { silent: true, afterConfirm: true });
        } catch (err) {
          if (err.payload && err.payload.needs_force_skip) {
            if (confirm(err.message)) {
              await window.__submitBatchConfirm(true);
            }
            return;
          }
          playBeep('error');
          toast(err.message, true);
        }
      };

      window.__resolveIssue = async function (issueId, action) {
        var note = prompt('Ghi chú xử lý lỗi (tùy chọn):', '') || '';
        try {
          var res = await api('/api/v1/workflow/issues/' + issueId + '/resolve', {
            method: 'POST',
            body: { action: action, target_stage: 'panel_cut', note: note }
          });
          if (res.latest_seq !== undefined) {
            state.deltaSeq = Math.max(state.deltaSeq, Number(res.latest_seq || 0));
          }
          playBeep('confirm');
          toast('✓ Đã xử lý & mở khóa cánh cửa!');
          if (state.currentScan) await lookupUnit(state.currentScan.unit.qr_token, { silent: true });
        } catch (err) {
          playBeep('error');
          toast(err.message, true);
        }
      };

      window.__openIssueModal = function (targetToken) {
        if (!state.currentScan) return;
        var units = state.currentScan.order_units && state.currentScan.order_units.length ? state.currentScan.order_units : [state.currentScan.unit];
        var chosenTok = targetToken || state.currentScan.unit.qr_token;
        var u = units.find(function (x) { return x.qr_token === chosenTok; }) || state.currentScan.unit;
        el('issueUnitLabel').textContent = u.unit_code + ' (' + u.door_code + ')';
        var uSel = el('issueUnitSelect');
        uSel.innerHTML = units.map(function (item) {
          return '<option value="' + esc(item.qr_token) + '"' + (item.qr_token === u.qr_token ? ' selected' : '') + '>' + esc(item.unit_code) + ' · ' + esc(item.door_code) + '</option>';
        }).join('');
        var sel = el('issueStageSelect');
        var pipe = pipelineForUnit(u);
        var cur = u.current_stage === 'done' ? 'packing' : u.current_stage;
        sel.innerHTML = pipe.map(function (sc) {
          return '<option value="' + sc + '"' + (sc === cur ? ' selected' : '') + '>' + esc(stageShortName(sc, u.door_type, -1)) + '</option>';
        }).join('');
        el('issueDesc').value = '';
        state.issuePhotoB64 = '';
        el('issuePhotoPreview').classList.add('hidden');
        el('issueModal').classList.remove('hidden');
      };

      async function loadWarehouseOrders() {
        try {
          var dash = await api('/api/v1/workflow/dashboard');
          state.whOrders = (dash.orders || []).filter(function (o) { return o.status !== 'cancelled' && Number(o.total_units || 0) > 0; });
          var sel = el('whOrderSelect');
          var prevVal = sel.value;
          sel.innerHTML = '<option value="">-- Chọn đơn hàng hoặc quét QR bất kỳ --</option>' +
            state.whOrders.map(function (o) {
              return '<option value="' + o.id + '">' + esc(o.order_code) + ' · ' + esc(o.customer_name) + ' (' + o.warehouse_in_units + '/' + o.total_units + ' vào kho)</option>';
            }).join('');
          if (prevVal) sel.value = prevVal;
          if (sel.value) await loadWarehouseOrderTracking(Number(sel.value));
        } catch (e) {}
      }

      async function loadWarehouseOrderTracking(orderId) {
        if (!orderId) { state.whOrderTracking = null; el('whChecklistCard').classList.add('hidden'); return; }
        try {
          var data = await api('/api/v1/workflow/orders/' + orderId + '/tracking');
          state.whOrderTracking = data.tracking;
          renderWarehouseChecklist();
        } catch (err) { toast(err.message, true); }
      }

      async function handleWarehouseScan(raw) {
        var tok = extractToken(raw);
        if (!tok) return;
        try {
          var res = await api('/api/v1/workflow/scan?q=' + encodeURIComponent(tok));
          var u = res.unit;
          if (u.unit_status === 'issue_open') {
            playBeep('error');
            toast('⚠ Cánh ' + u.unit_code + ' đang có lỗi chưa xử lý!', true);
            return;
          }
          var selId = Number(el('whOrderSelect').value || 0);
          if (!selId) {
            el('whOrderSelect').value = String(u.order_id);
            await loadWarehouseOrderTracking(u.order_id);
          } else if (selId !== u.order_id) {
            playBeep('error');
            toast('❌ SAI ĐƠN HÀNG! Kiện ' + u.unit_code + ' thuộc đơn #' + (res.order ? res.order.order_code : u.order_id), true);
            return;
          }
          state.whScannedTokens.add(u.qr_token);
          playBeep('scan');
          toast('✓ Đã quét ' + u.unit_code);
          renderWarehouseChecklist();
        } catch (err) {
          playBeep('error');
          toast(err.message, true);
        }
      }

      function renderWarehouseChecklist() {
        var tr = state.whOrderTracking;
        var card = el('whChecklistCard');
        if (!tr) { card.classList.add('hidden'); return; }
        card.classList.remove('hidden');
        var stage = state.whMode === 'out' ? 'warehouse_out' : 'warehouse_in';
        var units = tr.units || [];
        var remaining = units.filter(function (u) { return (u.completed_stages || []).indexOf(stage) === -1; });
        var scannedCount = remaining.filter(function (u) { return state.whScannedTokens.has(u.qr_token); }).length;

        var rowsHtml = units.map(function (u) {
          var already = (u.completed_stages || []).indexOf(stage) !== -1;
          var scanned = state.whScannedTokens.has(u.qr_token);
          var hasErr = u.unit_status === 'issue_open';
          var cls = hasErr ? 'err' : (already || scanned ? 'scanned' : '');
          var tag = hasErr ? '<span class="pill pill-red">Đang lỗi</span>' :
                    already ? '<span class="pill pill-good">✓ Đã xong</span>' :
                    scanned ? '<span class="pill pill-good">✓ Mới quét</span>' :
                    '<span class="pill">Chờ quét</span>';
          return '<div class="wh-row ' + cls + '"><div><strong>' + esc(u.unit_code) + '</strong><br><small>' + esc(u.door_code) + ' · ' + Math.round(u.leaf_w) + '×' + Math.round(u.leaf_h) + '</small></div>' + tag + '</div>';
        }).join('');

        card.innerHTML =
          '<div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">' +
            '<strong>' + esc(tr.order.order_code) + ' (' + scannedCount + '/' + remaining.length + ' kiện còn lại)</strong>' +
            '<span class="pill">' + (state.whMode === 'out' ? 'XUẤT KHO' : 'NHẬP KHO') + '</span>' +
          '</div>' +
          rowsHtml +
          '<div style="display:grid;grid-template-columns:1fr;gap:8px;margin-top:10px;">' +
            '<button type="button" class="btn btn-good" onclick="window.__submitWarehouseBatch(false)">✓ Xác Nhận ' + (state.whMode === 'out' ? 'Xuất Kho' : 'Nhập Kho') + ' (' + scannedCount + '/' + remaining.length + ')</button>' +
            (scannedCount > 0 && scannedCount < remaining.length
              ? '<button type="button" class="btn btn-warn" onclick="window.__submitWarehouseBatch(true)">⚠ Xác Nhận Thiếu (' + scannedCount + '/' + remaining.length + ')</button>'
              : '') +
          '</div>';
      }

      window.__submitWarehouseBatch = async function (allowShortage) {
        var tr = state.whOrderTracking;
        if (!tr) return;
        var tokens = Array.from(state.whScannedTokens);
        if (tokens.length === 0) { toast('Chưa quét kiện nào.', true); return; }
        var reason = '';
        if (allowShortage) {
          reason = prompt('Nhập lý do thiếu kiện (vd: Giao đợt 1, còn thiếu 1 cánh đang cắt lại):', '') || '';
          if (!reason.trim()) return;
        }
        try {
          var res = await api('/api/v1/workflow/warehouse/batch', {
            method: 'POST',
            body: {
              order_id: tr.order.id,
              batch_type: state.whMode,
              tokens: tokens,
              is_shortage: !!allowShortage,
              shortage_reason: reason
            }
          });
          if (res.latest_seq !== undefined) {
            state.deltaSeq = Math.max(state.deltaSeq, Number(res.latest_seq || 0));
          }
          playBeep('confirm');
          state.whScannedTokens.clear();
          state.whOrderTracking = res.tracking;
          toast('✓ Đã lưu phiếu ' + (state.whMode === 'out' ? 'Xuất kho' : 'Nhập kho') + ' (' + res.scanned_qty + ' kiện)!');
          renderWarehouseChecklist();
          if (state.currentScan && state.currentScan.unit && state.currentScan.order && Number(state.currentScan.order.id) === Number(tr.order.id)) {
            await lookupUnit(state.currentScan.unit.qr_token, { silent: true });
          }
        } catch (err) {
          if (err.payload && err.payload.needs_shortage_confirm) {
            if (confirm(err.message + NL + 'Bấm OK để xác nhận thiếu có lý do.')) {
              await window.__submitWarehouseBatch(true);
            }
            return;
          }
          playBeep('error');
          toast(err.message, true);
        }
      };

      function renderAlertsEvents(evs, prepend) {
        if (!evs || evs.length === 0) return;
        var feed = el('alertsFeed');
        var html = evs.slice().reverse().map(function (e) {
          var cls = e.event_type === 'issue.reported' ? 'pill-red' : 'pill';
          return '<div style="padding:7px 0;border-bottom:1px solid #e2e8f0;">' +
            '<span class="pill ' + cls + '">' + esc(e.event_type) + '</span> ' +
            '<strong>' + esc(e.summary) + '</strong>' +
            '<div style="font-size:11px;color:var(--muted);">' + esc(e.actor_name) + ' · ' + esc((e.created_at || '').slice(0, 16).replace('T', ' ')) + '</div>' +
          '</div>';
        }).join('');
        if (prepend && feed.innerHTML.indexOf('Chưa có') === -1) {
          feed.innerHTML = html + feed.innerHTML;
        } else {
          feed.innerHTML = html;
        }
      }

      async function pollDelta(opts) {
        opts = opts || {};
        if (!state.session || state.deltaInFlight) return;
        if (document.hidden && !opts.force) return;
        state.deltaInFlight = true;
        try {
          if (!state.deltaInitialized || opts.bootstrap) {
            var boot = await api('/api/v1/workflow/delta?bootstrap=1&recent=25');
            state.deltaInitialized = true;
            state.deltaSeq = Math.max(state.deltaSeq, Number(boot.latest_seq || 0));
            renderAlertsEvents(boot.events || [], false);
            return;
          }
          var res = await api('/api/v1/workflow/delta?since=' + state.deltaSeq);
          state.deltaSeq = Math.max(state.deltaSeq, Number(res.latest_seq || 0));
          var evs = res.events || [];
          if (evs.length > 0) {
            renderAlertsEvents(evs, true);
            if ('Notification' in window && Notification.permission === 'granted') {
              evs.forEach(function (e) {
                if (e.event_type === 'issue.reported' || e.event_type === 'order.sale_confirmed') {
                  new Notification('CHIN HUEI Xưởng', { body: e.summary });
                }
              });
            }
            if (state.currentScan && state.currentScan.order) {
              var curOrdId = Number(state.currentScan.order.id);
              var curEvs = evs.filter(function (e) { return Number(e.order_id) === curOrdId; });
              if (curEvs.some(function (e) { return e.event_type === 'order.deleted'; })) {
                state.currentScan = null;
                state.selectedUnitTokens = new Set();
                state.selectedStages = new Set();
                el('unitResultCard').classList.add('hidden');
                el('emptyScanState').classList.remove('hidden');
                toast('Đơn hàng vừa bị xóa trên hệ thống.', true);
              } else if (curEvs.length > 0 && state.currentScan.unit) {
                await lookupUnit(state.currentScan.unit.qr_token, { silent: true });
              }
            }
          }
        } catch (e) {
        } finally {
          state.deltaInFlight = false;
        }
      }

      async function enterApp() {
        try {
          var me = await api('/api/v1/workflow/me');
          state.actor = me.actor;
          if (state.session) {
            state.session.role = me.actor.role_code || state.session.role;
            state.session.permissions = me.actor.permissions || state.session.permissions || [];
            state.session.allowed_stages = me.actor.allowed_stages || [];
            state.session.access = me.actor.access || null;
            saveSession(state.session);
            if (window.__mnSyncNavLocks) window.__mnSyncNavLocks();
          }
          el('actorSubtitle').textContent = me.actor.full_name + ' (' + me.actor.role_code + ')';

          el('loginView').classList.add('hidden');
          el('appView').classList.remove('hidden');
          el('bottomNav').classList.remove('hidden');
          el('logoutBtn').classList.remove('hidden');

          var canQr = !(me.actor.access && me.actor.access.qr_scan === false);
          if (!canQr) {
            el('topScanBtn').classList.add('hidden');
            el('bottomNav').classList.add('hidden');
            el('emptyScanState').innerHTML =
              '<div class="callout" style="text-align:left;background:#fffbeb;border-color:#f59e0b;">' +
                '<div class="callout-title" style="color:#b45309;">🔒 CHƯA ĐƯỢC CẤP QUYỀN CHECK QR XƯỞNG</div>' +
                '<div style="font-size:12.5px;color:#334155;margin-top:4px;line-height:1.45;">Tài khoản <strong>' + esc(me.actor.account_id) + '</strong> hiện đang ở vai trò <code>' + esc(me.actor.role_code) + '</code> (chỉ xem &amp; đặt hàng).<br/>Hãy liên hệ Quản trị viên tại <strong>/admin</strong> để phân công công đoạn xưởng hoặc chuyển sang tab <strong>Đặt Hàng</strong> phía trên.</div>' +
              '</div>';
            return;
          }

          el('topScanBtn').classList.remove('hidden');

          await pollDelta({ bootstrap: true, force: true });
          if (state.pollTimer) clearInterval(state.pollTimer);
          state.pollTimer = setInterval(function () { pollDelta(); }, 3000);
          if (!window.__mnMobVisBound) {
            window.__mnMobVisBound = true;
            document.addEventListener('visibilitychange', function () {
              if (!document.hidden && state.session) pollDelta({ force: true });
            });
          }
          if (INITIAL_SCAN_QUERY) {
            el('manualTokenInput').value = INITIAL_SCAN_QUERY;
            await lookupUnit(INITIAL_SCAN_QUERY, { silent: true });
          }
        } catch (err) {
          if (state.pollTimer) { clearInterval(state.pollTimer); state.pollTimer = null; }
          state.deltaInitialized = false;
          state.deltaSeq = 0;
          state.session = null;
          localStorage.removeItem(SESSION_KEY);
          localStorage.removeItem('chinhuei_order_auth_v1');
          el('loginErr').textContent = 'Phiên hết hạn: ' + err.message;
        }
      }

      // Event wiring
      el('loginForm').addEventListener('submit', async function (ev) {
        ev.preventDefault();
        unlockAudio();
        el('loginErr').textContent = '';
        try {
          var res = await fetch('/api/v1/auth/login', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              account_id: el('loginId').value.trim(),
              password: el('loginPass').value,
              machine_hwid: getHwid(),
              machine_name: 'Mobile Web PWA',
              os_info: navigator.userAgent.slice(0, 80)
            })
          });
          var data = await res.json();
          if (!res.ok || !data.ok) throw new Error(data.error || 'Đăng nhập thất bại');
          data.machine_hwid = getHwid();
          state.session = data;
          saveSession(data);
          await enterApp();
        } catch (err) {
          el('loginErr').textContent = err.message;
        }
      });

      el('logoutBtn').addEventListener('click', function () {
        if (state.pollTimer) { clearInterval(state.pollTimer); state.pollTimer = null; }
        state.deltaInitialized = false;
        state.deltaSeq = 0;
        closeScannerModal();
        localStorage.removeItem(SESSION_KEY);
        localStorage.removeItem('chinhuei_order_auth_v1');
        location.reload();
      });

      el('topScanBtn').addEventListener('click', openScannerModal);
      el('heroScanBtn').addEventListener('click', openScannerModal);
      el('closeScannerModalBtn').addEventListener('click', closeScannerModal);
      el('emptyPhotoBtn').addEventListener('click', function () { unlockAudio(); el('qrImageInput').click(); });
      el('modalPhotoBtn').addEventListener('click', function () { unlockAudio(); el('qrImageInput').click(); });

      el('qrImageInput').addEventListener('change', function (ev) {
        var file = ev.target.files && ev.target.files[0];
        if (!file) return;
        var reader = new FileReader();
        reader.onload = function (e) {
          var img = new Image();
          img.onload = async function () {
            try {
              var decoded = '';
              if ('BarcodeDetector' in window) {
                var det = new window.BarcodeDetector({ formats: ['qr_code'] });
                var res = await det.detect(img);
                if (res && res.length > 0 && res[0].rawValue) decoded = res[0].rawValue;
              }
              if (!decoded && typeof window.jsQR === 'function') {
                var maxSide = 960;
                var ratio = Math.min(1, maxSide / Math.max(img.width, img.height));
                var cv = document.createElement('canvas');
                cv.width = Math.max(100, Math.round(img.width * ratio));
                cv.height = Math.max(100, Math.round(img.height * ratio));
                var cx = cv.getContext('2d', { willReadFrequently: true });
                cx.drawImage(img, 0, 0, cv.width, cv.height);
                var data = cx.getImageData(0, 0, cv.width, cv.height);
                var qr = window.jsQR(data.data, cv.width, cv.height, { inversionAttempts: 'attemptBoth' });
                if (qr && qr.data) decoded = qr.data;
              }
              if (!decoded) {
                playBeep('error');
                toast('Không đọc thấy mã QR trong ảnh — hãy chụp rõ hơn.', true);
                return;
              }
              closeScannerModal();
              playBeep('scan');
              var tok = extractToken(decoded);
              el('manualTokenInput').value = tok;
              await lookupUnit(tok, { silent: true });
            } catch (err) {
              playBeep('error');
              toast('Lỗi đọc ảnh QR: ' + err.message, true);
            }
          };
          img.src = e.target.result;
        };
        reader.readAsDataURL(file);
        ev.target.value = '';
      });

      el('torchBtn').addEventListener('click', async function () {
        if (!state.camStream) return;
        var track = state.camStream.getVideoTracks()[0];
        if (!track) return;
        state.torchOn = !state.torchOn;
        try { await track.applyConstraints({ advanced: [{ torch: state.torchOn }] }); } catch (e) {}
      });

      el('lookupBtn').addEventListener('click', function () { unlockAudio(); lookupUnit(el('manualTokenInput').value, { silent: false }); });
      el('manualTokenInput').addEventListener('keydown', function (ev) {
        if (ev.key === 'Enter') { unlockAudio(); lookupUnit(el('manualTokenInput').value, { silent: false }); }
      });
      el('modalLookupBtn').addEventListener('click', function () {
        var val = el('modalManualInput').value;
        if (!val.trim()) return;
        closeScannerModal();
        playBeep('scan');
        el('manualTokenInput').value = val;
        lookupUnit(val, { silent: true });
      });
      el('modalManualInput').addEventListener('keydown', function (ev) {
        if (ev.key === 'Enter') el('modalLookupBtn').click();
      });

      document.querySelectorAll('.nav-btn').forEach(function (btn) {
        btn.addEventListener('click', function () {
          closeScannerModal();
          var target = btn.getAttribute('data-tab');
          document.querySelectorAll('.nav-btn').forEach(function (b) { b.classList.remove('active'); });
          btn.classList.add('active');
          ['Scan', 'Alerts'].forEach(function (t) {
            el('tab' + t).classList.toggle('hidden', t !== target);
          });
        });
      });

      el('closeIssueModalBtn').addEventListener('click', function () { el('issueModal').classList.add('hidden'); });
      document.querySelectorAll('#issueCats .cat-btn').forEach(function (btn) {
        btn.addEventListener('click', function () {
          document.querySelectorAll('#issueCats .cat-btn').forEach(function (b) { b.classList.remove('active'); });
          btn.classList.add('active');
          state.issueCat = btn.getAttribute('data-cat');
        });
      });

      el('issuePhotoInput').addEventListener('change', function (ev) {
        var file = ev.target.files && ev.target.files[0];
        if (!file) return;
        var reader = new FileReader();
        reader.onload = function (e) {
          var img = new Image();
          img.onload = function () {
            var maxSide = 960;
            var ratio = Math.min(1, maxSide / Math.max(img.width, img.height));
            var cv = document.createElement('canvas');
            cv.width = Math.round(img.width * ratio);
            cv.height = Math.round(img.height * ratio);
            cv.getContext('2d').drawImage(img, 0, 0, cv.width, cv.height);
            var dataUrl = cv.toDataURL('image/jpeg', 0.78);
            state.issuePhotoB64 = dataUrl;
            state.issuePhotoMime = 'image/jpeg';
            el('issuePhotoPreview').src = dataUrl;
            el('issuePhotoPreview').classList.remove('hidden');
          };
          img.src = e.target.result;
        };
        reader.readAsDataURL(file);
      });

      el('submitIssueBtn').addEventListener('click', async function () {
        if (!state.currentScan) return;
        var issueTok = (el('issueUnitSelect') && el('issueUnitSelect').value) || state.currentScan.unit.qr_token;
        try {
          var res = await api('/api/v1/workflow/issues/report', {
            method: 'POST',
            body: {
              unit_token: issueTok,
              stage_code: el('issueStageSelect').value,
              category: state.issueCat,
              severity: el('issueSeverity').value,
              description: el('issueDesc').value.trim(),
              photo_base64: state.issuePhotoB64 || undefined,
              photo_mime: state.issuePhotoMime
            }
          });
          if (res.latest_seq !== undefined) {
            state.deltaSeq = Math.max(state.deltaSeq, Number(res.latest_seq || 0));
          }
          playBeep('error');
          el('issueModal').classList.add('hidden');
          toast('⚠ Đã ghi nhận báo lỗi và khóa cánh cửa này!');
          await lookupUnit(state.currentScan.unit.qr_token, { silent: true });
        } catch (err) {
          playBeep('error');
          toast(err.message, true);
        }
      });

      el('enableNotifBtn').addEventListener('click', async function () {
        if (!('Notification' in window)) { toast('Trình duyệt không hỗ trợ Web Notification', true); return; }
        var p = await Notification.requestPermission();
        toast(p === 'granted' ? '✓ Đã bật cảnh báo đẩy!' : 'Bạn đã từ chối thông báo.', p !== 'granted');
      });
      el('refreshFeedBtn').addEventListener('click', function () {
        el('alertsFeed').innerHTML = '';
        pollDelta({ bootstrap: true, force: true });
      });

      if (INITIAL_SCAN_QUERY) {
        var pendEl = el('pendingScanBanner');
        if (pendEl) {
          pendEl.innerHTML = '<div class="callout-title">📷 ĐÃ NHẬN MÃ QR TỪ CAMERA</div>' +
            '<div style="font-size:13px;font-weight:800;color:#0f172a;margin-top:2px;word-break:break-all;">' + esc(INITIAL_SCAN_QUERY) + '</div>' +
            '<div style="font-size:11.5px;color:#334155;margin-top:2px;">Đăng nhập xong hệ thống sẽ tự mở đơn hàng để bấm xác nhận ngay.</div>';
          pendEl.classList.remove('hidden');
        }
      }

      if ('serviceWorker' in navigator) {
        navigator.serviceWorker.register('/m/sw.js').catch(function () {});
      }
      if (state.session && state.session.proof) {
        enterApp();
      }
    })();
  </script>
</body>
</html>`;
