import { PINNED_TOP_NAV_CSS, renderPinnedTopNav } from './shared_nav';

export const TRACK_DASHBOARD_HTML = `<!DOCTYPE html>
<html lang="vi">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>CHIN HUEI — Bảng Theo Dõi Tiến Độ Sản Xuất &amp; QR</title>
  <style>
    :root {
      --bg: #f1f5f9;
      --panel: #ffffff;
      --sub: #f8fafc;
      --ink: #0f172a;
      --muted: #64748b;
      --line: #cbd5e1;
      --red: #e10009;
      --red-soft: #fff1f2;
      --navy: #33449c;
      --navy-soft: #eef1fa;
      --good: #16a34a;
      --good-soft: #dcfce7;
      --warn: #d97706;
      --warn-soft: #fef3c7;
    }
    * { box-sizing: border-box; }
    body { margin: 0; font-family: 'Segoe UI', -apple-system, BlinkMacSystemFont, sans-serif; background: var(--bg); color: var(--ink); font-size: 13px; }
    .hidden { display: none !important; }
    .topbar { background: #1e293b; color: #fff; padding: 10px 18px; display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; border-bottom: 3px solid var(--red); position: sticky; top: 50px; z-index: 25; }
    .brand { font-weight: 800; font-size: 15px; }
    .brand small { display: block; font-size: 11px; color: #cbd5e1; font-weight: 600; }
    .btn { border: 1px solid var(--line); background: #fff; color: var(--ink); border-radius: 7px; padding: 7px 12px; font-weight: 700; font-size: 12px; cursor: pointer; text-decoration: none; display: inline-flex; align-items: center; gap: 5px; }
    .btn:hover { border-color: var(--navy); color: var(--navy); }
    .btn-red { background: var(--red); border-color: var(--red); color: #fff; }
    .btn-red:hover { color: #fff; opacity: 0.92; }
    .btn-navy { background: var(--navy); border-color: var(--navy); color: #fff; }
    .btn-navy:hover { color: #fff; opacity: 0.92; }
    .btn-good { background: var(--good); border-color: var(--good); color: #fff; }
    .btn-warn { background: #fffbeb; border-color: #f59e0b; color: #b45309; }
    .wrap { max-width: 1420px; margin: 0 auto; padding: 14px; }
    .kpi-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(145px, 1fr)); gap: 10px; margin-bottom: 14px; }
    .kpi { background: var(--panel); border: 1.5px solid var(--line); border-radius: 10px; padding: 10px 12px; cursor: pointer; transition: 0.15s; }
    .kpi.active { border-color: var(--navy); background: var(--navy-soft); }
    .kpi.danger { border-color: #fca5a5; background: #fff5f5; }
    .kpi-num { font-size: 22px; font-weight: 900; line-height: 1.1; }
    .kpi-lbl { font-size: 11.5px; color: var(--muted); font-weight: 700; margin-top: 3px; }
    .toolbar { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; margin-bottom: 12px; }
    input, select { padding: 8px 11px; border: 1.5px solid var(--line); border-radius: 8px; font-size: 13px; background: #fff; }
    .order-card { background: var(--panel); border: 1px solid var(--line); border-radius: 10px; padding: 12px 14px; margin-bottom: 10px; cursor: pointer; }
    .order-card:hover { border-color: var(--navy); box-shadow: 0 3px 12px rgba(15,23,42,0.06); }
    .order-card.has-issue { border-left: 5px solid var(--red); }
    .pill { display: inline-block; padding: 2px 8px; border-radius: 999px; font-size: 11px; font-weight: 700; background: var(--navy-soft); color: var(--navy); }
    .pill-good { background: var(--good-soft); color: #15803d; }
    .pill-warn { background: var(--warn-soft); color: #b45309; }
    .pill-red { background: var(--red-soft); color: var(--red); }
    .pipe-row { display: grid; grid-template-columns: repeat(8, minmax(92px, 1fr)); gap: 5px; margin-top: 10px; overflow-x: auto; padding-bottom: 2px; }
    .stage-box { border: 1px solid var(--line); border-radius: 6px; padding: 5px 6px; background: var(--sub); font-size: 11px; }
    .stage-box.done { background: var(--good-soft); border-color: var(--good); color: #14532d; }
    .stage-box.prog { background: var(--warn-soft); border-color: #f59e0b; color: #92400e; }
    .stage-box.iss { background: var(--red-soft); border-color: var(--red); color: var(--red); }
    .modal-bg { position: fixed; inset: 0; background: rgba(15,23,42,0.58); z-index: 60; display: flex; align-items: center; justify-content: center; padding: 16px; }
    .modal { background: #fff; border-radius: 12px; width: 100%; max-width: 1160px; max-height: 92vh; overflow-y: auto; padding: 16px 18px; box-shadow: 0 20px 50px rgba(0,0,0,0.25); }
    table { width: 100%; border-collapse: collapse; font-size: 12px; }
    th, td { border-bottom: 1px solid #e2e8f0; padding: 7px 8px; text-align: left; vertical-align: top; }
    th { background: var(--sub); color: var(--muted); font-weight: 700; }
    .toast { position: fixed; bottom: 16px; right: 16px; z-index: 80; padding: 10px 14px; border-radius: 8px; color: #fff; font-weight: 700; background: #1e293b; box-shadow: 0 8px 20px rgba(0,0,0,0.22); }
    .toast.err { background: #b91c1c; }
${PINNED_TOP_NAV_CSS}
  </style>
</head>
<body>
${renderPinnedTopNav('track')}
  <header class="topbar">
    <div class="brand">CHIN HUEI · BẢNG THEO DÕI TIẾN ĐỘ SẢN XUẤT<small id="whoLabel">Đang kiểm tra phiên đăng nhập...</small></div>
    <div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap;">
      <button id="notifBtn" class="btn" type="button">🔔 Cảnh báo</button>
      <button id="refreshBtn" class="btn" type="button">↻ Làm mới</button>
      <button id="logoutBtn" class="btn btn-red hidden" type="button">Đăng xuất</button>
    </div>
  </header>

  <div id="loginView" class="wrap" style="max-width:420px;margin-top:40px;">
    <div class="order-card" style="cursor:default;">
      <h2 style="margin:0 0 8px;color:var(--red);">Đăng Nhập Theo Dõi Sản Xuất</h2>
      <form id="loginForm">
        <div style="margin-bottom:10px;"><input id="loginId" style="width:100%;" placeholder="Gmail đăng ký (VD: tenban@gmail.com)" required /></div>
        <div style="margin-bottom:12px;"><input id="loginPass" type="password" style="width:100%;" placeholder="Mật khẩu" required /></div>
        <button class="btn btn-red" style="width:100%;" type="submit">Đăng Nhập</button>
      </form>
      <div id="loginErr" style="color:var(--red);margin-top:8px;font-weight:700;"></div>
      <div style="margin-top:10px;padding-top:8px;border-top:1px solid #e2e8f0;display:flex;justify-content:flex-start;font-size:12px;">
        <a href="/register" style="color:var(--navy);font-weight:700;text-decoration:none;">Chưa có tài khoản? Đăng ký Gmail →</a>
      </div>
    </div>
  </div>

  <main id="appView" class="wrap hidden">
    <div id="kpiGrid" class="kpi-grid"></div>
    <div class="toolbar">
      <input id="searchInput" style="min-width:280px;flex:1;max-width:460px;" placeholder="Tìm mã đơn, tên khách, SĐT..." />
      <div id="syncBadge" class="pill">Realtime Sync: Sẵn sàng</div>
    </div>
    <div id="ordersList"></div>
  </main>

  <div id="detailModal" class="modal-bg hidden">
    <div class="modal" id="detailModalBody"></div>
  </div>
  <div id="toast" class="toast hidden"></div>

  <script>
    (function () {
      var SESSION_KEY = 'chinhuei_account_session_v1';
      var HWID_KEY = 'chinhuei_web_hwid_v1';
      function el(id) { return document.getElementById(id); }
      function esc(s) { return String(s || '').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/"/g,'&quot;'); }
      function getHwid() {
        var h = localStorage.getItem(HWID_KEY);
        if (!h) { h = 'web_' + Math.random().toString(36).slice(2) + Date.now().toString(36); localStorage.setItem(HWID_KEY, h); }
        return h;
      }
      function loadSession() { try { return JSON.parse(localStorage.getItem(SESSION_KEY) || 'null'); } catch (e) { return null; } }
      var toastTm = null;
      function toast(msg, isErr) {
        var t = el('toast');
        t.textContent = msg;
        t.className = 'toast' + (isErr ? ' err' : '');
        clearTimeout(toastTm);
        toastTm = setTimeout(function () { t.classList.add('hidden'); }, 3200);
      }

      var state = {
        session: loadSession(),
        actor: null,
        dash: null,
        filter: 'all',
        search: '',
        openOrderId: null,
        lastSeq: 0,
        deltaInFlight: false,
        pollTimer: null
      };

      async function api(path, opts) {
        opts = opts || {};
        var headers = { 'Content-Type': 'application/json' };
        if (state.session) {
          headers['X-Account-Id'] = state.session.account_id;
          headers['X-Account-Hwid'] = state.session.machine_hwid || getHwid();
          headers['X-Account-Proof'] = state.session.proof;
        }
        var res = await fetch(path, { method: opts.method || 'GET', headers: headers, body: opts.body ? JSON.stringify(opts.body) : undefined });
        var data = await res.json();
        if (!res.ok || data.ok === false) throw new Error(data.error || ('HTTP ' + res.status));
        return data;
      }

      async function loadDashboard() {
        var data = await api('/api/v1/workflow/dashboard');
        state.dash = data;
        state.lastSeq = Math.max(state.lastSeq, Number(data.latest_seq || 0));
        renderDashboard();
      }

      function renderDashboard() {
        var d = state.dash;
        if (!d) return;
        var k = d.kpis || {};
        var kpis = [
          { id: 'all', num: k.total_orders || 0, lbl: 'Tổng đơn hàng' },
          { id: 'wait_sale', num: k.waiting_sale || 0, lbl: 'Chờ nhận đơn' },
          { id: 'wait_tech', num: k.waiting_tech || 0, lbl: 'Chờ triển khai BV' },
          { id: 'prod', num: k.in_production || 0, lbl: 'Đang sản xuất' },
          { id: 'issues', num: k.with_issues || 0, lbl: '⚠ Có lỗi đang mở', danger: (k.with_issues || 0) > 0 },
          { id: 'urgent', num: k.deadline_urgent || 0, lbl: '⏰ Sắp / Quá Deadline', danger: (k.deadline_urgent || 0) > 0 },
          { id: 'done', num: k.completed || 0, lbl: '✓ Hoàn thành đóng hộp' }
        ];
        el('kpiGrid').innerHTML = kpis.map(function (it) {
          return '<div class="kpi ' + (state.filter === it.id ? 'active ' : '') + (it.danger ? 'danger' : '') + '" onclick="window.__setFilter(&quot;' + it.id + '&quot;)">' +
            '<div class="kpi-num">' + it.num + '</div><div class="kpi-lbl">' + it.lbl + '</div></div>';
        }).join('');

        var q = state.search.trim().toLowerCase();
        var filtered = (d.orders || []).filter(function (o) {
          if (q && !(o.order_code + ' ' + o.customer_name + ' ' + o.customer_phone).toLowerCase().includes(q)) return false;
          var done = o.status === 'completed' || (o.total_units > 0 && o.completed_units >= o.total_units);
          switch (state.filter) {
            case 'wait_sale': return o.status !== 'cancelled' && !o.sale_confirmed_at;
            case 'wait_tech': return o.status !== 'cancelled' && !!o.sale_confirmed_at && o.total_units === 0;
            case 'prod': return o.status !== 'cancelled' && !done && o.total_units > 0;
            case 'issues': return (o.open_issue_count || 0) > 0;
            case 'urgent': return o.deadline_state === 'soon' || o.deadline_state === 'overdue';
            case 'done': return done;
            default: return true;
          }
        });

        var stagesMeta = d.stages_meta || [];
        el('ordersList').innerHTML = filtered.map(function (o) {
          var dlCls = o.deadline_state === 'overdue' ? 'pill-red' : (o.deadline_state === 'soon' ? 'pill-warn' : (o.deadline_state === 'done' ? 'pill-good' : ''));
          var cncUnits = Number(o.cnc_units || 0);
          var flatUnits = Number(o.flat_units || 0);
          var stageBoxes = stagesMeta.map(function (st) {
            var cnt = 0;
            var tot = o.total_units || 0;
            var cls = '';
            if (st.code === 'sale_confirm') {
              tot = 1; cnt = o.sale_confirmed_at ? 1 : 0; cls = cnt ? 'done' : '';
            } else if (st.code === 'tech_prepare') {
              tot = 1; cnt = (o.tech_prepared_at || o.total_units > 0) ? 1 : 0; cls = cnt ? 'done' : '';
            } else {
              cnt = (o.unit_stage_counts && o.unit_stage_counts[st.code]) || 0;
              if (o.unit_stage_totals && o.unit_stage_totals[st.code] !== undefined) {
                tot = o.unit_stage_totals[st.code];
              }
              cls = tot > 0 && cnt >= tot ? 'done' : (cnt > 0 ? 'prog' : '');
            }
            var ratioTxt = (tot === 0 && (st.code === 'cnc_cut' || st.code === 'film_lamination') && (o.total_units || 0) > 0)
              ? '—'
              : (cnt + '/' + tot);
            return '<div class="stage-box ' + cls + '"><div style="font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">' + esc(st.label) + '</div><div><strong>' + ratioTxt + '</strong></div></div>';
          }).join('');

          var mixPill = (cncUnits > 0 || flatUnits > 0)
            ? '<span class="pill" style="background:#f8fafc;color:#334155;">⚙ ' + cncUnits + ' CNC · ▭ ' + flatUnits + ' Phẳng</span>'
            : '';

          return '<div class="order-card ' + (o.open_issue_count > 0 ? 'has-issue' : '') + '" onclick="window.__openOrder(' + o.id + ')">' +
            '<div style="display:flex;justify-content:space-between;align-items:center;gap:8px;flex-wrap:wrap;">' +
              '<div><strong style="font-size:15px;color:var(--red);">' + esc(o.order_code) + '</strong> · <strong>' + esc(o.customer_name) + '</strong> <span style="color:var(--muted);">(' + esc(o.customer_phone) + ')</span></div>' +
              '<div style="display:flex;gap:6px;flex-wrap:wrap;align-items:center;">' +
                (o.open_issue_count > 0 ? '<span class="pill pill-red">⚠ ' + o.open_issue_count + ' lỗi đang mở</span>' : '') +
                mixPill +
                '<span class="pill ' + dlCls + '">' + esc(o.deadline_label || 'Chưa có hạn') + (o.delivery_date ? ' (' + esc(o.delivery_date) + ')' : '') + '</span>' +
                '<span class="pill">Tổng: ' + (o.total_units || 0) + ' cánh</span>' +
              '</div>' +
            '</div>' +
            '<div class="pipe-row">' + stageBoxes + '</div>' +
          '</div>';
        }).join('') || '<div class="order-card">Không có đơn hàng phù hợp bộ lọc.</div>';
      }

      window.__setFilter = function (f) { state.filter = f; renderDashboard(); };

      window.__openOrder = async function (orderId) {
        state.openOrderId = orderId;
        try {
          var res = await api('/api/v1/workflow/orders/' + orderId + '/tracking');
          if (res.latest_seq !== undefined) {
            state.lastSeq = Math.max(state.lastSeq, Number(res.latest_seq || 0));
          }
          renderDetailModal(res.tracking);
        } catch (err) { toast(err.message, true); }
      };

      function renderDetailModal(tr) {
        var o = tr.order;
        var allowed = (state.actor && state.actor.allowed_stages) || [];
        var isMgr = state.actor && state.actor.is_manager;
        var canSale = isMgr || allowed.indexOf('sale_confirm') !== -1;
        var canTech = isMgr || allowed.indexOf('tech_prepare') !== -1;
        var canRes = state.actor && state.actor.can_resolve_issue;

        var actionsHtml = '';
        if (canSale && !o.sale_confirmed_at) {
          actionsHtml += '<button class="btn btn-good" onclick="window.__saleConfirm(' + o.id + ',&quot;' + esc(o.delivery_date || '') + '&quot;)">✓ B1. Nhận Đơn (PC)</button>';
        }
        if (canTech) {
          actionsHtml += '<button class="btn btn-navy" onclick="window.__genUnits(' + o.id + ')">✓ B2. Triển Khai Bản Vẽ (PC · ' + (tr.units.length || 'Đồng bộ') + ' cánh)</button>';
        }
        if (o.print_labels_url) {
          actionsHtml += '<a class="btn btn-red" href="' + esc(o.print_labels_url) + '&amp;size=80x80" target="_blank">🖨 Tem QR 80×80</a>';
          actionsHtml += '<a class="btn btn-navy" href="' + esc(o.print_labels_url) + '&amp;size=100x100" target="_blank">🖨 Tem QR 100×100</a>';
        }

        function stageNameLocal(sc, doorType) {
          if (sc === 'lock_drilling') return doorType === 'flat' ? 'Đục khóa' : 'Khoan khóa';
          var m = {
            sale_confirm: 'Nhận đơn',
            tech_prepare: 'Triển khai BV',
            panel_cut: 'Cắt tấm',
            edge_banding: 'Dán cạnh',
            cnc_cut: 'Chạy CNC',
            film_lamination: 'Hút da',
            packing: 'Đóng hộp TP',
            done: 'Hoàn thành đóng hộp'
          };
          return m[sc] || sc;
        }

        var issuesHtml = (tr.issues || []).map(function (iss) {
          return '<div style="border:1px solid ' + (iss.status === 'resolved' ? '#cbd5e1' : '#ef4444') + ';background:' + (iss.status === 'resolved' ? '#f8fafc' : '#fef2f2') + ';border-radius:8px;padding:9px;margin-bottom:8px;">' +
            '<div style="display:flex;justify-content:space-between;gap:8px;flex-wrap:wrap;">' +
              '<strong>' + esc(iss.unit_code) + ' · ' + esc(iss.category) + ' (' + esc(stageNameLocal(iss.stage_code, '')) + ')</strong>' +
              '<span class="pill ' + (iss.status === 'resolved' ? 'pill-good' : 'pill-red') + '">' + (iss.status === 'resolved' ? 'Đã xử lý' : 'Đang mở') + '</span>' +
            '</div>' +
            '<div style="font-size:12px;margin-top:3px;">Người báo: ' + esc(iss.reported_by_name) + ' · ' + esc(iss.reported_at) + '</div>' +
            (iss.description ? '<div style="margin-top:4px;">' + esc(iss.description) + '</div>' : '') +
            (iss.photo_url ? '<a href="' + esc(iss.photo_url) + '" target="_blank"><img src="' + esc(iss.photo_url) + '" style="max-height:140px;border-radius:6px;margin-top:6px;border:1px solid #cbd5e1;" /></a>' : '') +
            (iss.status !== 'resolved' && canRes
              ? '<div style="display:flex;gap:6px;margin-top:8px;">' +
                  '<button class="btn btn-good" onclick="window.__resolveIss(' + iss.id + ',&quot;rework_same_step&quot;)">✓ Đã sửa tại chỗ</button>' +
                  '<button class="btn btn-warn" onclick="window.__resolveIss(' + iss.id + ',&quot;return_to_stage&quot;)">↩ Trả Cắt tấm</button>' +
                '</div>'
              : (iss.resolved_note ? '<div style="font-size:11.5px;color:#15803d;margin-top:4px;">Xử lý: ' + esc(iss.resolved_by_name) + ' — ' + esc(iss.resolved_note) + '</div>' : '')) +
          '</div>';
        }).join('');

        var unitRows = (tr.units || []).map(function (u) {
          var isFlat = u.door_type === 'flat';
          var pipeLen = (u.applicable_stages && u.applicable_stages.length) ? u.applicable_stages.length : (isFlat ? 4 : 6);
          var doneCount = (u.completed_stages || []).filter(function (sc) {
            return !u.applicable_stages || u.applicable_stages.indexOf(sc) !== -1;
          }).length;
          var stPill = u.unit_status === 'issue_open' ? '<span class="pill pill-red">⚠ Lỗi</span>' :
                       (u.unit_status === 'completed' || doneCount >= pipeLen) ? '<span class="pill pill-good">✓ Đóng hộp TP</span>' :
                       u.unit_status === 'in_progress' ? '<span class="pill pill-warn">Đang SX</span>' :
                       '<span class="pill">Chờ Cắt tấm</span>';
          var typeTag = isFlat
            ? '<span class="pill" style="background:#eef2ff;color:#1e3a8a;margin-left:4px;">Phẳng</span>'
            : '<span class="pill" style="background:#fff1f2;color:#b91c1c;margin-left:4px;">CNC</span>';
          return '<tr>' +
            '<td><strong>' + esc(u.unit_code) + '</strong>' + typeTag + '<br><a href="' + esc(u.qr_url || ('/m?ord=' + encodeURIComponent(o.order_code))) + '" target="_blank" style="font-size:11px;">Mở 1 QR chuẩn (/m)</a></td>' +
            '<td>' + esc(u.door_code) + '<br><small>' + Math.round(u.leaf_w) + '×' + Math.round(u.leaf_h) + ' · ' + esc(u.color_code) + '</small></td>' +
            '<td>' + esc(u.open_dir || '—') + '<br><small>' + esc(u.lock_type || '—') + '</small></td>' +
            '<td><strong>' + esc(stageNameLocal(u.current_stage, u.door_type)) + '</strong><br><small>' + doneCount + '/' + pipeLen + ' bước xưởng</small></td>' +
            '<td>' + esc(u.last_actor_name || '—') + '<br><small>' + esc((u.last_action_at || '').slice(0, 16).replace('T', ' ')) + '</small></td>' +
            '<td>' + stPill + '</td>' +
          '</tr>';
        }).join('');

        var body = el('detailModalBody');
        body.innerHTML =
          '<div style="display:flex;justify-content:space-between;align-items:center;gap:10px;border-bottom:1px solid var(--line);padding-bottom:10px;margin-bottom:12px;">' +
            '<div><h2 style="margin:0;color:var(--red);">' + esc(o.order_code) + ' — ' + esc(o.customer_name) + '</h2>' +
            '<div style="color:var(--muted);font-size:12px;">Sale XN: ' + esc(o.sale_confirmed_by || 'Chưa') + ' | Kỹ thuật: ' + esc(o.tech_prepared_by || 'Chưa') + ' | Hạn giao: ' + esc(o.delivery_date || 'Chưa đặt') + ' (' + esc(o.deadline_label) + ')</div></div>' +
            '<button class="btn" onclick="window.__closeDetail()">✕ Đóng</button>' +
          '</div>' +
          '<div style="display:flex;gap:8px;flex-wrap:wrap;margin-bottom:12px;">' + actionsHtml + '</div>' +
          (issuesHtml ? '<h3 style="margin:10px 0 6px;color:var(--red);">⚠ Sự cố &amp; Lỗi ghi nhận (' + tr.issues.length + ')</h3>' + issuesHtml : '') +
          '<h3 style="margin:12px 0 6px;">Chi tiết từng cánh (' + tr.units.length + ')</h3>' +
          '<div style="overflow-x:auto;"><table><thead><tr><th>Mã Cánh / QR</th><th>Sản phẩm / KT</th><th>Mở / Khóa</th><th>Công đoạn</th><th>Thao tác cuối</th><th>Trạng thái</th></tr></thead><tbody>' +
          (unitRows || '<tr><td colspan="6" style="color:var(--muted);">Chưa duyệt SX trên App PC — Kỹ thuật bấm "✓ B2. Kỹ Thuật Duyệt SX (PC)" để đồng bộ danh sách cánh.</td></tr>') +
          '</tbody></table></div>';
        el('detailModal').classList.remove('hidden');
      }

      window.__closeDetail = function () { state.openOrderId = null; el('detailModal').classList.add('hidden'); };
      window.__saleConfirm = async function (id, curDate) {
        var dl = prompt('Xác nhận ngày giao hàng (Deadline YYYY-MM-DD):', curDate || '');
        if (dl === null) return;
        try {
          var res = await api('/api/v1/workflow/orders/' + id + '/sale-confirm', { method: 'POST', body: { delivery_date: dl } });
          if (res.latest_seq !== undefined) {
            state.lastSeq = Math.max(state.lastSeq, Number(res.latest_seq || 0));
          }
          toast('✓ Sale đã xác nhận đơn hàng!');
          renderDetailModal(res.tracking);
          await loadDashboard();
          if (me.actor && me.actor.role_code === 'viewer') {
            el('syncBadge').textContent = '👁 Chế độ Chỉ Xem (chờ Admin cấp quyền)';
          }
        } catch (err) { toast(err.message, true); }
      };
      window.__genUnits = async function (id) {
        try {
          var res = await api('/api/v1/workflow/orders/' + id + '/generate-units', { method: 'POST', body: {} });
          if (res.latest_seq !== undefined) {
            state.lastSeq = Math.max(state.lastSeq, Number(res.latest_seq || 0));
          }
          toast('✓ Đã sinh ' + res.total + ' tem QR cánh!');
          renderDetailModal(res.tracking);
          await loadDashboard();
          if (me.actor && me.actor.role_code === 'viewer') {
            el('syncBadge').textContent = '👁 Chế độ Chỉ Xem (chờ Admin cấp quyền)';
          }
        } catch (err) { toast(err.message, true); }
      };
      window.__resolveIss = async function (issId, action) {
        var note = prompt('Ghi chú xử lý lỗi:', '') || '';
        try {
          var res = await api('/api/v1/workflow/issues/' + issId + '/resolve', { method: 'POST', body: { action: action, target_stage: 'panel_cut', note: note } });
          if (res.latest_seq !== undefined) {
            state.lastSeq = Math.max(state.lastSeq, Number(res.latest_seq || 0));
          }
          toast('✓ Đã xử lý lỗi!');
          renderDetailModal(res.tracking);
          await loadDashboard();
          if (me.actor && me.actor.role_code === 'viewer') {
            el('syncBadge').textContent = '👁 Chế độ Chỉ Xem (chờ Admin cấp quyền)';
          }
        } catch (err) { toast(err.message, true); }
      };

      async function pollDelta(force) {
        if (!state.session || state.deltaInFlight) return;
        if (document.hidden && !force) return;
        state.deltaInFlight = true;
        try {
          var res = await api('/api/v1/workflow/delta?since=' + state.lastSeq);
          state.lastSeq = Math.max(state.lastSeq, Number(res.latest_seq || 0));
          var evs = res.events || [];
          if (evs.length > 0) {
            el('syncBadge').textContent = 'Cập nhật: ' + evs[evs.length - 1].summary;
            if ('Notification' in window && Notification.permission === 'granted') {
              evs.forEach(function (e) {
                if (e.event_type === 'issue.reported' || e.event_type === 'order.sale_confirmed') {
                  new Notification('CHIN HUEI · Cảnh báo SX', { body: e.summary });
                }
              });
            }
            if (state.openOrderId && evs.some(function (e) { return Number(e.order_id) === Number(state.openOrderId) && e.event_type === 'order.deleted'; })) {
              window.__closeDetail();
              toast('Đơn hàng vừa bị xóa trên hệ thống.', true);
            }
            await loadDashboard();
          if (me.actor && me.actor.role_code === 'viewer') {
            el('syncBadge').textContent = '👁 Chế độ Chỉ Xem (chờ Admin cấp quyền)';
          }
            if (state.openOrderId && evs.some(function (e) { return Number(e.order_id) === Number(state.openOrderId); })) {
              await window.__openOrder(state.openOrderId);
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
            try { localStorage.setItem(SESSION_KEY, JSON.stringify(state.session)); } catch (e) {}
            if (window.__mnSyncNavLocks) window.__mnSyncNavLocks();
          }
          el('whoLabel').textContent = me.actor.full_name + ' (' + me.actor.role_code + ')';
          el('loginView').classList.add('hidden');
          el('appView').classList.remove('hidden');
          el('logoutBtn').classList.remove('hidden');

          var canTrack = !(me.actor.access && me.actor.access.track_view === false);
          if (!canTrack) {
            el('kpiGrid').innerHTML = '';
            el('syncBadge').textContent = 'Giới hạn quyền: ' + me.actor.role_code;
            el('ordersList').innerHTML =
              '<div class="order-card" style="cursor:default;border-color:#f59e0b;background:#fffbeb;">' +
                '<div style="font-weight:800;color:#b45309;font-size:14px;">🔒 Tài khoản chưa được cấp quyền xem Bảng Tiến Độ toàn xưởng</div>' +
                '<div style="margin-top:6px;color:#334155;font-size:13px;">Tài khoản <strong>' + esc(me.actor.account_id) + '</strong> hiện đang ở vai trò <code>' + esc(me.actor.role_code) + '</code>. Hãy liên hệ Quản trị viên tại <strong>/admin</strong> để nâng vai trò, hoặc chuyển sang tab <strong>Đặt Hàng</strong> phía trên.</div>' +
              '</div>';
            return;
          }

          await loadDashboard();
          if (me.actor && me.actor.role_code === 'viewer') {
            el('syncBadge').textContent = '👁 Chế độ Chỉ Xem (chờ Admin cấp quyền)';
          }
          if (state.pollTimer) clearInterval(state.pollTimer);
          state.pollTimer = setInterval(function () { pollDelta(false); }, 3000);
          if (!window.__mnTrackVisBound) {
            window.__mnTrackVisBound = true;
            document.addEventListener('visibilitychange', function () {
              if (!document.hidden && state.session) pollDelta(true);
            });
          }
        } catch (err) {
          if (state.pollTimer) { clearInterval(state.pollTimer); state.pollTimer = null; }
          state.session = null;
          localStorage.removeItem(SESSION_KEY);
          localStorage.removeItem('chinhuei_order_auth_v1');
          el('loginErr').textContent = err.message;
        }
      }

      el('loginForm').addEventListener('submit', async function (ev) {
        ev.preventDefault();
        try {
          var res = await fetch('/api/v1/auth/login', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ account_id: el('loginId').value.trim(), password: el('loginPass').value, machine_hwid: getHwid(), machine_name: 'Track Dashboard' })
          });
          var data = await res.json();
          if (!res.ok || !data.ok) throw new Error(data.error || 'Đăng nhập thất bại');
          data.machine_hwid = getHwid();
          state.session = data;
          localStorage.setItem(SESSION_KEY, JSON.stringify(data));
          await enterApp();
        } catch (err) { el('loginErr').textContent = err.message; }
      });

      el('logoutBtn').addEventListener('click', function () {
        if (state.pollTimer) { clearInterval(state.pollTimer); state.pollTimer = null; }
        localStorage.removeItem(SESSION_KEY);
        localStorage.removeItem('chinhuei_order_auth_v1');
        location.reload();
      });
      el('refreshBtn').addEventListener('click', function () { loadDashboard().then(function () { toast('Đã làm mới tiến độ'); }); });
      el('searchInput').addEventListener('input', function () { state.search = el('searchInput').value; renderDashboard(); });
      el('notifBtn').addEventListener('click', async function () {
        if ('Notification' in window) {
          var p = await Notification.requestPermission();
          toast(p === 'granted' ? '✓ Đã bật cảnh báo Desktop/Web!' : 'Trình duyệt chưa cấp quyền thông báo', p !== 'granted');
        }
      });

      if (state.session && state.session.proof) enterApp();
    })();
  </script>
</body>
</html>`;
