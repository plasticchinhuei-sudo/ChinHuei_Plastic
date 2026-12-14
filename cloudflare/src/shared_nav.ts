export const PINNED_TOP_NAV_CSS = `
    .mn-pinned-nav {
      position: sticky;
      top: 0;
      z-index: 1000;
      height: 50px;
      background: #0f172a;
      border-bottom: 2px solid #e10009;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    }
    .mn-pinned-nav-inner {
      max-width: 1200px;
      margin: 0 auto;
      height: 100%;
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 6px;
      padding: 6px 8px;
      align-items: center;
    }
    .mn-pinned-tab {
      height: 36px;
      border-radius: 9px;
      text-decoration: none;
      font-size: 13px;
      font-weight: 800;
      color: #cbd5e1;
      background: #1e293b;
      border: 1px solid #334155;
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 7px;
      white-space: nowrap;
      padding: 0 8px;
      transition: background 0.14s ease, color 0.14s ease, border-color 0.14s ease;
    }
    .mn-pinned-tab:hover {
      background: #334155;
      color: #ffffff;
    }
    .mn-pinned-tab.active {
      background: #e10009;
      border-color: #ff4d54;
      color: #ffffff;
      box-shadow: 0 2px 8px rgba(225, 0, 9, 0.35);
    }
    .mn-pinned-tab svg {
      width: 16px;
      height: 16px;
      flex-shrink: 0;
    }
    @media (max-width: 420px) {
      .mn-pinned-tab {
        font-size: 12px;
        gap: 5px;
        padding: 0 4px;
      }
      .mn-pinned-tab svg {
        width: 15px;
        height: 15px;
      }
    }
    @media print {
      .mn-pinned-nav {
        display: none !important;
      }
    }
`;

export function renderPinnedTopNav(active: 'orders' | 'qr' | 'track'): string {
  const cls = (key: 'orders' | 'qr' | 'track') =>
    active === key ? 'mn-pinned-tab active' : 'mn-pinned-tab';
  const aria = (key: 'orders' | 'qr' | 'track') =>
    active === key ? ' aria-current="page"' : '';

  return `<nav class="mn-pinned-nav no-print" aria-label="Điều hướng chính">
    <div class="mn-pinned-nav-inner">
      <a class="${cls('orders')}" href="/orders"${aria('orders')}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M9 5H7a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-2" />
          <rect x="9" y="3" width="6" height="4" rx="1" />
          <path d="M9 12h6" />
          <path d="M9 16h4" />
        </svg>
        <span>Đặt Hàng</span>
      </a>
      <a class="${cls('qr')}" href="/m" data-mn-nav="qr"${aria('qr')}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3 7V5a2 2 0 0 1 2-2h2" />
          <path d="M17 3h2a2 2 0 0 1 2 2v2" />
          <path d="M21 17v2a2 2 0 0 1-2 2h-2" />
          <path d="M7 21H5a2 2 0 0 1-2-2v-2" />
          <rect x="7" y="7" width="4" height="4" rx="0.5" />
          <rect x="13" y="7" width="4" height="4" rx="0.5" />
          <rect x="7" y="13" width="4" height="4" rx="0.5" />
          <path d="M13 13h4v4h-4" />
        </svg>
        <span>Check QR<span class="mn-nav-lock"></span></span>
      </a>
      <a class="${cls('track')}" href="/track" data-mn-nav="track"${aria('track')}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M3 3v18h18" />
          <rect x="7" y="11" width="3" height="7" rx="0.5" />
          <rect x="12" y="7" width="3" height="11" rx="0.5" />
          <rect x="17" y="13" width="3" height="5" rx="0.5" />
        </svg>
        <span>Tiến Độ<span class="mn-nav-lock"></span></span>
      </a>
    </div>
  </nav>
  <script>
    window.__mnSyncNavLocks = function () {
      try {
        var s = JSON.parse(localStorage.getItem('chinhuei_account_session_v1') || 'null');
        var acc = s && s.access ? s.access : null;
        var qrLock = document.querySelector('[data-mn-nav="qr"] .mn-nav-lock');
        var trkLock = document.querySelector('[data-mn-nav="track"] .mn-nav-lock');
        if (qrLock) qrLock.textContent = (acc && acc.qr_scan === false) ? ' 🔒' : '';
        if (trkLock) trkLock.textContent = (acc && acc.track_view === false) ? ' 🔒' : '';
      } catch (e) {}
    };
    window.__mnSyncNavLocks();
  </script>`;
}
