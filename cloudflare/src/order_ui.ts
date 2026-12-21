import { PINNED_TOP_NAV_CSS, renderPinnedTopNav } from './shared_nav';
import { ORDER_XLSX_CLIENT_JS } from './xlsx_export';

export const ORDER_HTML = `<!DOCTYPE html>
<html lang="vi">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>CHIN HUEI® — Đặt Hàng Cửa Nhựa Composite</title>
  <link rel="preconnect" href="https://fonts.googleapis.com" />
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
  <link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=Montserrat:wght@400;500;600;700;800&display=swap" rel="stylesheet" />
  <style>
    :root {
      --primary: #e10009;
      --primary-dark: #b80007;
      --alert: #b20000;
      --primary-soft: #f9f0f0;
      --primary-border: rgba(225, 0, 9, 0.35);
      --secondary: #33449c;
      --secondary-dark: #25337a;
      --secondary-soft: #eef1fa;
      --bg: #f8f8f8;
      --surface: #ffffff;
      --surface-sub: #f5f5f5;
      --surface-muted: #efefef;
      --border: #e1e1e1;
      --border-light: #ececec;
      --border-input: #dddddd;
      --heading: #262626;
      --ink: #404040;
      --label: #222222;
      --muted: #646464;
      --nav-bg: #4b4f54;
      --footer-bg: #7e8387;
      --footer-ink: #f1f1f1;
      --success: #7a9c59;
      --shadow: 0 2px 16px rgba(0, 0, 0, 0.05);
    }

    body.dark-theme {
      --primary: #e10009;
      --primary-dark: #b80007;
      --alert: #ef4444;
      --primary-soft: rgba(225, 0, 9, 0.14);
      --primary-border: rgba(225, 0, 9, 0.48);
      --secondary: #4f63cc;
      --secondary-dark: #3b4db3;
      --secondary-soft: rgba(79, 99, 204, 0.18);
      --bg: #121417;
      --surface: #1b1e23;
      --surface-sub: #23272e;
      --surface-muted: #2a2f38;
      --border: #323842;
      --border-light: #2d323b;
      --border-input: #3e4552;
      --heading: #f5f6f8;
      --ink: #e2e5ea;
      --label: #e5e7eb;
      --muted: #9ca3af;
      --nav-bg: #1e2228;
      --footer-bg: #181b20;
      --footer-ink: #d1d5db;
      --shadow: 0 12px 30px rgba(0, 0, 0, 0.35);
    }

    * { box-sizing: border-box; }
    html, body { margin: 0; padding: 0; }
    body {
      min-height: 100vh;
      display: flex;
      flex-direction: column;
      background: var(--bg);
      color: var(--ink);
      font-family: 'Inter', 'Montserrat', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
      font-size: 14px;
      line-height: 1.5;
      -webkit-font-smoothing: antialiased;
    }

    /* Official ChinHuei Masthead & Navbar */
    .ch-masthead {
      background: #ffffff;
      border-bottom: 1px solid #ececec;
    }
    body.dark-theme .ch-masthead {
      background: #16181d;
      border-bottom-color: #2c313a;
    }
    .ch-masthead-inner {
      max-width: 1480px;
      margin: 0 auto;
      padding: 6px 14px;
      min-height: 48px;
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
      flex-wrap: wrap;
    }
    .ch-brand-lockup {
      display: inline-flex;
      align-items: center;
      gap: 12px;
      text-decoration: none;
    }
    .ch-brand-wordmark {
      font-family: Georgia, "Times New Roman", serif;
      font-size: 23px;
      font-weight: 700;
      color: #e10009;
      letter-spacing: 0.03em;
      line-height: 1.05;
    }
    .ch-brand-wordmark sup {
      font-size: 11px;
      vertical-align: super;
    }
    .ch-brand-slogan {
      font-family: Georgia, "Times New Roman", serif;
      font-size: 12.5px;
      font-weight: 600;
      color: #33449c;
      margin-top: 2px;
    }
    body.dark-theme .ch-brand-slogan {
      color: #93a8ff;
    }

    .ch-mast-right {
      display: flex;
      align-items: center;
      gap: 10px;
      flex-wrap: wrap;
    }
    .sys-tag {
      font-family: 'Montserrat', sans-serif;
      font-size: 11px;
      font-weight: 700;
      letter-spacing: 0.06em;
      color: var(--muted);
      text-transform: uppercase;
      white-space: nowrap;
    }
    .pill-btn {
      display: inline-flex;
      align-items: center;
      gap: 7px;
      height: 32px;
      padding: 0 12px;
      border-radius: 999px;
      border: 1px solid var(--border);
      background: var(--surface-sub);
      color: var(--heading);
      font-family: 'Montserrat', sans-serif;
      font-size: 11.5px;
      font-weight: 700;
      letter-spacing: 0.03em;
      text-transform: uppercase;
      cursor: pointer;
      white-space: nowrap;
    }
    .pill-btn:hover {
      border-color: var(--primary);
      color: var(--primary);
    }
    .pill-dot {
      width: 9px;
      height: 9px;
      border-radius: 50%;
      background: var(--primary);
    }

    .ch-navbar {
      background: var(--nav-bg);
      min-height: 36px;
    }
    .ch-navbar-inner {
      max-width: 1480px;
      margin: 0 auto;
      padding: 0 14px;
      display: flex;
      align-items: stretch;
      justify-content: space-between;
      flex-wrap: wrap;
      gap: 4px;
    }
    .ch-nav-group {
      display: flex;
      align-items: stretch;
      flex-wrap: wrap;
    }
    .ch-nav-item {
      display: inline-flex;
      align-items: center;
      padding: 0 14px;
      min-height: 36px;
      border: none;
      background: transparent;
      color: rgba(255, 255, 255, 0.88);
      font-family: 'Montserrat', sans-serif;
      font-size: 12px;
      font-weight: 700;
      letter-spacing: 0.02em;
      text-transform: uppercase;
      text-decoration: none;
      cursor: pointer;
      white-space: nowrap;
    }
    .ch-nav-item:hover,
    .ch-nav-item.active {
      background: #e10009;
      color: #ffffff;
    }

    /* Main App Container */
    .app {
      width: 100%;
      max-width: 1480px;
      margin: 0 auto;
      padding: 10px 12px 24px;
      display: flex;
      flex-direction: column;
      gap: 10px;
      flex: 1;
    }

    .input-zone {
      display: flex;
      flex-direction: column;
      gap: 10px;
    }
    .input-card {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 6px;
      box-shadow: var(--shadow);
      padding: 10px 14px;
      display: flex;
      flex-direction: column;
      gap: 8px;
    }
    .input-card-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      flex-wrap: wrap;
      gap: 8px;
      padding-bottom: 6px;
      border-bottom: 1px solid var(--border-light);
    }
    .input-card-title {
      font-family: 'Montserrat', sans-serif;
      font-size: 12px;
      font-weight: 700;
      color: var(--secondary);
      text-transform: uppercase;
      letter-spacing: 0.02em;
      display: inline-flex;
      align-items: center;
      gap: 8px;
    }
    .input-grid-5 {
      display: grid;
      grid-template-columns: repeat(5, minmax(0, 1fr));
      gap: 8px;
      align-items: end;
    }
    .editor-grid {
      display: grid;
      grid-template-columns: 1.85fr 1.1fr 0.85fr 0.85fr 0.85fr 0.75fr;
      gap: 8px;
      align-items: end;
    }
    .editor-grid-sub {
      display: grid;
      grid-template-columns: 1.4fr 1.2fr 1.2fr 0.95fr 0.95fr;
      gap: 8px;
      align-items: end;
    }
    .field-group {
      display: flex;
      flex-direction: column;
      gap: 3px;
      min-width: 0;
    }
    .field-lbl {
      font-size: 11px;
      font-weight: 700;
      color: var(--label);
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .field-ctrl {
      height: 32px;
      border-radius: 3px;
      border: 1px solid var(--border-input);
      background: var(--surface);
      color: var(--heading);
      padding: 0 8px;
      font-family: inherit;
      font-size: 12.5px;
      font-weight: 500;
      outline: none;
      width: 100%;
      min-width: 0;
    }
    body.dark-theme .field-ctrl {
      background: #14171c;
      color: #f3f4f6;
    }
    .field-ctrl:focus {
      border-color: var(--secondary);
      box-shadow: 0 0 0 2px rgba(51, 68, 156, 0.14);
    }
    .field-ctrl-red {
      color: #ff0000 !important;
      font-weight: 700;
    }
    .field-ctrl-blue {
      color: #0000ff !important;
      font-weight: 700;
    }
    .field-inline-pick {
      display: flex;
      align-items: center;
      gap: 4px;
      min-width: 0;
    }
    .pick-tag-btn {
      height: 32px;
      padding: 0 9px;
      border-radius: 3px;
      border: 1px solid #cbd5e1;
      background: #f8fafc;
      color: #1e3989;
      font-family: 'Montserrat', sans-serif;
      font-size: 10.5px;
      font-weight: 700;
      cursor: pointer;
      white-space: nowrap;
      flex-shrink: 0;
      display: inline-flex;
      align-items: center;
      gap: 5px;
    }
    .pick-tag-btn:hover {
      background: #23466d;
      color: #ffffff;
      border-color: #10365d;
    }
    .adv-toggle-box {
      border: 1px dashed var(--border);
      border-radius: 4px;
      background: var(--surface-sub);
      padding: 6px 10px;
    }
    .adv-toggle-box summary {
      cursor: pointer;
      font-family: 'Montserrat', sans-serif;
      font-size: 11px;
      font-weight: 700;
      color: var(--secondary);
      user-select: none;
    }
    .adv-body {
      margin-top: 8px;
      display: flex;
      flex-direction: column;
      gap: 8px;
    }
    .adv-tech-grid {
      display: grid;
      grid-template-columns: repeat(6, minmax(0, 1fr));
      gap: 8px;
      align-items: end;
    }
    .adv-sig-grid {
      display: grid;
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 8px;
      align-items: end;
    }
    .editor-preview-bar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      flex-wrap: wrap;
      gap: 8px;
      padding: 7px 10px;
      border-radius: 4px;
      background: #f0f5f8;
      border: 1px solid #ccd6e0;
    }
    body.dark-theme .editor-preview-bar {
      background: #1e2430;
      border-color: #334155;
    }
    .ed-live-spec {
      font-size: 12px;
      font-weight: 700;
      color: #1b4486;
    }
    body.dark-theme .ed-live-spec {
      color: #93c5fd;
    }
    .ed-mode-badge {
      display: inline-flex;
      align-items: center;
      padding: 2px 8px;
      border-radius: 3px;
      font-size: 10.5px;
      font-weight: 700;
      background: var(--secondary-soft);
      color: var(--secondary);
    }
    .ed-mode-badge.editing {
      background: #fffbeb;
      color: #b45309;
      border: 1px solid #f59e0b;
    }
    .ed-actions-row {
      display: flex;
      align-items: center;
      flex-wrap: wrap;
      gap: 6px;
    }

    .excel-ribbon {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 6px;
      box-shadow: var(--shadow);
      padding: 10px 14px;
      display: flex;
      flex-direction: column;
      gap: 8px;
    }
    .ribbon-top {
      display: flex;
      align-items: center;
      justify-content: space-between;
      flex-wrap: wrap;
      gap: 8px;
    }
    .ribbon-actions {
      display: flex;
      align-items: center;
      flex-wrap: wrap;
      gap: 7px;
    }
    .ribbon-btn {
      height: 34px;
      padding: 0 13px;
      border-radius: 2px;
      border: 1px solid var(--border-input);
      background: var(--surface-muted);
      color: var(--heading);
      font-family: 'Montserrat', sans-serif;
      font-size: 11.8px;
      font-weight: 700;
      letter-spacing: 0.02em;
      text-transform: uppercase;
      cursor: pointer;
      white-space: nowrap;
    }
    .ribbon-btn:hover {
      background: #e10009;
      border-color: #e10009;
      color: #ffffff;
    }
    .ribbon-btn-navy {
      background: #23466d;
      border-color: #10365d;
      color: #ffffff;
    }
    .ribbon-btn-navy:hover {
      background: #10365d;
      border-color: #10365d;
    }
    .ribbon-btn-red {
      background: #e10009;
      border-color: #b80007;
      color: #ffffff;
    }
    .ribbon-btn-red:hover {
      background: #b80007;
    }
    .ribbon-btn-red:disabled {
      opacity: 0.6;
      cursor: wait;
    }
    .ribbon-btn-danger {
      background: var(--surface);
      border-color: rgba(178, 0, 0, 0.35);
      color: var(--alert);
    }
    .ribbon-btn-danger:hover {
      background: #b20000;
      border-color: #b20000;
      color: #ffffff;
    }

    .edit-banner {
      display: none;
      align-items: center;
      gap: 8px;
      padding: 4px 10px;
      border-radius: 3px;
      background: var(--primary-soft);
      border: 1px solid var(--primary-border);
      font-size: 12px;
      font-weight: 700;
      color: var(--primary);
    }
    .edit-banner.show { display: inline-flex; }

    .mini-btn {
      height: 30px;
      padding: 0 10px;
      border-radius: 2px;
      border: 1px solid var(--border-input);
      background: var(--surface-muted);
      color: var(--heading);
      font-family: 'Montserrat', sans-serif;
      font-size: 11px;
      font-weight: 700;
      text-transform: uppercase;
      cursor: pointer;
      white-space: nowrap;
    }
    .mini-btn:hover {
      background: #e10009;
      border-color: #e10009;
      color: #ffffff;
    }
    .ctrl, select.ctrl, button.ctrl-btn {
      width: 100%;
      height: 36px;
      border-radius: 2px;
      border: 1px solid var(--border-input);
      background: var(--surface);
      color: var(--heading);
      padding: 0 10px;
      font-family: 'Inter', sans-serif;
      font-size: 13px;
      font-weight: 500;
      outline: none;
    }
    body.dark-theme .ctrl,
    body.dark-theme select.ctrl,
    body.dark-theme button.ctrl-btn {
      background: #14171c;
    }
    .ctrl:focus, select.ctrl:focus {
      border-color: var(--secondary);
      box-shadow: 0 0 0 2px rgba(51, 68, 156, 0.14);
    }
    .field {
      display: flex;
      flex-direction: column;
      gap: 5px;
      min-width: 0;
    }
    .field label {
      font-family: 'Montserrat', sans-serif;
      font-size: 11px;
      font-weight: 700;
      text-transform: uppercase;
      color: var(--label);
    }
    .btn-primary-red {
      height: 38px;
      padding: 0 18px;
      border-radius: 2px;
      border: 1px solid rgba(0, 0, 0, 0.08);
      background: #e10009;
      color: #ffffff;
      font-family: 'Montserrat', sans-serif;
      font-size: 13px;
      font-weight: 700;
      text-transform: uppercase;
      cursor: pointer;
    }
    .btn-primary-red:hover { background: #b80007; }

    .note {
      font-size: 12px;
      color: var(--muted);
    }
    .status-bar {
      display: none;
      padding: 8px 11px;
      border-radius: 3px;
      font-size: 12.5px;
      font-weight: 600;
      border: 1px solid var(--border);
      background: var(--surface-sub);
    }
    .status-bar.show { display: block; }
    .status-bar.ok {
      border-color: rgba(122, 156, 89, 0.55);
      background: rgba(122, 156, 89, 0.14);
      color: #166534;
    }
    body.dark-theme .status-bar.ok { color: #86efac; }
    .status-bar.err {
      border-color: rgba(225, 0, 9, 0.45);
      background: var(--primary-soft);
      color: #b20000;
    }
    body.dark-theme .status-bar.err { color: #fca5a5; }

    /* Unified 15-Column Factory Excel Sheet (B..P) */
    .sheet-frame {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: 4px;
      box-shadow: var(--shadow);
      padding: 6px;
    }
    .sheet-wrap {
      width: 100%;
      overflow-x: auto;
      display: flex;
      justify-content: center;
    }
    .sheet {
      width: 100%;
      min-width: 1260px;
      background: #ffffff;
      color: #1f2937;
      padding: 6px;
      font-family: Arial, 'Roboto', 'Inter', sans-serif;
    }
    .num-tab { font-variant-numeric: tabular-nums; }

    table.excel-sheet {
      width: 100%;
      table-layout: fixed;
      border-collapse: collapse;
      border: none;
      background: #ffffff;
      color: #111827;
      font-size: 11.5px;
    }
    table.excel-sheet td,
    table.excel-sheet th {
      border: 1px solid #d4dde6;
      padding: 2px 4px;
      vertical-align: middle;
      overflow: hidden;
    }
    .ex-banner-left {
      background: #10365d !important;
      color: #ffffff !important;
      font-weight: 700;
      font-size: 13px;
      line-height: 1.15;
      text-align: center;
      white-space: nowrap;
      height: 28px;
      padding: 3px 6px !important;
      border: 1px solid #10365d !important;
      border-right: 1px solid #ffffff !important;
    }
    .ex-banner-right {
      background: #2b4b7d !important;
      color: #ffffff !important;
      font-weight: 700;
      font-size: 16px;
      letter-spacing: 0.02em;
      text-align: center;
      white-space: nowrap;
      height: 28px;
      padding: 3px 10px !important;
      border: 1px solid #2b4b7d !important;
      border-left: 1px solid #ffffff !important;
    }
    tr.ex-spacer td.ex-spacer-cell {
      height: 14px;
      padding: 0 !important;
      background: #ffffff !important;
      border: none !important;
    }
    .ex-sec-bar {
      background: #1b365d !important;
      color: #ffffff !important;
      font-weight: 700;
      font-size: 11.5px;
      letter-spacing: 0.01em;
      text-align: left;
      height: 22px;
      padding: 2px 8px !important;
      border: 1px solid #1b365d !important;
    }
    .ex-lbl {
      background: #f0f5f8 !important;
      color: #1e3989 !important;
      font-weight: 700;
      font-size: 11px;
      white-space: nowrap;
      height: 22px;
      padding: 1px 6px !important;
    }
    .ex-lbl-sm {
      background: #f0f5f8 !important;
      color: #1e3989 !important;
      font-weight: 700;
      font-size: 10.5px;
      white-space: nowrap;
      height: 20px;
      padding: 1px 6px !important;
    }
    .ex-lbl-blank {
      background: #f0f5f8 !important;
      height: 20px;
      padding: 0 !important;
    }
    .ex-val-blue {
      background: #edf2f9 !important;
      color: #26334c !important;
      height: 22px;
      padding: 1px 5px !important;
    }
    .ex-val-white {
      background: #ffffff !important;
      height: 22px;
      padding: 1px 5px !important;
    }
    .ex-sum-top {
      font-size: 14px;
      font-weight: 700;
      color: #26334c !important;
      text-align: left;
      padding-left: 6px !important;
    }
    .ex-disp-cust {
      font-size: 13.5px;
      font-weight: 700;
      color: #26334c !important;
      text-align: left;
      white-space: nowrap;
    }
    .ex-disp-red {
      font-size: 12px;
      font-weight: 700;
      color: #ff0000 !important;
      text-align: left;
      white-space: nowrap;
    }
    .ex-disp-date {
      font-size: 13.5px;
      font-weight: 700;
      text-align: center;
      color: #111827 !important;
      white-space: nowrap;
    }
    .ex-deliv-cell {
      padding: 1px 6px !important;
    }
    .ex-deliv-wrap {
      display: flex;
      align-items: center;
      gap: 5px;
      white-space: nowrap;
    }
    .ex-deliv-lbl {
      color: #0000ff;
      font-size: 12.5px;
      font-weight: 700;
      white-space: nowrap;
    }
    .ex-disp-blue {
      color: #0000ff !important;
      font-size: 12.5px;
      font-weight: 700;
      white-space: nowrap;
    }
    .ex-disp-center {
      text-align: center;
      font-size: 11.5px;
      font-weight: 600;
      color: #111827;
    }

    .ex-tech-row td {
      height: 20px;
      padding: 1px 4px !important;
    }
    .ex-tech-stt {
      text-align: center;
      font-size: 10.5px;
      color: #111827;
      background: #ffffff;
    }
    .ex-tech-name {
      text-align: right;
      font-weight: 700;
      font-size: 11px;
      color: #144c99;
      padding-right: 8px !important;
      background: #ffffff;
      white-space: nowrap;
    }
    .ex-tech-name.ex-red { color: #ff0000 !important; }
    .ex-tech-val {
      text-align: center;
      font-size: 11.5px;
      font-weight: 700;
      color: #1e3989;
      background: #ffffff;
    }
    .ex-tech-val.ex-red { color: #ff0000 !important; }
    .ex-tech-unit {
      text-align: center;
      font-style: italic;
      font-size: 10.5px;
      color: #667284;
      background: #ffffff;
    }
    .ex-tech-desc {
      text-align: left;
      font-style: italic;
      font-size: 10px;
      color: #667284;
      background: #ffffff;
      white-space: nowrap;
    }
    .ex-formula-cell {
      background: #ffffff;
      font-weight: 700;
      font-size: 10.5px;
      color: #111827;
      padding-left: 6px !important;
      white-space: nowrap;
    }

    /* R12-R13 Header rows */
    tr.ex-tbl-head th {
      background: #23466d !important;
      color: #ffffff !important;
      font-weight: 700;
      font-size: 10px;
      line-height: 1.15;
      text-align: center;
      padding: 3px 3px !important;
      border: 1px solid #8da4be !important;
      text-transform: none;
    }
    tr.ex-tbl-head-top th { height: 22px; }
    tr.ex-tbl-head-sub th { height: 28px; }

    /* Fixed Read-Only Display Rows (R14+, click to edit in Zone 1 Card B) */
    #orderBody tr.ex-data-row {
      cursor: pointer;
    }
    #orderBody tr.ex-data-row td {
      height: 40px;
      padding: 2px 5px;
      background: #ffffff;
      border: 1px solid #d4dde6;
      color: #111827;
    }
    #orderBody tr.ex-data-row:first-child td.ex-cell-door {
      background: #fff2cc;
      font-weight: 700;
    }
    #orderBody tr.ex-data-row:nth-child(n+2) td.ex-cell-door {
      background: #f2f2f2;
      font-weight: 400;
    }
    #orderBody tr.ex-data-row:hover td:not(.ex-cell-door) {
      background: #f0f7ff;
    }
    #orderBody tr.ex-data-row.is-selected td:not(.ex-cell-door) {
      background: #eff6ff;
    }
    #orderBody tr.ex-data-row.is-selected td:first-child {
      box-shadow: inset 3px 0 0 #2563eb;
      font-weight: 700;
      color: #1d4ed8;
    }
    .ex-cell-stt {
      text-align: center;
      font-size: 10.5px;
      font-weight: 400;
      color: #333333;
    }
    .ex-cell-door {
      font-size: 11.5px;
      text-align: left;
      color: #111827;
      white-space: normal;
      line-height: 1.2;
    }
    .ex-num-lg {
      font-size: 16.5px;
      font-weight: 700;
      text-align: right;
      color: #111827;
      padding-right: 6px !important;
    }
    .ex-color-cell {
      font-size: 13.5px;
      font-weight: 700;
      text-align: center;
      color: #111827;
    }
    .ex-qty-cell {
      font-size: 14.5px;
      font-weight: 700;
      text-align: center;
      color: #111827;
    }
    .ex-dir-cell {
      font-size: 10.5px;
      font-weight: 700;
      line-height: 1.15;
      text-align: center;
      color: #111827;
      white-space: normal;
      text-transform: uppercase;
    }
    .ex-lock-red {
      color: #ff0000 !important;
      font-weight: 700;
      font-size: 10.5px;
      text-align: center;
      white-space: normal;
      line-height: 1.15;
    }
    .ex-mat-navy {
      color: #1b4486 !important;
      font-weight: 700;
      font-size: 10.5px;
      text-align: center;
      white-space: nowrap;
    }
    .ex-frame-cell {
      font-size: 16.5px;
      font-weight: 700;
      text-align: center;
      color: #111827;
    }
    .ex-frame-cell.is-ov {
      background: #fffbeb !important;
      color: #b45309 !important;
    }
    .mini-swatch {
      width: 12px;
      height: 12px;
      border-radius: 2px;
      border: 1px solid rgba(0, 0, 0, 0.25);
      display: inline-block;
      flex-shrink: 0;
    }

    /* Total row (R27) */
    tr.ex-total-row td {
      background: #f0f5f8 !important;
      border-top: 1px solid #10365d !important;
      border-bottom: 2px solid #10365d !important;
      padding: 4px 6px !important;
    }
    .ex-total-lbl {
      text-align: right;
      font-weight: 700;
      font-size: 11.5px;
      color: #111827;
      padding-right: 12px !important;
    }
    .ex-total-qty {
      text-align: center;
      font-weight: 700;
      font-size: 15px;
      color: #1e3989 !important;
    }

    /* Section IV (R29-R31) */
    .ex-draw-cell {
      background: #f8f9fb !important;
      border-bottom: 2px solid #10365d !important;
      padding: 8px 12px !important;
      color: #465469;
      font-size: 11px;
      font-weight: 700;
      font-style: italic;
      text-align: center;
      line-height: 1.35;
    }

    /* Signatures Box (R33-R37) */
    .ex-sig-head {
      background: #23466d !important;
      color: #ffffff !important;
      font-weight: 700;
      font-size: 10.5px;
      text-align: center;
      padding: 4px 6px !important;
      border: 1px solid #10365d !important;
    }
    .ex-sig-sub {
      background: #f8f9fb !important;
      color: #63748a !important;
      font-style: italic;
      font-size: 10px;
      text-align: center;
      padding: 3px 6px !important;
    }
    .ex-sig-box {
      background: #ffffff !important;
      height: 44px;
    }
    .ex-sig-name {
      background: #f0f5f8 !important;
      padding: 4px 6px !important;
      text-align: center;
      font-size: 11px;
      font-weight: 700;
      color: #1e293a;
    }
    .ex-commit-cell {
      background: #f8f9fb !important;
      color: #63748a !important;
      font-style: italic;
      font-size: 10px;
      text-align: center;
      padding: 4px 8px !important;
      border-bottom: 2px solid #10365d !important;
    }

    /* Corporate Footer matching chinhueiplastic.com.vn */
    .ch-footer {
      background: var(--footer-bg);
      color: var(--footer-ink);
      padding: 10px 14px;
      font-size: 12px;
    }
    .ch-footer-inner {
      max-width: 1480px;
      margin: 0 auto;
      display: flex;
      align-items: center;
      justify-content: space-between;
      flex-wrap: wrap;
      gap: 10px;
    }
    .ch-footer-brand {
      display: inline-flex;
      align-items: center;
      gap: 10px;
      font-weight: 600;
    }

    /* Modals (Zero backdrop-filter blur) */
    .modal-backdrop {
      display: none;
      position: fixed;
      inset: 0;
      z-index: 60;
      background: rgba(15, 18, 24, 0.72);
      padding: 20px;
      align-items: center;
      justify-content: center;
    }
    .modal-backdrop.open { display: flex; }
    .modal-card {
      width: 100%;
      max-width: 980px;
      max-height: 88vh;
      background: var(--surface);
      color: var(--ink);
      border: 1px solid var(--border);
      border-radius: 8px;
      box-shadow: 0 24px 60px rgba(0, 0, 0, 0.35);
      display: flex;
      flex-direction: column;
      overflow: hidden;
    }
    .modal-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 13px 18px;
      border-bottom: 1px solid var(--border);
      background: var(--surface-sub);
    }
    .modal-title {
      margin: 0;
      font-family: 'Montserrat', sans-serif;
      font-size: 15px;
      font-weight: 700;
      letter-spacing: 0.02em;
      text-transform: uppercase;
      color: var(--primary);
    }
    .modal-close {
      width: 30px;
      height: 30px;
      border-radius: 2px;
      border: 1px solid var(--border-input);
      background: var(--surface);
      color: var(--heading);
      font-size: 18px;
      line-height: 1;
      cursor: pointer;
    }
    .modal-close:hover { background: #e10009; color: #ffffff; border-color: #e10009; }

    .modal-split {
      display: grid;
      grid-template-columns: 220px 1fr;
      min-height: 420px;
      max-height: calc(88vh - 58px);
    }
    .modal-sidebar {
      border-right: 1px solid var(--border);
      background: var(--surface-sub);
      padding: 12px;
      display: flex;
      flex-direction: column;
      gap: 6px;
      overflow-y: auto;
    }
    .side-title {
      font-family: 'Montserrat', sans-serif;
      font-size: 10.5px;
      font-weight: 700;
      letter-spacing: 0.05em;
      color: var(--muted);
      text-transform: uppercase;
      margin-bottom: 3px;
    }
    .cat-btn {
      width: 100%;
      text-align: left;
      padding: 8px 10px;
      border-radius: 4px;
      border: 1px solid transparent;
      background: transparent;
      color: var(--heading);
      font-family: 'Montserrat', sans-serif;
      font-size: 12px;
      font-weight: 600;
      cursor: pointer;
    }
    .cat-btn:hover { background: var(--secondary-soft); color: var(--secondary); }
    .cat-btn.active {
      border-color: var(--secondary);
      background: var(--secondary);
      color: #ffffff;
    }
    .modal-main {
      padding: 14px 16px;
      overflow-y: auto;
      display: flex;
      flex-direction: column;
      gap: 12px;
    }
    .swatch-grid {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(126px, 1fr));
      gap: 10px;
    }
    .swatch-card {
      border: 1px solid var(--border);
      border-radius: 8px;
      background: var(--surface);
      padding: 8px;
      cursor: pointer;
      text-align: center;
      color: var(--ink);
      font-family: inherit;
    }
    .swatch-card:hover, .swatch-card.selected {
      border-color: #e10009;
      box-shadow: 0 0 0 2px rgba(225, 0, 9, 0.22);
    }
    .swatch-box {
      height: 68px;
      border-radius: 4px;
      border: 1px solid rgba(0, 0, 0, 0.12);
      margin-bottom: 6px;
    }
    .swatch-code { font-family: 'Montserrat', sans-serif; font-size: 12px; font-weight: 700; color: var(--heading); }
    .swatch-name { font-size: 11px; color: var(--muted); margin-top: 2px; }

    .door-grid {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
      gap: 10px;
    }
    .door-card {
      border: 1px solid var(--border);
      border-radius: 8px;
      background: var(--surface);
      padding: 10px;
      cursor: pointer;
      text-align: center;
      color: var(--ink);
      font-family: inherit;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 5px;
    }
    .door-card:hover {
      border-color: #e10009;
      box-shadow: 0 4px 14px rgba(0, 0, 0, 0.08);
    }
    .door-svg-box {
      width: 58px;
      height: 86px;
      display: flex;
      align-items: center;
      justify-content: center;
    }
    .door-card-code { font-family: 'Montserrat', sans-serif; font-size: 12px; font-weight: 700; color: var(--heading); word-break: break-word; }
    .door-card-desc { font-size: 11px; color: var(--muted); }
    .door-card-price { font-size: 12px; font-weight: 700; color: var(--primary); }

    .orders-body {
      padding: 16px 18px;
      overflow-y: auto;
      display: flex;
      flex-direction: column;
      gap: 12px;
      max-height: calc(88vh - 58px);
    }
    .login-box {
      max-width: 440px;
      margin: 12px auto;
      width: 100%;
      background: var(--surface-sub);
      border: 1px solid var(--border);
      border-radius: 8px;
      padding: 18px;
      display: flex;
      flex-direction: column;
      gap: 10px;
    }
    .orders-toolbar {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 8px;
      justify-content: space-between;
    }
    .order-list-item {
      border: 1px solid var(--border);
      border-radius: 8px;
      background: var(--surface-sub);
      padding: 10px 12px;
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
    }
    .order-item-title { font-family: 'Montserrat', sans-serif; font-weight: 700; color: var(--secondary); font-size: 13px; }
    .order-item-sub { font-size: 12px; color: var(--muted); margin-top: 2px; }
    .order-item-right {
      display: flex;
      align-items: center;
      flex-wrap: wrap;
      gap: 7px;
    }
    .link-muted { color: var(--secondary); font-size: 12px; text-decoration: none; font-weight: 700; }
    .link-muted:hover { color: var(--primary); text-decoration: underline; }

    @media (max-width: 980px) {
      .sys-tag { display: none; }
      .input-grid-5, .editor-grid, .editor-grid-sub, .adv-tech-grid {
        grid-template-columns: repeat(2, minmax(0, 1fr));
      }
      .adv-sig-grid {
        grid-template-columns: 1fr;
      }
    }
    @media (max-width: 700px) {
      .modal-split { grid-template-columns: 1fr; }
      .modal-sidebar {
        border-right: none;
        border-bottom: 1px solid var(--border);
        flex-direction: row;
        flex-wrap: wrap;
      }
      .cat-btn { width: auto; }
      .ch-nav-item { padding: 0 10px; font-size: 11.5px; min-height: 42px; }
    }
    @media (max-width: 480px) {
      .ch-masthead-inner { padding: 10px 12px; }
      .ch-brand-wordmark { font-size: 19px; }
      .ch-brand-slogan { font-size: 11px; }
      .app { padding: 10px 8px 20px; }
      .excel-ribbon, .input-card { padding: 9px 10px; }
      .ribbon-actions > button { flex: 1 1 46%; }
      .input-grid-5, .editor-grid, .editor-grid-sub, .adv-tech-grid {
        grid-template-columns: 1fr;
      }
    }

    @page { size: A4 landscape; margin: 6mm; }
    @media print {
      body { background: #ffffff !important; color: #000000 !important; }
      .ch-masthead, .ch-navbar, .ch-footer, .input-zone, .excel-ribbon, .modal-backdrop, .no-print { display: none !important; }
      .app { max-width: none; padding: 0; margin: 0; }
      .sheet-frame { border: none; box-shadow: none; padding: 0; background: #ffffff; }
      .sheet-wrap { overflow: visible; }
      .sheet {
        width: 100%;
        min-width: 0;
        box-shadow: none;
        border: none;
        padding: 0;
      }
      table.excel-sheet { font-size: 9.5px; }
      tr.ex-tbl-head th { font-size: 8.5px; padding: 3px 2px !important; }
      #orderBody tr.ex-data-row td { height: 30px; padding: 2px 3px; }
      #orderBody tr.ex-data-row.is-selected td:not(.ex-cell-door) { background: #ffffff !important; }
      #orderBody tr.ex-data-row.is-selected td:first-child { box-shadow: none !important; color: #333333 !important; font-weight: 400 !important; }
      .ex-num-lg, .ex-frame-cell { font-size: 12px; }
    }
${PINNED_TOP_NAV_CSS}
  </style>
</head>
<body>
${renderPinnedTopNav('orders')}
  <header class="ch-masthead no-print">
    <div class="ch-masthead-inner">
      <a class="ch-brand-lockup" href="/">
        <svg width="46" height="46" viewBox="0 0 64 64" fill="none" aria-hidden="true">
          <circle cx="32" cy="32" r="29" stroke="#E10009" stroke-width="3.5" fill="#FFFFFF" />
          <circle cx="32" cy="32" r="22" stroke="#E10009" stroke-width="2.2" fill="#FFFFFF" />
          <circle cx="32" cy="32" r="18" stroke="#33449C" stroke-width="1.2" fill="none" opacity="0.38" />
          <path d="M32 16L45 44H39.2L36.3 37.4H27.7L24.8 44H19L32 16ZM29.4 33H34.6L32 26.8L29.4 33Z" fill="#E10009" />
          <path d="M22 40H42" stroke="#E10009" stroke-width="2.4" />
        </svg>
        <div>
          <div class="ch-brand-wordmark">CHIN HUEI<sup>&reg;</sup></div>
          <div class="ch-brand-slogan">T&ocirc; &#273;i&#7875;m kh&ocirc;ng gian s&#7855;c m&agrave;u cu&#7897;c s&#7889;ng</div>
        </div>
      </a>

      <div class="ch-mast-right">
        <span class="sys-tag">H&#7879; Th&#7889;ng &#272;&#7863;t H&agrave;ng C&#7917;a Composite</span>
        <button type="button" class="pill-btn" id="themeToggle" title="Chuy&#7875;n ch&#7871; &#273;&#7897; S&aacute;ng / T&#7889;i">
          <span class="pill-dot"></span>
          <span id="themeLabel">S&aacute;ng</span>
        </button>
      </div>
    </div>
  </header>

  <nav class="ch-navbar no-print" aria-label="&#272;i&#7873;u h&#432;&#7899;ng &#273;&#7863;t h&agrave;ng">
    <div class="ch-navbar-inner">
      <div class="ch-nav-group">
        <a class="ch-nav-item active" href="/orders">&#272;&#7863;t H&agrave;ng</a>
        <button type="button" class="ch-nav-item" id="navDoorBtn">M&#7851;u C&#7917;a</button>
        <button type="button" class="ch-nav-item" id="navColorBtn">M&agrave;u Phim PVC</button>
        <button type="button" class="ch-nav-item" id="openOrdersTopBtn">
          <span id="authBadgeText">Danh S&aacute;ch &#272;&#417;n</span>
        </button>
      </div>
      <div class="ch-nav-group">
        <a class="ch-nav-item" href="/register">&#272;&#259;ng K&yacute; Gmail</a>
      </div>
    </div>
  </nav>

  <datalist id="doorCatalogList"></datalist>
  <datalist id="colorCatalogList"></datalist>
  <datalist id="openDirList">
    <option value="LỀ BÊN TAY PHẢI"></option>
    <option value="LỀ BÊN TAY TRÁI"></option>
    <option value="PHẢI VÀO"></option>
    <option value="PHẢI RA"></option>
    <option value="TRÁI VÀO"></option>
    <option value="TRÁI RA"></option>
  </datalist>
  <datalist id="lockTypeList">
    <option value="Khóa tay gạt"></option>
    <option value="Khóa tròn"></option>
    <option value="Khóa điện tử"></option>
    <option value="Không khoan khóa"></option>
  </datalist>

  <div class="app">
    <!-- VUNG 1: NHAP LIEU DONG (KHONG CO DINH -> TACH NHAP) -->
    <div class="input-zone no-print" id="inputZone">
      <section class="excel-ribbon">
        <div class="ribbon-top">
          <div class="ribbon-actions">
            <button type="button" class="ribbon-btn ribbon-btn-red" id="submitOrderBtn">X&aacute;c Nh&#7853;n G&#7917;i &#272;&#417;n H&agrave;ng</button>
            <button type="button" class="ribbon-btn ribbon-btn-navy" id="exportXlsxBtn">Xu&#7845;t Excel (.xlsx)</button>
            <button type="button" class="ribbon-btn" id="printBtn">In Phi&#7871;u A4</button>
            <button type="button" class="ribbon-btn" id="openOrdersModalBtn">Danh S&aacute;ch &#272;&#417;n</button>
            <button type="button" class="ribbon-btn ribbon-btn-danger" id="clearRowsBtn">L&agrave;m tr&#7889;ng phi&#7871;u</button>
          </div>
          <div class="edit-banner" id="editOrderBanner">
            <span id="editOrderText">&#272;ang s&#7917;a &#273;&#417;n</span>
            <button type="button" class="mini-btn" id="cancelEditOrderBtn" style="height:24px;padding:0 8px;">T&#7841;o &#273;&#417;n m&#7899;i</button>
          </div>
        </div>
        <div class="status-bar" id="statusBar"></div>
        <div id="viewerReadOnlyBanner" style="display:none;margin-top:8px;padding:9px 12px;border:1.5px solid #f59e0b;background:#fffbeb;color:#92400e;border-radius:8px;font-size:12.5px;font-weight:700;"></div>
      </section>

      <!-- Card A: Thong Tin Don Hang -->
      <section class="input-card">
        <div class="input-card-head">
          <div class="input-card-title">1. Th&ocirc;ng Tin &#272;&#417;n H&agrave;ng (Nh&#7853;p li&#7879;u &rarr; T&#7921; &#273;&#7897;ng &#273;&#7893; l&ecirc;n phi&#7871;u chu&#7849;n b&ecirc;n d&#432;&#7899;i)</div>
        </div>
        <div class="input-grid-5">
          <div class="field-group">
            <label class="field-lbl" for="customerName">T&ecirc;n kh&aacute;ch h&agrave;ng / &#272;&#7841;i l&yacute; *</label>
            <input class="field-ctrl" id="customerName" type="text" placeholder="H&#7885; t&ecirc;n KH..." />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="customerPhone">S&#7889; &#273;i&#7879;n tho&#7841;i *</label>
            <input class="field-ctrl num-tab" id="customerPhone" type="tel" placeholder="09xx..." />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="orderCode">M&atilde; &#273;&#417;n h&agrave;ng</label>
            <input class="field-ctrl field-ctrl-red num-tab" id="orderCode" type="text" placeholder="CH-..." />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="orderDate">Ng&agrave;y l&#7853;p &#273;&#417;n</label>
            <input class="field-ctrl num-tab" id="orderDate" type="text" placeholder="dd/mm/yyyy" />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="deliveryDate">D&#7921; ki&#7871;n giao h&agrave;ng</label>
            <input class="field-ctrl field-ctrl-blue num-tab" id="deliveryDate" type="text" placeholder="dd/mm/yyyy" />
          </div>
        </div>
        <div class="input-grid-5">
          <div class="field-group">
            <label class="field-lbl" for="projectName">C&ocirc;ng tr&igrave;nh / D&#7921; &aacute;n</label>
            <input class="field-ctrl" id="projectName" type="text" placeholder="T&ecirc;n c&ocirc;ng tr&igrave;nh..." />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="customerAddress">&#272;&#7883;a ch&#7881; giao h&agrave;ng</label>
            <input class="field-ctrl" id="customerAddress" type="text" placeholder="&#272;&#7883;a ch&#7881;..." />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="wallThicknessNote">&#272;&#7897; d&agrave;y t&#432;&#7901;ng (ghi ch&uacute;)</label>
            <input class="field-ctrl" id="wallThicknessNote" type="text" placeholder="Theo b&#7843;ng chi ti&#7871;t" />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="frameTypeNote">Lo&#7841;i khung bao (ghi ch&uacute;)</label>
            <input class="field-ctrl" id="frameTypeNote" type="text" placeholder="Khung 100 / 122 / 160 / 202" />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="orderNote">Ghi ch&uacute; &#273;&#417;n h&agrave;ng</label>
            <input class="field-ctrl" id="orderNote" type="text" placeholder="Ghi ch&uacute; x&#432;&#7903;ng..." />
          </div>
        </div>

        <details class="adv-toggle-box" id="advFixedBox">
          <summary>&#9881; Ph&#7847;n c&#7889; &#273;&#7883;nh nh&agrave; m&aacute;y (Th&ocirc;ng s&#7889; KT 27 / 7 / 10 / 4 / 4 &middot; B&#7843;n v&#7869; &middot; Ch&#7919; k&yacute;)</summary>
          <div class="adv-body">
            <div class="adv-tech-grid">
              <div class="field-group">
                <label class="field-lbl" for="paramFrameThick">1. D&agrave;y khung (mm)</label>
                <input class="field-ctrl num-tab" id="paramFrameThick" type="text" inputmode="decimal" value="27" />
              </div>
              <div class="field-group">
                <label class="field-lbl" for="paramTechGap" style="color:#ff0000;">2. H&#7903; con b&#7885; (mm)</label>
                <input class="field-ctrl field-ctrl-red num-tab" id="paramTechGap" type="text" inputmode="decimal" value="7" />
              </div>
              <div class="field-group">
                <label class="field-lbl" for="paramFloorGap">3. H&#7903; n&#7873;n (mm)</label>
                <input class="field-ctrl num-tab" id="paramFloorGap" type="text" inputmode="decimal" value="10" />
              </div>
              <div class="field-group">
                <label class="field-lbl" for="paramHingeGap">4. H&#7903; l&#7873; (mm)</label>
                <input class="field-ctrl num-tab" id="paramHingeGap" type="text" inputmode="decimal" value="4" />
              </div>
              <div class="field-group">
                <label class="field-lbl" for="paramLockGap">5. H&#7903; m&#7891;m kh&oacute;a (mm)</label>
                <input class="field-ctrl num-tab" id="paramLockGap" type="text" inputmode="decimal" value="4" />
              </div>
              <div class="field-group">
                <label class="field-lbl">&nbsp;</label>
                <button type="button" class="mini-btn" id="resetTechParamsBtn" style="height:32px;">M&#7863;c &#273;&#7883;nh x&#432;&#7903;ng</button>
              </div>
            </div>
            <div class="field-group">
              <label class="field-lbl" for="drawingNote">Ghi ch&uacute; M&#7909;c IV (B&#7843;n v&#7869; s&#7843;n xu&#7845;t)</label>
              <input class="field-ctrl" id="drawingNote" type="text" />
            </div>
            <div class="adv-sig-grid">
              <div class="field-group">
                <label class="field-lbl" for="preparedBy">L&#7853;p bi&#7875;u</label>
                <input class="field-ctrl" id="preparedBy" type="text" value="Ng&#432;&#7901;i l&#7853;p bi&#7875;u" />
              </div>
              <div class="field-group">
                <label class="field-lbl" for="productionBy">B&#7897; ph&#7853;n s&#7843;n xu&#7845;t</label>
                <input class="field-ctrl" id="productionBy" type="text" value="B&#7897; ph&#7853;n s&#7843;n xu&#7845;t" />
              </div>
              <div class="field-group">
                <label class="field-lbl" for="approvedBy">Ph&ecirc; duy&#7879;t</label>
                <input class="field-ctrl" id="approvedBy" type="text" value="T&#7893;ng Gi&aacute;m &#273;&#7889;c - LU KUO CHANG" />
              </div>
            </div>
          </div>
        </details>
      </section>

      <!-- Card B: Nhap / Sua Chi Tiet Bo Cua -->
      <section class="input-card" id="rowEditorCard">
        <div class="input-card-head">
          <div class="input-card-title">
            <span>2. Nh&#7853;p / S&#7917;a Chi Ti&#7871;t B&#7897; C&#7917;a</span>
            <span class="ed-mode-badge" id="edModeBadge">+ Nh&#7853;p d&ograve;ng c&#7917;a m&#7899;i</span>
          </div>
          <button type="button" class="mini-btn" id="edCancelEditBtn" style="display:none;height:26px;">H&#7911;y ch&#7885;n / Nh&#7853;p m&#7899;i</button>
        </div>
        <div class="editor-grid">
          <div class="field-group">
            <label class="field-lbl" for="edDoorCode">T&ecirc;n s&#7843;n ph&#7849;m (M&atilde; c&#7917;a 2027)</label>
            <div class="field-inline-pick">
              <input class="field-ctrl" id="edDoorCode" type="text" list="doorCatalogList" placeholder="VD: W1-100-7502200-W06" />
              <button type="button" class="pick-tag-btn" id="edPickDoorBtn">M&#7851;u 2027</button>
            </div>
          </div>
          <div class="field-group">
            <label class="field-lbl" for="edDoorType">Quy tr&#236;nh c&#7917;a</label>
            <select class="field-ctrl" id="edDoorType">
              <option value="cnc">C&#7917;a ch&#7841;y CNC (8 b&#432;&#7899;c)</option>
              <option value="flat">C&#7917;a ph&#7859;ng (6 b&#432;&#7899;c)</option>
            </select>
          </div>
          <div class="field-group">
            <label class="field-lbl" for="edOpenW">R&#7897;ng &ocirc; ch&#7901; (mm)</label>
            <input class="field-ctrl num-tab" id="edOpenW" type="text" inputmode="decimal" placeholder="900" />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="edOpenH">Cao &ocirc; ch&#7901; (mm)</label>
            <input class="field-ctrl num-tab" id="edOpenH" type="text" inputmode="decimal" placeholder="2,200" />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="edWallT">D&agrave;y t&#432;&#7901;ng (mm)</label>
            <input class="field-ctrl num-tab" id="edWallT" type="text" inputmode="decimal" placeholder="200" />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="edQty">S&#7889; l&#432;&#7907;ng (b&#7897;)</label>
            <input class="field-ctrl num-tab" id="edQty" type="text" inputmode="decimal" value="1" />
          </div>
        </div>
        <div class="editor-grid-sub">
          <div class="field-group">
            <label class="field-lbl" for="edColorCode">M&atilde; m&agrave;u (B&#7843;ng 2.3)</label>
            <div class="field-inline-pick">
              <input class="field-ctrl" id="edColorCode" type="text" list="colorCatalogList" placeholder="VD: T05, W06, CHERRY" />
              <button type="button" class="pick-tag-btn" id="edPickColorBtn"><span class="mini-swatch" id="edColorSwatch"></span>M&agrave;u</button>
            </div>
          </div>
          <div class="field-group">
            <label class="field-lbl" for="edOpenDir">H&#432;&#7899;ng m&#7903;</label>
            <select class="field-ctrl" id="edOpenDir">
              <option value="">-- Ch&#7885;n h&#432;&#7899;ng m&#7903; --</option>
              <option value="L&#7872; B&Ecirc;N TAY PH&#7842;I">L&#7872; B&Ecirc;N TAY PH&#7842;I</option>
              <option value="L&#7872; B&Ecirc;N TAY TR&Aacute;I">L&#7872; B&Ecirc;N TAY TR&Aacute;I</option>
              <option value="PH&#7842;I V&Agrave;O">PH&#7842;I V&Agrave;O</option>
              <option value="PH&#7842;I RA">PH&#7842;I RA</option>
              <option value="TR&Aacute;I V&Agrave;O">TR&Aacute;I V&Agrave;O</option>
              <option value="TR&Aacute;I RA">TR&Aacute;I RA</option>
            </select>
          </div>
          <div class="field-group">
            <label class="field-lbl" for="edLockType">Lo&#7841;i kh&oacute;a (Ch&#7881; khoan l&#7895; kh&oacute;a)</label>
            <input class="field-ctrl" id="edLockType" type="text" list="lockTypeList" placeholder="Kh&oacute;a tay g&#7841;t..." />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="edOverrideLong">Ghi &#273;&egrave; Khung d&agrave;i</label>
            <input class="field-ctrl num-tab" id="edOverrideLong" type="text" inputmode="decimal" placeholder="Auto" />
          </div>
          <div class="field-group">
            <label class="field-lbl" for="edOverrideShort">Ghi &#273;&egrave; Khung ng&#7855;n</label>
            <input class="field-ctrl num-tab" id="edOverrideShort" type="text" inputmode="decimal" placeholder="Auto" />
          </div>
        </div>
        <div class="editor-preview-bar">
          <div class="ed-live-spec num-tab" id="edLiveSpec">C&aacute;nh SX: -- &middot; Kh&#7893; t&#7845;m: -- &middot; Khung bao: -- &middot; Thanh khung: --</div>
          <div class="ed-actions-row">
            <button type="button" class="ribbon-btn ribbon-btn-navy" id="edSaveRowBtn" style="height:31px;">+ Th&ecirc;m d&ograve;ng v&agrave;o phi&#7871;u</button>
            <button type="button" class="mini-btn" id="edDupRowBtn" style="display:none;height:31px;">+ Nh&acirc;n b&#7843;n</button>
            <button type="button" class="mini-btn" id="edDelRowBtn" style="display:none;height:31px;color:var(--alert);">&times; X&oacute;a d&ograve;ng</button>
            <button type="button" class="mini-btn" id="edClearRowBtn" style="height:31px;">L&agrave;m m&#7899;i &ocirc;</button>
          </div>
        </div>
      </section>
    </div>

    <!-- VUNG 2: PHIEU HIEN THI CHUAN UI MAU EXCEL (CO DINH / READ-ONLY, CLICK DONG DE SUA) -->
    <section class="sheet-frame">
      <div class="sheet-wrap">
        <div class="sheet" id="orderSheet">
          <table class="excel-sheet" id="excelOrderTable">
            <colgroup>
              <col style="width:5.35%;" />
              <col style="width:15.60%;" />
              <col style="width:5.82%;" />
              <col style="width:5.82%;" />
              <col style="width:5.82%;" />
              <col style="width:5.82%;" />
              <col style="width:5.82%;" />
              <col style="width:9.31%;" />
              <col style="width:5.82%;" />
              <col style="width:5.82%;" />
              <col style="width:5.82%;" />
              <col style="width:5.82%;" />
              <col style="width:5.82%;" />
              <col style="width:5.82%;" />
              <col style="width:5.82%;" />
            </colgroup>
            <tbody class="excel-head-block">
              <!-- R02 Banner (1 single line like Excel) -->
              <tr>
                <td colspan="4" class="ex-banner-left">C&Ocirc;NG TY C&#7892; PH&#7846;N C&Ocirc;NG NGH&#7878; NH&#7920;A CHIN HUEI</td>
                <td colspan="11" class="ex-banner-right">&#272;&#416;N &#272;&#7862;T H&Agrave;NG &amp; Y&Ecirc;U C&#7846;U S&#7842;N XU&#7844;T C&#7916;A COMPOSITE</td>
              </tr>
              <!-- R03 Clean Spacer -->
              <tr class="ex-spacer"><td colspan="15" class="ex-spacer-cell"></td></tr>
              <!-- R04 Section I -->
              <tr>
                <td colspan="15" class="ex-sec-bar">I. TH&Ocirc;NG TIN CHUNG &#272;&#416;N H&Agrave;NG &amp; TH&Ocirc;NG S&#7888; K&#7928; THU&#7852;T</td>
              </tr>
              <!-- R05 -->
              <tr>
                <td colspan="2" class="ex-lbl">T&ecirc;n kh&aacute;ch h&agrave;ng:</td>
                <td colspan="3" class="ex-val-blue ex-disp-cust" id="dispCustomerName"></td>
                <td colspan="2" class="ex-lbl">M&atilde; &#273;&#417;n h&agrave;ng:</td>
                <td colspan="3" class="ex-val-white ex-disp-red num-tab" id="dispOrderCode"></td>
                <td class="ex-lbl">Ng&agrave;y l&#7853;p &#273;&#417;n:</td>
                <td class="ex-val-white ex-disp-date num-tab" id="dispOrderDate"></td>
                <td colspan="3" class="ex-val-white ex-deliv-cell">
                  <div class="ex-deliv-wrap">
                    <span class="ex-deliv-lbl">D&#7921; ki&#7871;n giao h&agrave;ng:</span>
                    <span class="ex-disp-blue num-tab" id="dispDeliveryDate"></span>
                  </div>
                </td>
              </tr>
              <!-- R06 -->
              <tr>
                <td colspan="2" class="ex-lbl">T&#7893;ng s&#7889; l&#432;&#7907;ng:</td>
                <td colspan="3" class="ex-val-blue ex-sum-top num-tab" id="sumQtyTop"></td>
                <td colspan="2" class="ex-lbl">&#272;&#7897; d&agrave;y t&#432;&#7901;ng:</td>
                <td colspan="3" class="ex-val-white ex-disp-center" id="dispWallNote"></td>
                <td class="ex-lbl">Lo&#7841;i khung bao:</td>
                <td colspan="4" class="ex-val-white ex-disp-center" id="dispFrameNote"></td>
              </tr>
              <!-- R07 -->
              <tr class="ex-tech-row">
                <td class="ex-tech-stt">1</td>
                <td class="ex-tech-name">&#272;&#7897; d&agrave;y khung bao ti&ecirc;u chu&#7849;n</td>
                <td class="ex-tech-val num-tab" id="dispFrameThick">27</td>
                <td class="ex-tech-unit">mm</td>
                <td class="ex-tech-desc">Khung tr&ecirc;n &amp; 2 &#273;&#7913;ng</td>
                <td colspan="3" class="ex-lbl-sm">Ti&ecirc;u chu&#7849;n tr&#7915; cao c&aacute;nh:</td>
                <td colspan="7" class="ex-formula-cell" id="deductHeightLegend">Cao c&aacute;nh = Cao &ocirc; ch&#7901; - 44 mm (Khung 34 + H&#7903; ch&acirc;n 10)</td>
              </tr>
              <!-- R08 -->
              <tr class="ex-tech-row">
                <td class="ex-tech-stt">2</td>
                <td class="ex-tech-name ex-red">Khe h&#7903; k&#7929; thu&#7853;t (con b&#7885;)</td>
                <td class="ex-tech-val ex-red num-tab" id="dispTechGap">7</td>
                <td class="ex-tech-unit">mm</td>
                <td class="ex-tech-desc">Khe h&#7903; b&#7885; v&agrave; k&#7929; thu&#7853;t</td>
                <td colspan="3" class="ex-lbl-sm">Ti&ecirc;u chu&#7849;n tr&#7915; r&#7897;ng c&aacute;nh:</td>
                <td colspan="7" class="ex-formula-cell" id="deductWidthLegend">R&#7897;ng c&aacute;nh = R&#7897;ng &ocirc; ch&#7901; - 76 mm (2 Khung 68 + H&#7903; l&#7873; 4 + H&#7903; kh&oacute;a 4)</td>
              </tr>
              <!-- R09 (clean right side like Excel screenshot) -->
              <tr class="ex-tech-row">
                <td class="ex-tech-stt">3</td>
                <td class="ex-tech-name">&#272;&#7897; h&#7903; n&#7873;n ho&agrave;n thi&#7879;n ti&ecirc;u chu&#7849;n</td>
                <td class="ex-tech-val num-tab" id="dispFloorGap">10</td>
                <td class="ex-tech-unit">mm</td>
                <td class="ex-tech-desc">Khe h&#7903; ch&acirc;n c&aacute;nh</td>
                <td colspan="3" class="ex-lbl-blank"></td>
                <td colspan="7" class="ex-val-white"></td>
              </tr>
              <!-- R10 -->
              <tr class="ex-tech-row">
                <td class="ex-tech-stt">4</td>
                <td class="ex-tech-name">&#272;&#7897; h&#7903; khe b&#7843;n l&#7873;</td>
                <td class="ex-tech-val num-tab" id="dispHingeGap">4</td>
                <td class="ex-tech-unit">mm</td>
                <td class="ex-tech-desc">Khe h&#7903; m&eacute;p b&#7843;n l&#7873;</td>
                <td colspan="3" class="ex-lbl-blank"></td>
                <td colspan="7" class="ex-val-white"></td>
              </tr>
              <!-- R11 -->
              <tr class="ex-tech-row">
                <td class="ex-tech-stt">5</td>
                <td class="ex-tech-name">&#272;&#7897; h&#7903; m&#7891;m kh&oacute;a</td>
                <td class="ex-tech-val num-tab" id="dispLockGap">4</td>
                <td class="ex-tech-unit">mm</td>
                <td class="ex-tech-desc">Khe h&#7903; m&eacute;p m&#7891;m kh&oacute;a</td>
                <td colspan="3" class="ex-lbl-blank"></td>
                <td colspan="7" class="ex-val-white"></td>
              </tr>
              <!-- R12-R13 Header 2 tang -->
              <tr class="ex-tbl-head ex-tbl-head-top">
                <th rowspan="2">STT</th>
                <th rowspan="2">T&ecirc;n s&#7843;n ph&#7849;m</th>
                <th colspan="3">K&Iacute;CH TH&#431;&#7898;C &Ocirc; CH&#7900; (KH&Aacute;CH H&Agrave;NG)</th>
                <th colspan="2">K&Iacute;CH TH&#431;&#7898;C C&Aacute;NH S&#7842;N XU&#7844;T</th>
                <th rowspan="2">M&Atilde; M&Agrave;U</th>
                <th rowspan="2">S&#7888; L&#431;&#7906;NG<br/>B&#7896;</th>
                <th rowspan="2">H&#431;&#7898;NG M&#7902;</th>
                <th rowspan="2">LO&#7840;I KH&Oacute;A<br/>(CH&#7880; KHOAN L&#7894; KH&Oacute;A)</th>
                <th colspan="4">QUY C&Aacute;CH V&#7852;T T&#431; S&#7842;N XU&#7844;T</th>
              </tr>
              <tr class="ex-tbl-head ex-tbl-head-sub">
                <th>R&#7897;ng (mm)</th>
                <th>Cao (mm)</th>
                <th>D&agrave;y t&#432;&#7901;ng<br/>(mm)</th>
                <th>R&#7897;ng c&aacute;nh<br/>(mm)</th>
                <th>Cao c&aacute;nh<br/>(mm)</th>
                <th>Kh&#7893; t&#7845;m<br/>Hinoki</th>
                <th>Lo&#7841;i khung<br/>bao</th>
                <th>Khung d&agrave;i<br/>+30mm</th>
                <th>Khung ng&#7855;n</th>
              </tr>
            </tbody>

            <tbody id="orderBody"></tbody>

            <tbody class="excel-foot-block">
              <!-- Total Row (R27) -->
              <tr class="ex-total-row">
                <td colspan="8" class="ex-total-lbl">T&#7892;NG C&#7896;NG</td>
                <td class="ex-total-qty num-tab" id="sumQty">0</td>
                <td colspan="6"></td>
              </tr>
              <!-- R28 Spacer -->
              <tr class="ex-spacer"><td colspan="15" class="ex-spacer-cell"></td></tr>
              <!-- R29 Section IV -->
              <tr>
                <td colspan="15" class="ex-sec-bar">IV. KH&Ocirc;NG GIAN B&#7842;N V&#7868; K&#7928; THU&#7852;T &amp; M&#7862;T C&#7854;T CHI TI&#7870;T (B&#7842;N V&#7868; S&#7842;N XU&#7844;T)</td>
              </tr>
              <!-- R30-31 Drawing box -->
              <tr>
                <td colspan="15" class="ex-draw-cell" id="dispDrawingNote"></td>
              </tr>
              <!-- R32 Spacer -->
              <tr class="ex-spacer"><td colspan="15" class="ex-spacer-cell"></td></tr>
              <!-- R33 Signatures Head -->
              <tr>
                <td colspan="4" class="ex-sig-head">L&#7852;P BI&#7874;U (PREPARED BY)</td>
                <td colspan="5" class="ex-sig-head">B&#7896; PH&#7852;N S&#7842;N XU&#7844;T (PRODUCTION DEPT)</td>
                <td colspan="6" class="ex-sig-head">PH&Ecirc; DUY&#7878;T (APPROVED BY)</td>
              </tr>
              <!-- R34 Signatures Sub -->
              <tr>
                <td colspan="4" class="ex-sig-sub">(K&yacute;, ghi r&otilde; h&#7885; t&ecirc;n)</td>
                <td colspan="5" class="ex-sig-sub">(K&yacute;, ghi r&otilde; h&#7885; t&ecirc;n)</td>
                <td colspan="6" class="ex-sig-sub">(K&yacute;, &#273;&oacute;ng d&#7845;u ph&ecirc; duy&#7879;t)</td>
              </tr>
              <!-- R35 Signing Box -->
              <tr>
                <td colspan="4" class="ex-sig-box"></td>
                <td colspan="5" class="ex-sig-box"></td>
                <td colspan="6" class="ex-sig-box"></td>
              </tr>
              <!-- R36 Signer Names -->
              <tr>
                <td colspan="4" class="ex-sig-name" id="dispPreparedBy">Ng&#432;&#7901;i l&#7853;p bi&#7875;u</td>
                <td colspan="5" class="ex-sig-name" id="dispProductionBy">B&#7897; ph&#7853;n s&#7843;n xu&#7845;t</td>
                <td colspan="6" class="ex-sig-name" id="dispApprovedBy">T&#7893;ng Gi&aacute;m &#273;&#7889;c - LU KUO CHANG</td>
              </tr>
              <!-- R37 Commitment -->
              <tr>
                <td colspan="15" class="ex-commit-cell">&#272;&#417;n &#273;&#7863;t h&agrave;ng v&agrave; y&ecirc;u c&#7847;u s&#7843;n xu&#7845;t n&#7897;i b&#7897; &#273;&atilde; &#273;&#7889;i chi&#7871;u k&#7929; thu&#7853;t. B&#7897; ph&#7853;n s&#7843;n xu&#7845;t cam k&#7871;t gia c&ocirc;ng &#273;&uacute;ng ti&ecirc;u chu&#7849;n v&agrave; ch&#7845;t l&#432;&#7907;ng xu&#7845;t x&#432;&#7903;ng.</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </section>
  </div>

  <footer class="ch-footer no-print">
    <div class="ch-footer-inner">
      <div class="ch-footer-brand">
        <svg width="34" height="34" viewBox="0 0 64 64" fill="none" aria-hidden="true">
          <circle cx="32" cy="32" r="29" stroke="#FFFFFF" stroke-width="3" />
          <circle cx="32" cy="32" r="22" stroke="#FFFFFF" stroke-width="2" />
          <path d="M32 16L45 44H39.2L36.3 37.4H27.7L24.8 44H19L32 16ZM29.4 33H34.6L32 26.8L29.4 33Z" fill="#FFFFFF" />
          <path d="M22 40H42" stroke="#FFFFFF" stroke-width="2.4" />
        </svg>
        <span>CHIN HUEI PLASTIC INDUSTRIAL JOINT-STOCK COMPANY &middot; T&ocirc; &#273;i&#7875;m kh&ocirc;ng gian s&#7855;c m&agrave;u cu&#7897;c s&#7889;ng</span>
      </div>
      <span>C&#7893;ng &#273;&#7863;t h&agrave;ng tr&#7921;c tuy&#7871;n &middot; &#272;&#7891;ng b&#7897; CHIN HUEI Door Studio</span>
    </div>
  </footer>

  <!-- Modal 1: Chon Mau Cua -->
  <div class="modal-backdrop" id="doorModal" aria-hidden="true">
    <div class="modal-card">
      <div class="modal-head">
        <h2 class="modal-title">Ch&#7885;n M&#7851;u C&#7917;a Composite Hinoki &mdash; Catalogue 2027</h2>
        <button type="button" class="modal-close" data-close="doorModal">&times;</button>
      </div>
      <div class="modal-split">
        <div class="modal-sidebar" id="doorCategoryList"></div>
        <div class="modal-main">
          <input class="ctrl" id="doorSearch" type="text" placeholder="T&igrave;m m&atilde; ho&#7863;c t&ecirc;n m&#7851;u (VD: W1, T03, F1, ph&#7859;ng, k&iacute;nh, v&ograve;m, hu&#7923;nh)..." />
          <div class="door-grid" id="doorGrid"></div>
        </div>
      </div>
    </div>
  </div>

  <!-- Modal 2: Chon Mau Phim PVC -->
  <div class="modal-backdrop" id="colorModal" aria-hidden="true">
    <div class="modal-card">
      <div class="modal-head">
        <h2 class="modal-title">B&#7843;ng M&atilde; M&agrave;u 2.3 (27 M&atilde; Chu&#7849;n)</h2>
        <button type="button" class="modal-close" data-close="colorModal">&times;</button>
      </div>
      <div class="modal-split">
        <div class="modal-sidebar" id="colorGroupList"></div>
        <div class="modal-main">
          <input class="ctrl" id="colorSearch" type="text" placeholder="T&igrave;m m&atilde; m&agrave;u (VD: T05, S12, W06, DC02, CHERRY, GREY, BLACK)..." />
          <div class="swatch-grid" id="colorGrid"></div>
        </div>
      </div>
    </div>
  </div>

  <!-- Modal 3: Dang Nhap & Danh Sach Don Hang -->
  <div class="modal-backdrop" id="ordersModal" aria-hidden="true">
    <div class="modal-card">
      <div class="modal-head">
        <h2 class="modal-title">Danh S&aacute;ch &#272;&#417;n H&agrave;ng &amp; &#272;&#7891;ng B&#7897; Studio</h2>
        <button type="button" class="modal-close" data-close="ordersModal">&times;</button>
      </div>
      <div class="orders-body">
        <div id="ordersLoginView" class="login-box">
          <div style="font-family:'Montserrat',sans-serif;font-size:15px;font-weight:700;color:var(--primary);text-transform:uppercase;">&#272;&#259;ng nh&#7853;p &#273;&#7875; xem &amp; qu&#7843;n l&yacute; &#273;&#417;n h&agrave;ng</div>
          <div style="font-size:12.5px;color:var(--muted);">Kh&aacute;ch h&agrave;ng c&oacute; th&#7875; l&ecirc;n &amp; g&#7917;i &#273;&#417;n tr&#7921;c ti&#7871;p m&agrave; kh&ocirc;ng c&#7847;n &#273;&#259;ng nh&#7853;p. Nh&acirc;n vi&ecirc;n/&#272;&#7841;i l&yacute; &#273;&#259;ng nh&#7853;p t&agrave;i kho&#7843;n ChinHuei &#273;&#7875; xem, s&#7917;a tr&#7841;ng th&aacute;i ho&#7863;c in l&#7841;i &#273;&#417;n c&#361;.</div>
          <div class="field">
            <label for="loginId">Gmail / T&agrave;i kho&#7843;n</label>
            <input class="ctrl" id="loginId" type="text" placeholder="tenban@gmail.com" />
          </div>
          <div class="field">
            <label for="loginPass">M&#7853;t kh&#7849;u</label>
            <input class="ctrl" id="loginPass" type="password" placeholder="Nh&#7853;p m&#7853;t kh&#7849;u" />
          </div>
          <button type="button" class="btn-primary-red" id="doLoginBtn">&#272;&#259;ng Nh&#7853;p</button>
          <div id="loginStatus" style="font-size:12.5px;color:var(--alert);min-height:18px;"></div>
          <div style="display:flex;justify-content:flex-start;flex-wrap:wrap;gap:8px;padding-top:8px;border-top:1px solid var(--border-light);">
            <a class="link-muted" href="/register">Ch&#432;a c&oacute; t&agrave;i kho&#7843;n? &#272;&#259;ng k&yacute; Gmail ngay &rarr;</a>
          </div>
        </div>

        <div id="ordersListView" style="display:none;flex-direction:column;gap:12px;">
          <div class="orders-toolbar">
            <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;flex:1;">
              <input class="ctrl" id="ordersSearch" type="text" placeholder="T&igrave;m m&atilde; &#273;&#417;n, c&ocirc;ng tr&igrave;nh, kh&aacute;ch, S&#272;T..." style="max-width:260px;" />
              <select class="ctrl" id="ordersStatusFilter" style="max-width:155px;">
                <option value="">T&#7845;t c&#7843; tr&#7841;ng th&aacute;i</option>
                <option value="new">M&#7899;i</option>
                <option value="in_production">&#272;ang SX</option>
                <option value="completed">Ho&agrave;n th&agrave;nh</option>
                <option value="cancelled">&#272;&atilde; h&#7911;y</option>
              </select>
              <button type="button" class="mini-btn" id="refreshOrdersBtn">L&agrave;m m&#7899;i</button>
            </div>
            <div style="display:flex;align-items:center;gap:8px;">
              <span id="loggedUserLabel" style="font-size:12.5px;font-weight:700;color:var(--secondary);"></span>
              <button type="button" class="mini-btn" id="logoutBtn">&#272;&#259;ng xu&#7845;t</button>
            </div>
          </div>
          <div id="ordersListStatus" style="font-size:12px;color:var(--muted);"></div>
          <div id="ordersListContainer" style="display:flex;flex-direction:column;gap:8px;"></div>
        </div>
      </div>
    </div>
  </div>

  <script>
    (function () {
      var THEME_KEY = 'chinhuei_order_theme_v2';
      var AUTH_KEY = 'chinhuei_order_auth_v1';
      var HWID_KEY = 'chinhuei_order_web_hwid';
      var SHARED_SESSION_KEY = 'chinhuei_account_session_v1';
      var SHARED_HWID_KEY = 'chinhuei_web_hwid_v1';

      var DOOR_CATALOG = [
        { code: 'W1', name: 'Cửa phẳng', cat: 'Cửa phẳng', desc: 'W1 · Cánh phẳng trơn tối giản (tr. 06–11)', kind: 'flat' },
        { code: 'T01', name: 'Cửa phẳng nẹp kim loại 1 sọc', cat: 'Cửa nẹp kim loại', desc: 'T01 · 1 sọc kim loại dọc bên tay khóa (tr. 14)', kind: 'metal1' },
        { code: 'T02', name: 'Cửa phẳng nẹp kim loại 2 sọc', cat: 'Cửa nẹp kim loại', desc: 'T02 · 2 sọc kim loại dọc song song (tr. 15)', kind: 'metal2' },
        { code: 'T03', name: 'Cửa phẳng nẹp kim loại 3 sọc (3 sọc dọc)', cat: 'Cửa nẹp kim loại', desc: 'T03 · 3 sọc kim loại dọc song song (tr. 16)', kind: 'metal3v' },
        { code: 'T04', name: 'Cửa phẳng nẹp kim loại 3 sọc (1 dọc 2 ngang)', cat: 'Cửa nẹp kim loại', desc: 'T04 · 1 sọc dọc + 2 sọc ngang kẹp tay khóa (tr. 15, 17)', kind: 'metal3h' },
        { code: 'C1', name: 'Cửa phẳng ô kính nhỏ (150×400)', cat: 'Cửa phẳng ô kính', desc: 'C1 · Ô kính nhỏ 150×400mm phía trên (tr. 22–23)', kind: 'glass_small' },
        { code: 'C2', name: 'Cửa phẳng ô kính lớn (150×1650)', cat: 'Cửa phẳng ô kính', desc: 'C2 · Ô kính dài 150×1650mm lấy sáng (tr. 20–21)', kind: 'glass_long' },
        { code: 'LS1', name: 'Cửa phẳng có lá sách 30×30', cat: 'Cửa phẳng ô kính', desc: 'LS1 · Ô thông gió / lá sách 30×30 (tr. 05)', kind: 'louver' },
        { code: 'E1', name: 'Cửa phẳng nẹp chỉ nổi 1 ô', cat: 'Cửa phẳng nẹp chỉ nổi', desc: 'E1 · Phào chỉ nổi 1 ô lớn (tr. 26–27)', kind: 'mold1' },
        { code: 'E2', name: 'Cửa phẳng nẹp chỉ nổi 2 ô', cat: 'Cửa phẳng nẹp chỉ nổi', desc: 'E2 · Phào chỉ nổi 2 ô (tr. 28–29)', kind: 'mold2' },
        { code: 'E3', name: 'Cửa phẳng nẹp chỉ nổi 3 ô', cat: 'Cửa phẳng nẹp chỉ nổi', desc: 'E3 · Phào chỉ nổi 3 ô (tr. 30–31)', kind: 'mold3' },
        { code: 'F1', name: 'Cửa hút huỳnh (Huỳnh vòm 2 ô)', cat: 'Cửa hút huỳnh', desc: 'F1 · Huỳnh âm vòm trên + vuông dưới (tr. 34–35)', kind: 'emboss_arch2' },
        { code: 'F2', name: 'Cửa hút huỳnh (Huỳnh vòm 1 ô)', cat: 'Cửa hút huỳnh', desc: 'F2 · Huỳnh âm vòm lượn 1 ô lớn (tr. 36–37)', kind: 'emboss_arch1' },
        { code: 'F3', name: 'Cửa hút huỳnh (Huỳnh vuông 2 ô)', cat: 'Cửa hút huỳnh', desc: 'F3 · Huỳnh âm vuông 2 ô cân đối (tr. 38–39)', kind: 'emboss_rect2' },
        { code: 'F4', name: 'Cửa hút huỳnh (Huỳnh cổ điển 6 ô)', cat: 'Cửa hút huỳnh', desc: 'F4 · Huỳnh âm cổ điển 6 ô 2×3 (tr. 40–41)', kind: 'emboss_6' },
        { code: 'V1', name: 'Cửa vòm phẳng', cat: 'Cửa vòm cung', desc: 'V1 · Cửa vòm cung phẳng (tr. 42–45)', kind: 'arch_flat' },
        { code: 'V2', name: 'Cửa vòm phẳng có kính', cat: 'Cửa vòm cung', desc: 'V2 · Cửa vòm cung kết hợp ô kính', kind: 'arch_glass' }
      ];

      var COLOR_CATALOG = [
        { code: 'T05', name: 'T05', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#f2efe8,#e5dfd3)' },
        { code: 'S12', name: 'S12', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#d4d6da,#b8bcc2)' },
        { code: 'S15', name: 'S15', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#a8adb4,#8d939b)' },
        { code: 'W06', name: 'W06', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#98765a,#8f6e54)' },
        { code: 'W18', name: 'W18', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#563823,#4c311e)' },
        { code: 'W20', name: 'W20', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#4a342a,#3f2e26)' },
        { code: 'W23', name: 'W23', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#b5966b,#ad8e64)' },
        { code: 'W24', name: 'W24', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#b69369,#ac8a64)' },
        { code: 'W36', name: 'W36', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#644938,#573f30)' },
        { code: 'W39', name: 'W39', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#a8865d,#9d7d56)' },
        { code: 'W40', name: 'W40', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#845e40,#7d583c)' },
        { code: 'W43', name: 'W43', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#9a7e5d,#957959)' },
        { code: 'W45', name: 'W45', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#9a714a,#976d47)' },
        { code: 'W71', name: 'W71', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#937e61,#8d765b)' },
        { code: 'DW06', name: 'DW06', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#8e6c50,#72533a)' },
        { code: 'DY01', name: 'DY01', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#ccb286,#b29768)' },
        { code: 'DY02', name: 'DY02', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#bc9e70,#a08253)' },
        { code: 'DY06', name: 'DY06', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#a4845c,#866843)' },
        { code: 'DC02', name: 'DC02', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#8a7a6c,#6e5f53)' },
        { code: 'DC03', name: 'DC03', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#6e6056,#554941)' },
        { code: 'DB01', name: 'DB01', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#805c42,#65452e)' },
        { code: 'DB02', name: 'DB02', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#6c4c36,#523826)' },
        { code: 'DB03', name: 'DB03', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#583c2a,#40291b)' },
        { code: 'DB05', name: 'DB05', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#442e22,#2d1d14)' },
        { code: 'CHERRY', name: 'CHERRY', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#94442e,#6f2d1c)' },
        { code: 'GREY', name: 'GREY', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#80868c,#62686e)' },
        { code: 'BLACK', name: 'BLACK', group: 'Bảng 2.3 Mã màu', bg: 'linear-gradient(135deg,#222428,#0d0e10)' }
      ];

      var STATUS_LABELS = {
        new: 'Mới',
        in_production: 'Đang SX',
        completed: 'Hoàn thành',
        cancelled: 'Đã hủy'
      };

      var HINOKI_COLOR_MAP = { CH05: 'W06', CH06: 'W18', CH07: 'W20', CH08: 'W23', CH09: 'W24', CH10: 'W36', CH11: 'W39', CH12: 'W40', CH13: 'W43', CH14: 'W45', CH15: 'W71' };
      var LEGACY_STYLE_MAP = { T03A: 'T03', T03B: 'T04', F1A: 'F1', F1B: 'F2', F1C: 'F3', F1D: 'F4' };

      function normalizeColorCodeClient(raw) {
        var t = String(raw || '').trim();
        if (!t) return '';
        var up = t.toUpperCase();
        if (COLOR_CATALOG.some(function (c) { return c.code === up; })) return up;
        var toks = up.split(/[^A-Z0-9]+/).filter(Boolean);
        for (var i = 0; i < toks.length; i++) {
          if (COLOR_CATALOG.some(function (c) { return c.code === toks[i]; })) return toks[i];
        }
        for (var j = 0; j < toks.length; j++) {
          if (HINOKI_COLOR_MAP[toks[j]]) return HINOKI_COLOR_MAP[toks[j]];
        }
        return up;
      }

      function frameFromWallClient(wallT) {
        if (!isFinite(wallT) || wallT <= 0) return null;
        if (wallT <= 115) return { num: 100, label: 'Khung 100' };
        if (wallT <= 145) return { num: 122, label: 'Khung 122' };
        if (wallT <= 185) return { num: 160, label: 'Khung 160' };
        if (wallT <= 260) return { num: 202, label: 'Khung 202' };
        return { num: Math.max(1, Math.round(wallT)), label: 'Đặt riêng' };
      }

      function extractCatalogStyleCodeClient(raw) {
        var t = String(raw || '').trim();
        if (!t) return '';
        var rawHead = t.split('-')[0].trim().toUpperCase();
        var head = LEGACY_STYLE_MAP[rawHead] || rawHead;
        if (DOOR_CATALOG.some(function (d) { return d.code === head; })) return head;
        var low = t.toLowerCase();
        var byName = DOOR_CATALOG.find(function (d) { return d.name.toLowerCase() === low; });
        return byName ? byName.code : '';
      }

      function syncEditorDoorProductCode() {
        var el = byId('edDoorCode');
        if (!el) return;
        var style = extractCatalogStyleCodeClient(el.value);
        if (!style) return;
        var openW = numOrDef(byId('edOpenW').value, 0);
        var openH = numOrDef(byId('edOpenH').value, 0);
        var wallT = numOrDef(byId('edWallT').value, 0);
        var fr = frameFromWallClient(wallT);
        var col = normalizeColorCodeClient(byId('edColorCode').value);
        if (fr && openW > 0 && openH > 0) {
          el.value = style + '-' + fr.num + '-' + Math.round(openW) + Math.round(openH) + (col ? '-' + col : '');
        } else {
          el.value = style;
        }
        if (!doorTypeTouched && byId('edDoorType')) {
          byId('edDoorType').value = inferDoorType(el.value);
        }
      }

      function inferDoorType(doorCode) {
        var raw = String(doorCode || '').trim();
        var style = extractCatalogStyleCodeClient(raw);
        if (style) return style === 'W1' ? 'flat' : 'cnc';
        var s = raw.toLowerCase()
          .normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/đ/g, 'd');
        if (s.indexOf('cnc') !== -1 || s.indexOf('huynh') !== -1 || s.indexOf('hut') !== -1 ||
            s.indexOf('thuvien') !== -1 || s.indexOf('tvc') !== -1 || s.indexOf('vom') !== -1 ||
            s.indexOf('kinh') !== -1 || s.indexOf('la sach') !== -1 || s.indexOf('khac') !== -1 ||
            s.indexOf('ranh') !== -1 || s.indexOf('nep') !== -1 || s.indexOf('soc') !== -1 ||
            s.indexOf('chi noi') !== -1) {
          return 'cnc';
        }
        if (s.indexOf('phang') !== -1 || s.indexOf('flush') !== -1) return 'flat';
        return 'cnc';
      }

      function createBlankRow(defaultQty) {
        return {
          door_code: '',
          door_type: 'cnc',
          qty: defaultQty === undefined ? 0 : defaultQty,
          unit: 'Bộ',
          line_total: 0,
          note: '',
          opening_w: 0,
          opening_h: 0,
          wall_thick: 0,
          color_code: '',
          open_dir: '',
          lock_type: '',
          frame_long_override: null,
          frame_short_override: null
        };
      }

      function createInitialRows() {
        return [];
      }

      var rows = createInitialRows();
      var editingRowIndex = -1;
      var editingOrderId = null;
      var selectedColor = null;
      var activeDoorCat = 'Tất cả';
      var activeColorGroup = 'Tất cả';
      var drawingNoteTouched = false;
      var doorTypeTouched = false;
      var session = loadSession();
      var ordersCache = [];
      var lastDeltaSeq = 0;
      var deltaInitialized = false;
      var deltaInFlight = false;
      var ordersPollTimer = null;

      function byId(id) { return document.getElementById(id); }

      function parseNumCell(v) {
        if (v === undefined || v === null) return '';
        if (typeof v === 'number') return isFinite(v) ? v : '';
        var s = String(v).replace(/,/g, '').trim();
        return s;
      }

      function numOrDef(v, def) {
        var s = parseNumCell(v);
        if (s === '') return def;
        var n = Number(s);
        return isFinite(n) && n >= 0 ? n : def;
      }

      function optOverride(v) {
        var s = parseNumCell(v);
        if (s === '') return null;
        var n = Number(s);
        return isFinite(n) && n >= 0 ? n : null;
      }

      function round1(v) {
        return Math.round(v * 10) / 10;
      }

      function fmtComma(n, allowZero) {
        if (n === undefined || n === null || n === '') return '';
        var v = round1(Number(n));
        if (!isFinite(v) || v < 0) return '';
        if (v === 0 && !allowZero) return '';
        return v.toLocaleString('en-US', { maximumFractionDigits: 1 });
      }

      function readTechParams() {
        return {
          frame_thick: numOrDef(byId('paramFrameThick').value, 27),
          tech_gap: numOrDef(byId('paramTechGap').value, 7),
          floor_gap: numOrDef(byId('paramFloorGap').value, 10),
          hinge_gap: numOrDef(byId('paramHingeGap').value, 4),
          lock_gap: numOrDef(byId('paramLockGap').value, 4)
        };
      }

      function computeItemSpecs(r, tech) {
        var openW = numOrDef(r.opening_w, 0);
        var openH = numOrDef(r.opening_h, 0);
        var wallT = numOrDef(r.wall_thick, 0);
        var deductW = 2 * (tech.frame_thick + tech.tech_gap) + tech.hinge_gap + tech.lock_gap;
        var deductH = tech.frame_thick + tech.tech_gap + tech.floor_gap;
        var leafW = openW > 0 ? Math.max(0, round1(openW - deductW)) : 0;
        var leafH = openH > 0 ? Math.max(0, round1(openH - deductH)) : 0;
        var boardSize = (openW <= 0 || leafW <= 0) ? '' : (leafW <= 720 ? 'Khổ 725' : leafW <= 835 ? 'Khổ 840' : leafW <= 950 ? 'Khổ 960' : 'Ngoại cỡ');
        var fr = frameFromWallClient(wallT);
        var frameType = fr ? fr.label : '';
        var oOv = optOverride(r.frame_long_override);
        var pOv = optOverride(r.frame_short_override);
        var fLong = oOv !== null ? round1(oOv) : (openH > 0 ? round1(openH - tech.tech_gap + 30) : 0);
        var fShort = pOv !== null ? round1(pOv) : (openW > 0 ? round1(openW - 2 * tech.tech_gap) : 0);
        return {
          opening_w: openW,
          opening_h: openH,
          wall_thick: wallT,
          leaf_w: leafW,
          leaf_h: leafH,
          board_size: boardSize,
          frame_type: frameType,
          frame_long: fLong,
          frame_short: fShort,
          frame_long_override: oOv,
          frame_short_override: pOv
        };
      }

      function fmtNumCell(n) {
        return n > 0 ? String(n) : '';
      }

      function findColorBg(code) {
        var norm = normalizeColorCodeClient(code);
        if (!norm) return 'linear-gradient(135deg,#e5e7eb,#cbd5e1)';
        var m = COLOR_CATALOG.find(function (c) { return c.code === norm; });
        return m ? m.bg : 'linear-gradient(135deg,#c7d2fe,#93c5fd)';
      }

      function updateTechLegends() {
        var t = readTechParams();
        var dh = round1(t.frame_thick + t.tech_gap + t.floor_gap);
        var dw = round1(2 * (t.frame_thick + t.tech_gap) + t.hinge_gap + t.lock_gap);
        byId('dispFrameThick').textContent = fmtComma(t.frame_thick, true);
        byId('dispTechGap').textContent = fmtComma(t.tech_gap, true);
        byId('dispFloorGap').textContent = fmtComma(t.floor_gap, true);
        byId('dispHingeGap').textContent = fmtComma(t.hinge_gap, true);
        byId('dispLockGap').textContent = fmtComma(t.lock_gap, true);
        byId('deductHeightLegend').textContent =
          'Cao cánh = Cao ô chờ - ' + dh + ' mm (Khung ' + round1(t.frame_thick + t.tech_gap) + ' + Hở chân ' + t.floor_gap + ')';
        byId('deductWidthLegend').textContent =
          'Rộng cánh = Rộng ô chờ - ' + dw + ' mm (2 Khung ' + round1(2 * (t.frame_thick + t.tech_gap)) + ' + Hở lề ' + t.hinge_gap + ' + Hở khóa ' + t.lock_gap + ')';
      }

      function defaultDrawingText(code) {
        return 'Xem file bản vẽ kỹ thuật chi tiết đính kèm (Bản vẽ bóc tách kết cấu cánh, khung bao, nẹp và vị trí tim khóa - Mã ĐH: ' + (code || '') + ')';
      }

      function syncDrawingNoteWithOrderCode() {
        if (!drawingNoteTouched) {
          byId('drawingNote').value = defaultDrawingText((byId('orderCode').value || '').trim());
        }
        syncFixedSheetDisplay();
      }

      function syncFixedSheetDisplay() {
        var code = (byId('orderCode').value || '').trim();
        byId('dispCustomerName').textContent = (byId('customerName').value || '').trim();
        byId('dispOrderCode').textContent = code;
        byId('dispOrderDate').textContent = (byId('orderDate').value || '').trim();
        byId('dispDeliveryDate').textContent = (byId('deliveryDate').value || '').trim();
        byId('dispWallNote').textContent = (byId('wallThicknessNote').value || '').trim();
        byId('dispFrameNote').textContent = (byId('frameTypeNote').value || '').trim();
        byId('dispDrawingNote').textContent = (byId('drawingNote').value || '').trim() || defaultDrawingText(code);
        byId('dispPreparedBy').textContent = (byId('preparedBy').value || '').trim() || 'Người lập biểu';
        byId('dispProductionBy').textContent = (byId('productionBy').value || '').trim() || 'Bộ phận sản xuất';
        byId('dispApprovedBy').textContent = (byId('approvedBy').value || '').trim() || 'Tổng Giám đốc - LU KUO CHANG';
        updateTechLegends();
      }

      function getWebHwid() {
        var hwid = '';
        try { hwid = localStorage.getItem(HWID_KEY) || ''; } catch (e) {}
        if (!hwid) {
          hwid = 'WEB-' + Math.random().toString(36).slice(2, 10).toUpperCase();
          try { localStorage.setItem(HWID_KEY, hwid); } catch (e) {}
        }
        return hwid;
      }

      function loadSession() {
        try {
          var sharedRaw = localStorage.getItem(SHARED_SESSION_KEY);
          if (sharedRaw) {
            var sharedParsed = JSON.parse(sharedRaw);
            if (sharedParsed && sharedParsed.account_id && sharedParsed.proof) return sharedParsed;
          }
          var raw = localStorage.getItem(AUTH_KEY);
          if (!raw) return null;
          var parsed = JSON.parse(raw);
          if (parsed && parsed.account_id && parsed.proof) return parsed;
        } catch (e) {}
        return null;
      }

      function saveSession(next) {
        session = next;
        try {
          if (next) {
            if (!next.machine_hwid) next.machine_hwid = getWebHwid();
            var serialized = JSON.stringify(next);
            localStorage.setItem(AUTH_KEY, serialized);
            localStorage.setItem(SHARED_SESSION_KEY, serialized);
            localStorage.setItem(SHARED_HWID_KEY, next.machine_hwid);
          } else {
            localStorage.removeItem(AUTH_KEY);
            localStorage.removeItem(SHARED_SESSION_KEY);
          }
        } catch (e) {}
        updateAuthBadge();
        syncReadOnlyViewerUi();
        if (window.__mnSyncNavLocks) window.__mnSyncNavLocks();
      }

      function formatVnd(n) {
        var val = Math.round(Number(n) || 0);
        return val.toLocaleString('vi-VN') + ' đ';
      }

      function formatDateSlash(d) {
        var dd = String(d.getDate()).padStart(2, '0');
        var mm = String(d.getMonth() + 1).padStart(2, '0');
        var yyyy = d.getFullYear();
        return dd + '/' + mm + '/' + yyyy;
      }

      function generateDefaultOrderCode() {
        var d = new Date();
        var ymd = String(d.getFullYear()) + String(d.getMonth() + 1).padStart(2, '0') + String(d.getDate()).padStart(2, '0');
        var rnd = Math.floor(100 + Math.random() * 900);
        return 'CH-' + ymd + '-' + rnd;
      }

      function setStatus(msg, isErr) {
        var el = byId('statusBar');
        if (!msg) {
          el.className = 'status-bar';
          el.textContent = '';
          return;
        }
        el.textContent = msg;
        el.className = 'status-bar show ' + (isErr ? 'err' : 'ok');
      }

      function escapeHtml(s) {
        return String(s || '')
          .replace(/&/g, '&amp;')
          .replace(/</g, '&lt;')
          .replace(/>/g, '&gt;')
          .replace(/"/g, '&quot;');
      }

      function applyTheme(dark) {
        if (dark) {
          document.body.classList.add('dark-theme');
          byId('themeLabel').textContent = 'Tối';
        } else {
          document.body.classList.remove('dark-theme');
          byId('themeLabel').textContent = 'Sáng';
        }
        try { localStorage.setItem(THEME_KEY, dark ? 'dark' : 'light'); } catch (e) {}
      }

      function updateAuthBadge() {
        var el = byId('authBadgeText');
        if (session && session.account_id) {
          el.textContent = 'TK: ' + session.account_id + ' · DS Đơn';
        } else {
          el.textContent = 'Danh Sách Đơn';
        }
      }

      function updateSumTotals() {
        var totalQty = 0;
        for (var i = 0; i < rows.length; i++) {
          totalQty += Math.max(0, Number(rows[i].qty) || 0);
        }
        var sumTxt = totalQty > 0 ? fmtComma(totalQty, false) : '0';
        byId('sumQty').textContent = sumTxt;
        byId('sumQtyTop').textContent = totalQty > 0 ? sumTxt : '';
      }

      function formatDirLinesHtml(dir) {
        var s = String(dir || '').trim();
        if (!s) return '';
        var up = s.toUpperCase();
        if (up === 'LỀ BÊN TAY PHẢI') return 'LỀ BÊN TAY<br/>PHẢI';
        if (up === 'LỀ BÊN TAY TRÁI') return 'LỀ BÊN TAY<br/>TRÁI';
        return escapeHtml(s);
      }

      function readEditorRow() {
        var doorCode = (byId('edDoorCode').value || '').trim();
        var dtVal = byId('edDoorType') ? byId('edDoorType').value : '';
        var doorType = (dtVal === 'flat' || dtVal === 'cnc') ? dtVal : inferDoorType(doorCode);
        return {
          door_code: doorCode,
          door_type: doorType,
          qty: numOrDef(byId('edQty').value, 0),
          unit: 'Bộ',
          line_total: 0,
          note: '',
          opening_w: numOrDef(byId('edOpenW').value, 0),
          opening_h: numOrDef(byId('edOpenH').value, 0),
          wall_thick: numOrDef(byId('edWallT').value, 0),
          color_code: (byId('edColorCode').value || '').trim(),
          open_dir: (byId('edOpenDir').value || '').trim(),
          lock_type: (byId('edLockType').value || '').trim(),
          frame_long_override: optOverride(byId('edOverrideLong').value),
          frame_short_override: optOverride(byId('edOverrideShort').value)
        };
      }

      function syncEditorControlsState() {
        var isEdit = editingRowIndex >= 0 && editingRowIndex < rows.length;
        var badge = byId('edModeBadge');
        badge.textContent = isEdit ? ('✎ Đang sửa dòng #' + (editingRowIndex + 1)) : '+ Nhập dòng cửa mới';
        badge.classList.toggle('editing', isEdit);
        byId('edCancelEditBtn').style.display = isEdit ? 'inline-block' : 'none';
        byId('edSaveRowBtn').textContent = isEdit ? ('✓ Cập nhật dòng #' + (editingRowIndex + 1)) : '+ Thêm dòng vào phiếu';
        byId('edDupRowBtn').style.display = isEdit ? 'inline-block' : 'none';
        byId('edDelRowBtn').style.display = isEdit ? 'inline-block' : 'none';
      }

      function updateEditorLivePreview() {
        var item = readEditorRow();
        var sp = computeItemSpecs(item, readTechParams());
        byId('edColorSwatch').style.background = findColorBg(item.color_code);
        var leafPart = (sp.opening_w > 0 || sp.opening_h > 0)
          ? (fmtComma(sp.leaf_w, true) + ' × ' + fmtComma(sp.leaf_h, true) + ' mm')
          : '--';
        var boardPart = sp.board_size || '--';
        var framePart = sp.frame_type || '--';
        var barPart = (sp.frame_long > 0 || sp.frame_short > 0)
          ? ('Dài ' + fmtComma(sp.frame_long, true) + ' · Ngắn ' + fmtComma(sp.frame_short, true))
          : '--';
        byId('edLiveSpec').textContent =
          'Cánh SX: ' + leafPart + '  ·  Khổ tấm: ' + boardPart + '  ·  Khung bao: ' + framePart + '  ·  Thanh khung: ' + barPart;
      }

      function loadRowIntoEditor(idx) {
        var r = rows[idx];
        if (!r) return;
        editingRowIndex = idx;
        byId('edDoorCode').value = r.door_code || '';
        var rType = (r.door_type === 'flat' || r.door_type === 'cnc') ? r.door_type : inferDoorType(r.door_code || '');
        if (byId('edDoorType')) byId('edDoorType').value = rType;
        doorTypeTouched = true;
        byId('edOpenW').value = fmtComma(r.opening_w, false);
        byId('edOpenH').value = fmtComma(r.opening_h, false);
        byId('edWallT').value = fmtComma(r.wall_thick, false);
        byId('edQty').value = fmtComma(r.qty, true) || '0';
        byId('edColorCode').value = r.color_code || '';
        var dirSel = byId('edOpenDir');
        var dVal = String(r.open_dir || '').trim();
        if (dVal && !Array.prototype.some.call(dirSel.options, function (o) { return o.value === dVal; })) {
          var opt = document.createElement('option');
          opt.value = dVal;
          opt.textContent = dVal;
          dirSel.appendChild(opt);
        }
        dirSel.value = dVal;
        byId('edLockType').value = r.lock_type || '';
        byId('edOverrideLong').value = r.frame_long_override !== null && r.frame_long_override !== undefined ? fmtComma(r.frame_long_override, true) : '';
        byId('edOverrideShort').value = r.frame_short_override !== null && r.frame_short_override !== undefined ? fmtComma(r.frame_short_override, true) : '';
        syncEditorControlsState();
        updateEditorLivePreview();
        renderSheetTable();
      }

      function clearRowEditor(keepTemplate) {
        editingRowIndex = -1;
        doorTypeTouched = false;
        if (!keepTemplate) {
          byId('edDoorCode').value = '';
          if (byId('edDoorType')) byId('edDoorType').value = 'cnc';
          byId('edColorCode').value = '';
          byId('edOpenDir').value = '';
          byId('edLockType').value = '';
        }
        byId('edOpenW').value = '';
        byId('edOpenH').value = '';
        byId('edWallT').value = '';
        byId('edQty').value = '1';
        byId('edOverrideLong').value = '';
        byId('edOverrideShort').value = '';
        syncEditorControlsState();
        updateEditorLivePreview();
        renderSheetTable();
      }

      function saveEditorRow() {
        var item = readEditorRow();
        if (!item.door_code && item.opening_w <= 0 && item.opening_h <= 0 && !item.color_code) {
          setStatus('Vui lòng nhập Tên sản phẩm hoặc kích thước ô chờ trước khi thêm dòng.', true);
          byId('edDoorCode').focus();
          return;
        }
        if (editingRowIndex >= 0 && editingRowIndex < rows.length) {
          rows[editingRowIndex] = item;
          setStatus('Đã cập nhật dòng #' + (editingRowIndex + 1) + ' trên phiếu.', false);
          clearRowEditor(true);
        } else {
          rows.push(item);
          setStatus('Đã thêm dòng #' + rows.length + ' vào phiếu.', false);
          clearRowEditor(true);
        }
        byId('edOpenW').focus();
      }

      function duplicateEditingRow() {
        if (editingRowIndex < 0 || editingRowIndex >= rows.length) return;
        var item = readEditorRow();
        rows.push(item);
        editingRowIndex = rows.length - 1;
        setStatus('Đã nhân bản thành dòng #' + rows.length + '.', false);
        syncEditorControlsState();
        renderSheetTable();
      }

      function deleteEditingRow() {
        if (editingRowIndex < 0 || editingRowIndex >= rows.length) return;
        var removed = editingRowIndex + 1;
        rows.splice(editingRowIndex, 1);
        clearRowEditor(false);
        setStatus('Đã xóa dòng #' + removed + '.', false);
      }

      function updateAllComputedCells() {
        syncFixedSheetDisplay();
        updateEditorLivePreview();
        renderSheetTable();
      }

      function renderSheetTable() {
        syncFixedSheetDisplay();
        var tbody = byId('orderBody');
        var tech = readTechParams();
        var visualRows = Math.max(rows.length, 10);
        var html = '';
        for (var i = 0; i < visualRows; i++) {
          var isSel = i === editingRowIndex && i < rows.length;
          if (i < rows.length) {
            var r = rows[i];
            var sp = computeItemSpecs(r, tech);
            r.leaf_w = sp.leaf_w;
            r.leaf_h = sp.leaf_h;
            r.board_size = sp.board_size;
            r.frame_type = sp.frame_type;
            r.frame_long = sp.frame_long;
            r.frame_short = sp.frame_short;

            var oIsOv = sp.frame_long_override !== null;
            var pIsOv = sp.frame_short_override !== null;
            var oVal = oIsOv ? fmtComma(sp.frame_long_override, true) : (sp.opening_h > 0 ? fmtComma(sp.frame_long, true) : '');
            var pVal = pIsOv ? fmtComma(sp.frame_short_override, true) : (sp.opening_w > 0 ? fmtComma(sp.frame_short, true) : '');
            var qtyNum = Number(r.qty);
            var qtyTxt = isFinite(qtyNum) ? fmtComma(qtyNum, true) : '';

            var dtTag = (r.door_type === 'flat' || (!r.door_type && inferDoorType(r.door_code || '') === 'flat'))
              ? '<span style="display:inline-block;margin-left:5px;padding:1px 5px;border-radius:4px;font-size:9.5px;font-weight:700;background:#eef2ff;color:#1e3a8a;border:1px solid #c7d2fe;">Phẳng</span>'
              : '<span style="display:inline-block;margin-left:5px;padding:1px 5px;border-radius:4px;font-size:9.5px;font-weight:700;background:#fff1f2;color:#b91c1c;border:1px solid #fecaca;">CNC</span>';
            html += '<tr class="ex-data-row' + (isSel ? ' is-selected' : '') + '" data-row-idx="' + i + '" title="Nhấn để sửa dòng #' + (i + 1) + '">' +
              '<td class="ex-cell-stt">' + (i + 1) + '</td>' +
              '<td class="ex-cell-door">' + escapeHtml(r.door_code || '') + dtTag + '</td>' +
              '<td class="ex-num-lg num-tab">' + escapeHtml(fmtComma(sp.opening_w, false)) + '</td>' +
              '<td class="ex-num-lg num-tab">' + escapeHtml(fmtComma(sp.opening_h, false)) + '</td>' +
              '<td class="ex-num-lg num-tab">' + escapeHtml(fmtComma(sp.wall_thick, false)) + '</td>' +
              '<td class="ex-num-lg num-tab">' + escapeHtml(sp.opening_w > 0 ? fmtComma(sp.leaf_w, true) : '') + '</td>' +
              '<td class="ex-num-lg num-tab">' + escapeHtml(sp.opening_h > 0 ? fmtComma(sp.leaf_h, true) : '') + '</td>' +
              '<td class="ex-color-cell">' + escapeHtml(r.color_code || '') + '</td>' +
              '<td class="ex-qty-cell num-tab">' + escapeHtml(qtyTxt) + '</td>' +
              '<td class="ex-dir-cell">' + formatDirLinesHtml(r.open_dir) + '</td>' +
              '<td class="ex-lock-red">' + escapeHtml(r.lock_type || '') + '</td>' +
              '<td class="ex-mat-navy">' + escapeHtml(sp.board_size) + '</td>' +
              '<td class="ex-mat-navy">' + escapeHtml(sp.frame_type) + '</td>' +
              '<td class="ex-frame-cell num-tab' + (oIsOv ? ' is-ov' : '') + '">' + escapeHtml(oVal) + '</td>' +
              '<td class="ex-frame-cell num-tab' + (pIsOv ? ' is-ov' : '') + '">' + escapeHtml(pVal) + '</td>' +
            '</tr>';
          } else {
            html += '<tr class="ex-data-row" data-row-idx="' + i + '" title="Nhấn để nhập dòng #' + (i + 1) + '">' +
              '<td class="ex-cell-stt">' + (i + 1) + '</td>' +
              '<td class="ex-cell-door"></td>' +
              '<td></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td>' +
            '</tr>';
          }
        }
        tbody.innerHTML = html;
        updateSumTotals();
      }

      function doorSvgHtml(kind) {
        var stroke = '#33449C';
        var metal = '#94A3B8';
        if (kind === 'arch_flat' || kind === 'arch_glass') {
          var aInner = '<path d="M10 80V26A19 19 0 0 1 48 26V80Z" fill="#F5F7FF" stroke="' + stroke + '" stroke-width="2" />';
          aInner += '<path d="M14 80V27A15 15 0 0 1 44 27V80" fill="none" stroke="' + stroke + '" stroke-width="1" />';
          if (kind === 'arch_glass') {
            aInner += '<path d="M21 56V30A8 8 0 0 1 37 30V56Z" fill="#C7DDF0" stroke="' + stroke + '" stroke-width="1.2" />';
          }
          aInner += '<circle cx="19" cy="48" r="2.2" fill="#E10009" />';
          return '<svg width="58" height="86" viewBox="0 0 58 86">' + aInner + '</svg>';
        }
        var inner = '<rect x="10" y="6" width="38" height="74" rx="2" fill="#F5F7FF" stroke="' + stroke + '" stroke-width="2" />';
        if (kind === 'metal1') {
          inner += '<line x1="20" y1="7" x2="20" y2="79" stroke="' + metal + '" stroke-width="1.8" />';
        } else if (kind === 'metal2') {
          inner += '<line x1="18" y1="7" x2="18" y2="79" stroke="' + metal + '" stroke-width="1.5" />' +
                   '<line x1="22" y1="7" x2="22" y2="79" stroke="' + metal + '" stroke-width="1.5" />';
        } else if (kind === 'metal3v') {
          inner += '<line x1="17" y1="7" x2="17" y2="79" stroke="' + metal + '" stroke-width="1.3" />' +
                   '<line x1="21" y1="7" x2="21" y2="79" stroke="' + metal + '" stroke-width="1.3" />' +
                   '<line x1="25" y1="7" x2="25" y2="79" stroke="' + metal + '" stroke-width="1.3" />';
        } else if (kind === 'metal3h') {
          inner += '<line x1="19" y1="7" x2="19" y2="79" stroke="' + metal + '" stroke-width="1.5" />' +
                   '<line x1="11" y1="44" x2="47" y2="44" stroke="' + metal + '" stroke-width="1.4" />' +
                   '<line x1="11" y1="49" x2="47" y2="49" stroke="' + metal + '" stroke-width="1.4" />';
        } else if (kind === 'glass_long' || kind === 'glass') {
          inner += '<rect x="18" y="13" width="11" height="58" rx="1" fill="#C7DDF0" stroke="' + stroke + '" stroke-width="1.3" />';
        } else if (kind === 'glass_small') {
          inner += '<rect x="20" y="14" width="10" height="22" rx="1" fill="#C7DDF0" stroke="' + stroke + '" stroke-width="1.3" />';
        } else if (kind === 'louver') {
          inner += '<rect x="16" y="45" width="26" height="26" stroke="' + stroke + '" stroke-width="1.2" fill="#FFFFFF" />' +
                   '<line x1="18" y1="51" x2="40" y2="51" stroke="' + stroke + '" stroke-width="1.2" />' +
                   '<line x1="18" y1="57" x2="40" y2="57" stroke="' + stroke + '" stroke-width="1.2" />' +
                   '<line x1="18" y1="63" x2="40" y2="63" stroke="' + stroke + '" stroke-width="1.2" />';
        } else if (kind === 'mold1' || kind === 'mold') {
          inner += '<rect x="15" y="12" width="28" height="62" stroke="' + stroke + '" stroke-width="1.4" fill="#FFFFFF" />' +
                   '<rect x="17" y="14" width="24" height="58" stroke="' + stroke + '" stroke-width="0.8" fill="none" />';
        } else if (kind === 'mold2' || kind === 'panel2') {
          inner += '<rect x="15" y="12" width="28" height="36" stroke="' + stroke + '" stroke-width="1.3" fill="#FFFFFF" />' +
                   '<rect x="15" y="52" width="28" height="22" stroke="' + stroke + '" stroke-width="1.3" fill="#FFFFFF" />';
        } else if (kind === 'mold3') {
          inner += '<rect x="15" y="12" width="28" height="26" stroke="' + stroke + '" stroke-width="1.3" fill="#FFFFFF" />' +
                   '<rect x="15" y="41" width="28" height="10" stroke="' + stroke + '" stroke-width="1.3" fill="#FFFFFF" />' +
                   '<rect x="15" y="54" width="28" height="20" stroke="' + stroke + '" stroke-width="1.3" fill="#FFFFFF" />';
        } else if (kind === 'emboss_arch2') {
          inner += '<path d="M16 44V19Q29 12 42 19V44Z" fill="#FFFFFF" stroke="' + stroke + '" stroke-width="1.3" />' +
                   '<rect x="16" y="49" width="26" height="23" fill="#FFFFFF" stroke="' + stroke + '" stroke-width="1.3" />';
        } else if (kind === 'emboss_arch1') {
          inner += '<path d="M16 70V19Q29 12 42 19V70Q29 64 16 70Z" fill="#FFFFFF" stroke="' + stroke + '" stroke-width="1.3" />';
        } else if (kind === 'emboss_rect2') {
          inner += '<rect x="16" y="13" width="26" height="27" fill="#FFFFFF" stroke="' + stroke + '" stroke-width="1.3" />' +
                   '<rect x="16" y="45" width="26" height="27" fill="#FFFFFF" stroke="' + stroke + '" stroke-width="1.3" />';
        } else if (kind === 'emboss_6' || kind === 'panel4') {
          inner += '<rect x="15" y="12" width="12" height="16" stroke="' + stroke + '" stroke-width="1.1" fill="#FFFFFF" />' +
                   '<rect x="31" y="12" width="12" height="16" stroke="' + stroke + '" stroke-width="1.1" fill="#FFFFFF" />' +
                   '<rect x="15" y="32" width="12" height="16" stroke="' + stroke + '" stroke-width="1.1" fill="#FFFFFF" />' +
                   '<rect x="31" y="32" width="12" height="16" stroke="' + stroke + '" stroke-width="1.1" fill="#FFFFFF" />' +
                   '<rect x="15" y="52" width="12" height="20" stroke="' + stroke + '" stroke-width="1.1" fill="#FFFFFF" />' +
                   '<rect x="31" y="52" width="12" height="20" stroke="' + stroke + '" stroke-width="1.1" fill="#FFFFFF" />';
        } else if (kind === 'line3' || kind === 'line5') {
          inner += '<line x1="15" y1="24" x2="43" y2="24" stroke="' + stroke + '" stroke-width="1.4" />' +
                   '<line x1="15" y1="42" x2="43" y2="42" stroke="' + stroke + '" stroke-width="1.4" />' +
                   '<line x1="15" y1="60" x2="43" y2="60" stroke="' + stroke + '" stroke-width="1.4" />';
          if (kind === 'line5') {
            inner += '<line x1="15" y1="33" x2="43" y2="33" stroke="' + stroke + '" stroke-width="1.4" />' +
                     '<line x1="15" y1="51" x2="43" y2="51" stroke="' + stroke + '" stroke-width="1.4" />';
          }
        } else if (kind === 'arch') {
          inner += '<path d="M16 71V30A13 13 0 0 1 42 30V71Z" fill="#C7DDF0" stroke="' + stroke + '" stroke-width="1.4" />';
        }
        inner += '<circle cx="16" cy="43" r="2.2" fill="#E10009" />';
        return '<svg width="58" height="86" viewBox="0 0 58 86">' + inner + '</svg>';
      }

      function renderDoorModal() {
        var cats = [
          'Tất cả',
          'Cửa phẳng',
          'Cửa nẹp kim loại',
          'Cửa phẳng ô kính',
          'Cửa phẳng nẹp chỉ nổi',
          'Cửa hút huỳnh',
          'Cửa vòm cung'
        ];
        var catHtml = '<div class="side-title">Dòng cửa (Catalogue 2027)</div>';
        for (var c = 0; c < cats.length; c++) {
          var name = cats[c];
          var cnt = name === 'Tất cả'
            ? DOOR_CATALOG.length
            : DOOR_CATALOG.filter(function (d) { return d.cat === name; }).length;
          catHtml += '<button type="button" class="cat-btn' + (activeDoorCat === name ? ' active' : '') + '" data-door-cat="' + escapeHtml(name) + '">' + escapeHtml(name) + ' (' + cnt + ')</button>';
        }
        byId('doorCategoryList').innerHTML = catHtml;

        var q = (byId('doorSearch').value || '').trim().toLowerCase();
        var filtered = DOOR_CATALOG.filter(function (d) {
          if (activeDoorCat !== 'Tất cả' && d.cat !== activeDoorCat) return false;
          if (!q) return true;
          return d.code.toLowerCase().indexOf(q) !== -1 || d.name.toLowerCase().indexOf(q) !== -1 || d.desc.toLowerCase().indexOf(q) !== -1 || d.cat.toLowerCase().indexOf(q) !== -1;
        });
        var gridHtml = '';
        for (var i = 0; i < filtered.length; i++) {
          var d = filtered[i];
          gridHtml += '<button type="button" class="door-card" data-pick-door="' + escapeHtml(d.code) + '">' +
            '<div class="door-svg-box">' + doorSvgHtml(d.kind) + '</div>' +
            '<div class="door-card-code">' + escapeHtml(d.code + ' — ' + d.name) + '</div>' +
            '<div class="door-card-desc">' + escapeHtml(d.desc) + '</div>' +
          '</button>';
        }
        byId('doorGrid').innerHTML = gridHtml || '<div class="note">Không tìm thấy mẫu cửa khớp từ khóa.</div>';
      }

      function renderColorModal() {
        var groups = ['Tất cả', 'Bảng 2.3 Mã màu'];
        var grpHtml = '<div class="side-title">Bảng 2.3 (27 mã màu chuẩn)</div>';
        for (var g = 0; g < groups.length; g++) {
          var name = groups[g];
          var cnt = name === 'Tất cả'
            ? COLOR_CATALOG.length
            : COLOR_CATALOG.filter(function (c) { return c.group === name; }).length;
          grpHtml += '<button type="button" class="cat-btn' + (activeColorGroup === name ? ' active' : '') + '" data-color-group="' + escapeHtml(name) + '">' + escapeHtml(name) + ' (' + cnt + ')</button>';
        }
        byId('colorGroupList').innerHTML = grpHtml;

        var q = (byId('colorSearch').value || '').trim().toLowerCase();
        var filtered = COLOR_CATALOG.filter(function (c) {
          if (activeColorGroup !== 'Tất cả' && c.group !== activeColorGroup) return false;
          if (!q) return true;
          return c.code.toLowerCase().indexOf(q) !== -1 || c.name.toLowerCase().indexOf(q) !== -1;
        });
        var gridHtml = '';
        for (var i = 0; i < filtered.length; i++) {
          var c = filtered[i];
          var isSel = selectedColor && selectedColor.code === c.code;
          gridHtml += '<button type="button" class="swatch-card' + (isSel ? ' selected' : '') + '" data-pick-color="' + escapeHtml(c.code) + '">' +
            '<div class="swatch-box" style="background:' + escapeHtml(c.bg) + ';"></div>' +
            '<div class="swatch-code">' + escapeHtml(c.code) + '</div>' +
            '<div class="swatch-name">' + escapeHtml(c.name) + '</div>' +
          '</button>';
        }
        byId('colorGrid').innerHTML = gridHtml || '<div class="note">Không tìm thấy mã màu khớp từ khóa.</div>';
      }

      function openModal(id) {
        var el = byId(id);
        if (!el) return;
        el.classList.add('open');
        el.setAttribute('aria-hidden', 'false');
      }

      function closeModal(id) {
        var el = byId(id);
        if (!el) return;
        el.classList.remove('open');
        el.setAttribute('aria-hidden', 'true');
      }

      function setEditOrderMode(orderObj) {
        if (orderObj) {
          editingOrderId = orderObj.id;
          byId('editOrderText').textContent = 'Đang sửa đơn #' + orderObj.id + ' (' + orderObj.order_code + ')';
          byId('editOrderBanner').classList.add('show');
          byId('submitOrderBtn').textContent = 'Cập Nhật Đơn Hàng #' + orderObj.id;
        } else {
          editingOrderId = null;
          byId('editOrderBanner').classList.remove('show');
          byId('submitOrderBtn').textContent = 'Xác Nhận Gửi Đơn Hàng';
        }
      }

      function resetWholeOrder() {
        setEditOrderMode(null);
        rows = createInitialRows();
        drawingNoteTouched = false;
        var code = generateDefaultOrderCode();
        byId('orderCode').value = code;
        byId('projectName').value = '';
        byId('customerName').value = '';
        byId('customerPhone').value = '';
        byId('customerAddress').value = '';
        byId('orderNote').value = '';
        byId('wallThicknessNote').value = '';
        byId('frameTypeNote').value = '';
        byId('paramFrameThick').value = '27';
        byId('paramTechGap').value = '7';
        byId('paramFloorGap').value = '10';
        byId('paramHingeGap').value = '4';
        byId('paramLockGap').value = '4';
        byId('preparedBy').value = 'Người lập biểu';
        byId('productionBy').value = 'Bộ phận sản xuất';
        byId('approvedBy').value = 'Tổng Giám đốc - LU KUO CHANG';
        syncDrawingNoteWithOrderCode();
        clearRowEditor(false);
      }

      function collectActiveRows() {
        return rows.filter(function (r) {
          return String(r.door_code || '').trim() !== '' ||
            numOrDef(r.opening_w, 0) > 0 ||
            numOrDef(r.opening_h, 0) > 0 ||
            String(r.color_code || '').trim() !== '';
        });
      }

      function collectOrderPayload() {
        var tech = readTechParams();
        var customerName = (byId('customerName').value || '').trim();
        var projectName = (byId('projectName').value || '').trim() || customerName;
        var orderCode = (byId('orderCode').value || '').trim();
        var activeRows = collectActiveRows();
        return {
          order_code: orderCode,
          project_name: projectName,
          customer_name: customerName,
          customer_phone: (byId('customerPhone').value || '').trim(),
          customer_address: (byId('customerAddress').value || '').trim(),
          note: (byId('orderNote').value || '').trim(),
          order_date: (byId('orderDate').value || '').trim(),
          delivery_date: (byId('deliveryDate').value || '').trim(),
          wall_thickness_note: (byId('wallThicknessNote').value || '').trim(),
          frame_type_note: (byId('frameTypeNote').value || '').trim(),
          drawing_note: (byId('drawingNote').value || '').trim() || defaultDrawingText(orderCode),
          prepared_by: (byId('preparedBy').value || '').trim() || 'Người lập biểu',
          production_by: (byId('productionBy').value || '').trim() || 'Bộ phận sản xuất',
          approved_by: (byId('approvedBy').value || '').trim() || 'Tổng Giám đốc - LU KUO CHANG',
          frame_thick: tech.frame_thick,
          tech_gap: tech.tech_gap,
          floor_gap: tech.floor_gap,
          hinge_gap: tech.hinge_gap,
          lock_gap: tech.lock_gap,
          items: activeRows
        };
      }

      function apiHeaders() {
        var h = { 'Content-Type': 'application/json' };
        if (session && session.account_id && session.proof) {
          h['X-Account-Id'] = session.account_id;
          h['X-Account-Hwid'] = session.machine_hwid || getWebHwid();
          h['X-Account-Proof'] = session.proof;
        }
        return h;
      }

      async function submitOrder() {
        if (session && !canCreateOrders()) {
          setStatus('Tài khoản đang ở chế độ Chỉ Xem (viewer). Chỉ Admin mới có thể cấp quyền tạo/gửi đơn.', true);
          return;
        }
        var payload = collectOrderPayload();
        if (!payload.customer_name) {
          setStatus('Vui lòng nhập Tên Khách hàng trên phiếu đặt hàng.', true);
          byId('customerName').focus();
          return;
        }
        if (!payload.customer_phone) {
          setStatus('Vui lòng nhập Số điện thoại để xưởng liên hệ xác nhận.', true);
          byId('customerPhone').focus();
          return;
        }
        var validItems = payload.items.filter(function (x) { return String(x.door_code || '').trim() !== ''; });
        if (validItems.length === 0) {
          setStatus('Phiếu chưa có sản phẩm nào. Hãy nhập mẫu cửa ở Khung 2 và nhấn "+ Thêm dòng vào phiếu".', true);
          var edDoor = byId('edDoorCode');
          if (edDoor) edDoor.focus();
          return;
        }
        payload.items = validItems;

        var btn = byId('submitOrderBtn');
        btn.disabled = true;
        setStatus('Đang gửi đơn hàng lên hệ thống ChinHuei...', false);

        try {
          var isEdit = editingOrderId !== null && session;
          var url = isEdit ? ('/api/v1/orders/' + editingOrderId) : '/api/v1/public/orders';
          var method = isEdit ? 'PUT' : 'POST';
          var res = await fetch(url, {
            method: method,
            headers: apiHeaders(),
            body: JSON.stringify(payload)
          });
          var data = await res.json();
          if (!res.ok || !data.ok) {
            throw new Error(data.error || ('Lỗi HTTP ' + res.status));
          }
          var saved = data.order;
          if (saved && saved.order_code) {
            byId('orderCode').value = saved.order_code;
            syncDrawingNoteWithOrderCode();
          }
          var totalBo = validItems.reduce(function (s, x) { return s + (Number(x.qty) || 0); }, 0);
          setStatus(
            (isEdit ? 'Đã cập nhật đơn ' : 'Đã gửi thành công đơn ') +
            saved.order_code + ' · Tổng: ' + totalBo + ' bộ (' + validItems.length + ' dòng). Đơn đã đồng bộ về Tab 1 trên CHIN HUEI Door Studio!',
            false
          );
          if (isEdit) setEditOrderMode(saved);
        } catch (err) {
          setStatus('Gửi đơn thất bại: ' + (err && err.message ? err.message : String(err)), true);
        } finally {
          btn.disabled = false;
        }
      }

      function syncOrdersModalView() {
        var loginView = byId('ordersLoginView');
        var listView = byId('ordersListView');
        if (session && session.account_id) {
          loginView.style.display = 'none';
          listView.style.display = 'flex';
          byId('loggedUserLabel').textContent = 'Tài khoản: ' + session.account_id;
          fetchOrdersList();
          startOrdersDeltaPolling();
        } else {
          stopOrdersDeltaPolling();
          loginView.style.display = 'flex';
          listView.style.display = 'none';
        }
      }

      async function doLogin() {
        var acc = (byId('loginId').value || '').trim().toLowerCase();
        var pass = byId('loginPass').value || '';
        var st = byId('loginStatus');
        st.textContent = '';
        if (!acc || !pass) {
          st.textContent = 'Vui lòng nhập đầy đủ Tài khoản ID và Mật khẩu.';
          return;
        }
        try {
          var res = await fetch('/api/v1/auth/login', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              account_id: acc,
              password: pass,
              machine_hwid: getWebHwid(),
              machine_name: 'ChinHuei Web Order',
              os_info: navigator.platform || 'Web',
              app_version: 'web-orders-v3'
            })
          });
          var data = await res.json();
          if (!res.ok || !data.ok) {
            if (data && data.code === 'email_not_verified') {
              st.innerHTML = escapeHtml(data.error || 'Gmail chưa được xác nhận.') + ' <a href="/register" style="color:var(--secondary);font-weight:700;">Mở trang Đăng ký / Xác nhận Gmail →</a>';
              return;
            }
            throw new Error(data.error || 'Sai tài khoản hoặc mật khẩu');
          }
          saveSession({
            account_id: data.account_id,
            proof: data.proof,
            role: data.role || 'viewer',
            permissions: data.permissions || [],
            allowed_stages: data.allowed_stages || [],
            access: data.access || null,
            machine_hwid: getWebHwid(),
            full_name: data.customer_name || data.full_name || data.account_id
          });
          byId('loginPass').value = '';
          syncOrdersModalView();
        } catch (err) {
          st.textContent = err && err.message ? err.message : String(err);
        }
      }

      async function fetchOrdersList(opts) {
        opts = opts || {};
        if (!session) return;
        var stEl = byId('ordersListStatus');
        if (!opts.silent) {
          stEl.textContent = 'Đang tải danh sách đơn hàng...';
        }
        var q = encodeURIComponent((byId('ordersSearch').value || '').trim());
        var st = encodeURIComponent(byId('ordersStatusFilter').value || '');
        try {
          var res = await fetch('/api/v1/orders?q=' + q + '&status=' + st, { headers: apiHeaders() });
          var data = await res.json();
          if (res.status === 401) {
            stopOrdersDeltaPolling();
            saveSession(null);
            syncOrdersModalView();
            return;
          }
          if (!res.ok || !data.ok) throw new Error(data.error || ('HTTP ' + res.status));
          if (data.latest_seq !== undefined) {
            lastDeltaSeq = Math.max(lastDeltaSeq, Number(data.latest_seq || 0));
            deltaInitialized = true;
          }
          ordersCache = data.orders || [];
          stEl.textContent = opts.statusMsg || ('Hiển thị ' + ordersCache.length + ' đơn hàng đồng bộ từ Server.');
          renderOrdersList();
        } catch (err) {
          if (!opts.silent) {
            stEl.textContent = 'Lỗi tải danh sách: ' + (err && err.message ? err.message : String(err));
          }
        }
      }

      function workflowProgressBadgeHtml(o) {
        var tot = Number(o.total_units || 0);
        var done = Number(o.completed_units || 0);
        var inU = Number(o.warehouse_in_units || 0);
        var outU = Number(o.warehouse_out_units || 0);
        var iss = Number(o.open_issue_count || 0);
        var badges = [];
        if (iss > 0) {
          badges.push('<span style="display:inline-block;margin-left:6px;padding:1px 6px;border-radius:4px;font-size:11px;font-weight:700;background:#fee2e2;color:#b91c1c;">⚠ ' + iss + ' lỗi</span>');
        }
        var label = '';
        var bg = '#f1f5f9';
        var fg = '#475569';
        if (o.status === 'cancelled') {
          label = 'Đã hủy';
          bg = '#f1f5f9'; fg = '#64748b';
        } else if (o.status === 'completed' || (tot > 0 && outU >= tot)) {
          label = tot > 0 ? ('Xuất kho ' + outU + '/' + tot) : 'Hoàn thành';
          bg = '#dcfce7'; fg = '#15803d';
        } else if (tot > 0 && outU > 0) {
          label = 'Xuất kho ' + outU + '/' + tot;
          bg = '#dcfce7'; fg = '#15803d';
        } else if (tot > 0 && inU >= tot) {
          label = 'Nhập kho ' + inU + '/' + tot;
          bg = '#dcfce7'; fg = '#15803d';
        } else if (tot > 0) {
          label = 'SX ' + done + '/' + tot + ' cánh';
          bg = '#dbeafe'; fg = '#1d4ed8';
        } else if (o.tech_prepared_at) {
          label = 'KT đã duyệt';
          bg = '#dbeafe'; fg = '#1d4ed8';
        } else if (o.sale_confirmed_at) {
          label = 'Chờ KT QR';
          bg = '#fef3c7'; fg = '#b45309';
        } else {
          label = 'Chờ Sale XN';
          bg = '#f1f5f9'; fg = '#475569';
        }
        badges.push('<span style="display:inline-block;margin-left:6px;padding:1px 6px;border-radius:4px;font-size:11px;font-weight:700;background:' + bg + ';color:' + fg + ';">' + escapeHtml(label) + '</span>');
        return badges.join('');
      }

      async function pollOrdersDelta(force) {
        if (!session || !session.proof || deltaInFlight) return;
        if (document.hidden && !force) return;
        deltaInFlight = true;
        try {
          if (!deltaInitialized) {
            var bootRes = await fetch('/api/v1/workflow/delta?bootstrap=1', { headers: apiHeaders() });
            if (bootRes.ok) {
              var bootData = await bootRes.json();
              if (bootData && bootData.ok) {
                lastDeltaSeq = Math.max(lastDeltaSeq, Number(bootData.latest_seq || 0));
                deltaInitialized = true;
              }
            }
            return;
          }
          var res = await fetch('/api/v1/workflow/delta?since=' + lastDeltaSeq, { headers: apiHeaders() });
          if (!res.ok) return;
          var data = await res.json();
          if (!data || !data.ok) return;
          lastDeltaSeq = Math.max(lastDeltaSeq, Number(data.latest_seq || 0));
          var evs = data.events || [];
          if (evs.length > 0) {
            var lastEv = evs[evs.length - 1];
            var tsLabel = (lastEv.created_at || '').slice(11, 19);
            var statusMsg = 'Đồng bộ lúc ' + (tsLabel || 'vừa xong') + ': ' + (lastEv.summary || lastEv.event_type);
            await fetchOrdersList({ silent: true, statusMsg: statusMsg });
            if (editingOrderId && evs.some(function (e) { return Number(e.order_id) === Number(editingOrderId) && e.event_type === 'order.deleted'; })) {
              setEditOrderMode(null);
              setStatus('Đơn hàng đang mở vừa bị xóa trên hệ thống.', true);
            }
          }
        } catch (e) {
        } finally {
          deltaInFlight = false;
        }
      }

      function startOrdersDeltaPolling() {
        if (!session || !session.proof) return;
        if (ordersPollTimer) clearInterval(ordersPollTimer);
        ordersPollTimer = setInterval(function () { pollOrdersDelta(false); }, 3000);
        if (!window.__mnOrdersVisBound) {
          window.__mnOrdersVisBound = true;
          document.addEventListener('visibilitychange', function () {
            if (!document.hidden && session && session.proof) pollOrdersDelta(true);
          });
        }
      }

      function stopOrdersDeltaPolling() {
        if (ordersPollTimer) { clearInterval(ordersPollTimer); ordersPollTimer = null; }
        deltaInitialized = false;
        lastDeltaSeq = 0;
      }

      function canCreateOrders() {
        if (!session) return true;
        if (session.access && typeof session.access.orders_create === 'boolean') {
          return session.access.orders_create;
        }
        var r = String(session.role || '').toLowerCase();
        if (r === 'viewer') return false;
        if (r === 'super_admin' || r === 'production_manager' || r === 'dealer_admin' || r === 'sale' || r === 'technician') return true;
        var perms = Array.isArray(session.permissions) ? session.permissions : [];
        return perms.indexOf('orders.create') !== -1 || perms.indexOf('orders.manage') !== -1;
      }

      function canManageOrders() {
        if (!session) return false;
        if (session.access && typeof session.access.orders_manage === 'boolean') {
          return session.access.orders_manage;
        }
        var r = String(session.role || '').toLowerCase();
        if (r === 'super_admin' || r === 'production_manager' || r === 'dealer_admin' || r === 'sale') return true;
        var perms = Array.isArray(session.permissions) ? session.permissions : [];
        return perms.indexOf('orders.manage') !== -1;
      }

      function syncReadOnlyViewerUi() {
        var banner = byId('viewerReadOnlyBanner');
        var submitBtn = byId('submitOrderBtn');
        var clearBtn = byId('clearRowsBtn');
        var readOnly = !!(session && !canCreateOrders());
        if (banner) {
          if (readOnly) {
            banner.style.display = 'block';
            banner.textContent = '👁 Chế độ Chỉ Xem (' + (session.account_id || 'viewer') + ') — Tài khoản này chưa được Admin cấp quyền tạo/sửa đơn. Chỉ có thể xem danh sách đơn và in phiếu.';
          } else {
            banner.style.display = 'none';
            banner.textContent = '';
          }
        }
        if (submitBtn) submitBtn.disabled = readOnly;
        if (clearBtn) clearBtn.disabled = readOnly;
      }

      async function refreshAccountPermissions() {
        if (!session || !session.proof) return;
        try {
          var res = await fetch('/api/v1/workflow/me', { headers: apiHeaders() });
          if (res.status === 401 || res.status === 403) {
            stopOrdersDeltaPolling();
            saveSession(null);
            return;
          }
          var data = await res.json();
          if (res.ok && data && data.ok && data.actor) {
            session.role = data.actor.role_code || session.role;
            session.permissions = data.actor.permissions || [];
            session.allowed_stages = data.actor.allowed_stages || [];
            session.access = data.actor.access || null;
            session.full_name = data.actor.full_name || session.full_name;
            saveSession(session);
          }
        } catch (e) {}
      }

      function renderOrdersList() {
        var box = byId('ordersListContainer');
        if (ordersCache.length === 0) {
          box.innerHTML = '<div class="note">Chưa có đơn hàng nào khớp bộ lọc.</div>';
          return;
        }
        var allowManage = canManageOrders();
        var html = '';
        for (var i = 0; i < ordersCache.length; i++) {
          var o = ordersCache[i];
          var opts = '';
          var keys = ['new', 'in_production', 'completed', 'cancelled'];
          for (var k = 0; k < keys.length; k++) {
            var code = keys[k];
            opts += '<option value="' + code + '"' + (o.status === code ? ' selected' : '') + '>' + STATUS_LABELS[code] + '</option>';
          }
          var sumBo = (o.items || []).reduce(function (acc, it) { return acc + (Number(it.qty) || 0); }, 0);
          var amtPart = Number(o.total_amount) > 0 ? (' · ' + formatVnd(o.total_amount)) : '';
          var statusCtrlHtml = allowManage
            ? '<select class="ctrl" style="width:130px;height:32px;font-size:12px;" data-status-order="' + o.id + '">' + opts + '</select>'
            : '<span class="note" style="padding:4px 8px;border:1px solid var(--border);border-radius:6px;font-size:11.5px;font-weight:700;">' + escapeHtml(STATUS_LABELS[o.status] || o.status) + '</span>';
          var delBtnHtml = allowManage
            ? '<button type="button" class="mini-btn" style="height:32px;color:var(--alert);" data-delete-order="' + o.id + '">Xóa</button>'
            : '';
          html += '<div class="order-list-item">' +
            '<div>' +
              '<div class="order-item-title">' + escapeHtml(o.order_code) + ' &mdash; ' + escapeHtml(o.project_name) + workflowProgressBadgeHtml(o) + '</div>' +
              '<div class="order-item-sub">Khách: <strong>' + escapeHtml(o.customer_name) + '</strong> · SĐT: ' + escapeHtml(o.customer_phone) + ' · ' + (o.items ? o.items.length : 0) + ' dòng · <strong>' + sumBo + ' bộ</strong>' + amtPart + '</div>' +
            '</div>' +
            '<div class="order-item-right">' +
              statusCtrlHtml +
              '<button type="button" class="mini-btn" style="height:32px;" data-load-order="' + o.id + '">Nạp vào phiếu</button>' +
              delBtnHtml +
            '</div>' +
          '</div>';
        }
        box.innerHTML = html;
      }

      // Populate Datalists from Catalogs & Wire events
      var dList = byId('doorCatalogList');
      if (dList) {
        dList.innerHTML = DOOR_CATALOG.map(function (d) { return '<option value="' + escapeHtml(d.code) + '" label="' + escapeHtml(d.code + ' — ' + d.name) + '"></option>'; }).join('');
      }
      var cList = byId('colorCatalogList');
      if (cList) {
        cList.innerHTML = COLOR_CATALOG.map(function (c) { return '<option value="' + escapeHtml(c.code) + '"></option>'; }).join('');
      }

      var now = new Date();
      var due = new Date(now.getTime() + 5 * 86400000);
      byId('orderDate').value = formatDateSlash(now);
      byId('deliveryDate').value = formatDateSlash(due);
      byId('orderCode').value = generateDefaultOrderCode();
      syncDrawingNoteWithOrderCode();

      var savedTheme = '';
      try { savedTheme = localStorage.getItem(THEME_KEY) || ''; } catch (e) {}
      applyTheme(savedTheme === 'dark');
      updateAuthBadge();
      syncReadOnlyViewerUi();
      if (session && session.proof) {
        refreshAccountPermissions();
        startOrdersDeltaPolling();
      }
      syncEditorControlsState();
      updateEditorLivePreview();
      renderSheetTable();

      byId('themeToggle').addEventListener('click', function () {
        applyTheme(!document.body.classList.contains('dark-theme'));
      });
      ['paramFrameThick', 'paramTechGap', 'paramFloorGap', 'paramHingeGap', 'paramLockGap'].forEach(function (id) {
        byId(id).addEventListener('input', updateAllComputedCells);
      });
      ['customerName', 'customerPhone', 'orderDate', 'deliveryDate', 'projectName', 'customerAddress', 'wallThicknessNote', 'frameTypeNote', 'orderNote', 'preparedBy', 'productionBy', 'approvedBy'].forEach(function (id) {
        byId(id).addEventListener('input', syncFixedSheetDisplay);
      });
      byId('orderCode').addEventListener('input', syncDrawingNoteWithOrderCode);
      byId('drawingNote').addEventListener('input', function () {
        drawingNoteTouched = true;
        syncFixedSheetDisplay();
      });
      byId('resetTechParamsBtn').addEventListener('click', function () {
        byId('paramFrameThick').value = '27';
        byId('paramTechGap').value = '7';
        byId('paramFloorGap').value = '10';
        byId('paramHingeGap').value = '4';
        byId('paramLockGap').value = '4';
        updateAllComputedCells();
        setStatus('Đã khôi phục thông số kỹ thuật mặc định xưởng (27 / 7 / 10 / 4 / 4).', false);
      });

      byId('edDoorCode').addEventListener('input', function () {
        if (!doorTypeTouched && byId('edDoorType')) {
          byId('edDoorType').value = inferDoorType(byId('edDoorCode').value);
        }
        updateEditorLivePreview();
      });
      if (byId('edDoorType')) {
        byId('edDoorType').addEventListener('change', function () {
          doorTypeTouched = true;
          updateEditorLivePreview();
        });
      }
      ['edOpenW', 'edOpenH', 'edWallT', 'edColorCode'].forEach(function (id) {
        byId(id).addEventListener('input', function () {
          syncEditorDoorProductCode();
          updateEditorLivePreview();
        });
      });
      ['edQty', 'edLockType', 'edOverrideLong', 'edOverrideShort'].forEach(function (id) {
        byId(id).addEventListener('input', updateEditorLivePreview);
      });
      byId('edOpenDir').addEventListener('change', updateEditorLivePreview);
      ['edOpenW', 'edOpenH', 'edWallT', 'edOverrideLong', 'edOverrideShort'].forEach(function (id) {
        byId(id).addEventListener('focusout', function () {
          var el = byId(id);
          var raw = parseNumCell(el.value);
          if (raw === '') return;
          el.value = fmtComma(Number(raw), id === 'edOverrideLong' || id === 'edOverrideShort');
        });
      });

      byId('edSaveRowBtn').addEventListener('click', saveEditorRow);
      byId('edDupRowBtn').addEventListener('click', duplicateEditingRow);
      byId('edDelRowBtn').addEventListener('click', deleteEditingRow);
      byId('edClearRowBtn').addEventListener('click', function () {
        clearRowEditor(false);
        byId('edDoorCode').focus();
      });
      byId('edCancelEditBtn').addEventListener('click', function () {
        clearRowEditor(false);
        byId('edDoorCode').focus();
      });

      byId('submitOrderBtn').addEventListener('click', submitOrder);
      byId('exportXlsxBtn').addEventListener('click', function () {
        var payload = collectOrderPayload();
        downloadCompositeOrderXlsx(payload);
        setStatus('Đã xuất file Excel mẫu nhà máy (.xlsx) cho đơn ' + (payload.order_code || 'mới') + '.', false);
      });
      byId('printBtn').addEventListener('click', function () { window.print(); });
      byId('cancelEditOrderBtn').addEventListener('click', function () {
        resetWholeOrder();
        setStatus('Đã chuyển sang tạo phiếu đơn hàng mới.', false);
      });
      byId('clearRowsBtn').addEventListener('click', function () {
        rows = createInitialRows();
        clearRowEditor(false);
        setStatus('Đã làm trống toàn bộ dòng chi tiết trên phiếu.', false);
      });

      byId('orderBody').addEventListener('click', function (ev) {
        var tr = ev.target.closest('tr[data-row-idx]');
        if (!tr) return;
        var idx = Number(tr.getAttribute('data-row-idx'));
        if (idx >= 0 && idx < rows.length) {
          loadRowIntoEditor(idx);
          var edCard = byId('rowEditorCard');
          if (edCard && edCard.scrollIntoView) {
            edCard.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
          }
          setStatus('Đang sửa dòng #' + (idx + 1) + ' ở khung nhập liệu phía trên.', false);
        } else {
          clearRowEditor(false);
          byId('edDoorCode').focus();
        }
      });

      function openDoors() {
        renderDoorModal();
        openModal('doorModal');
      }
      function openColors() {
        renderColorModal();
        openModal('colorModal');
      }
      function openOrders() {
        syncOrdersModalView();
        openModal('ordersModal');
      }
      byId('edPickDoorBtn').addEventListener('click', openDoors);
      byId('navDoorBtn').addEventListener('click', openDoors);
      byId('edPickColorBtn').addEventListener('click', openColors);
      byId('navColorBtn').addEventListener('click', openColors);
      byId('openOrdersModalBtn').addEventListener('click', openOrders);
      byId('openOrdersTopBtn').addEventListener('click', openOrders);

      byId('doorCategoryList').addEventListener('click', function (ev) {
        var btn = ev.target.closest('[data-door-cat]');
        if (!btn) return;
        activeDoorCat = btn.getAttribute('data-door-cat') || 'Tất cả';
        renderDoorModal();
      });
      byId('doorSearch').addEventListener('input', renderDoorModal);
      byId('doorGrid').addEventListener('click', function (ev) {
        var card = ev.target.closest('[data-pick-door]');
        if (!card) return;
        var code = card.getAttribute('data-pick-door');
        var found = DOOR_CATALOG.find(function (d) { return d.code === code; });
        if (found) {
          byId('edDoorCode').value = found.code;
          doorTypeTouched = false;
          if (byId('edDoorType')) byId('edDoorType').value = inferDoorType(found.code);
          if (numOrDef(byId('edQty').value, 0) <= 0) byId('edQty').value = '1';
          syncEditorDoorProductCode();
          updateEditorLivePreview();
          closeModal('doorModal');
          byId('edOpenW').focus();
          setStatus('Đã chọn mẫu "' + byId('edDoorCode').value + '" vào khung nhập chi tiết.', false);
        }
      });

      byId('colorGroupList').addEventListener('click', function (ev) {
        var btn = ev.target.closest('[data-color-group]');
        if (!btn) return;
        activeColorGroup = btn.getAttribute('data-color-group') || 'Tất cả';
        renderColorModal();
      });
      byId('colorSearch').addEventListener('input', renderColorModal);
      byId('colorGrid').addEventListener('click', function (ev) {
        var card = ev.target.closest('[data-pick-color]');
        if (!card) return;
        var code = card.getAttribute('data-pick-color');
        selectedColor = COLOR_CATALOG.find(function (c) { return c.code === code; }) || null;
        if (selectedColor) {
          byId('edColorCode').value = selectedColor.code;
          syncEditorDoorProductCode();
          updateEditorLivePreview();
          setStatus('Đã chọn mã màu "' + selectedColor.code + '" vào khung nhập chi tiết.', false);
        }
        closeModal('colorModal');
      });

      byId('doLoginBtn').addEventListener('click', doLogin);
      byId('loginPass').addEventListener('keydown', function (ev) {
        if (ev.key === 'Enter') doLogin();
      });
      byId('refreshOrdersBtn').addEventListener('click', fetchOrdersList);
      byId('ordersSearch').addEventListener('input', fetchOrdersList);
      byId('ordersStatusFilter').addEventListener('change', fetchOrdersList);
      byId('logoutBtn').addEventListener('click', function () {
        stopOrdersDeltaPolling();
        if (session && session.account_id) {
          fetch('/api/v1/auth/logout', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ account_id: session.account_id, machine_hwid: getWebHwid() })
          }).catch(function () {});
        }
        saveSession(null);
        setEditOrderMode(null);
        syncOrdersModalView();
      });

      byId('ordersListContainer').addEventListener('click', async function (ev) {
        var loadBtn = ev.target.closest('[data-load-order]');
        if (loadBtn) {
          var oid = Number(loadBtn.getAttribute('data-load-order'));
          var found = ordersCache.find(function (o) { return o.id === oid; });
          if (found) {
            byId('orderCode').value = found.order_code || '';
            byId('projectName').value = found.project_name || '';
            byId('customerName').value = found.customer_name || '';
            byId('customerPhone').value = found.customer_phone || '';
            byId('customerAddress').value = found.customer_address || '';
            byId('orderNote').value = found.note || '';
            byId('orderDate').value = found.order_date || byId('orderDate').value;
            byId('deliveryDate').value = found.delivery_date || byId('deliveryDate').value;
            byId('wallThicknessNote').value = found.wall_thickness_note || '';
            byId('frameTypeNote').value = found.frame_type_note || '';
            byId('paramFrameThick').value = String(numOrDef(found.frame_thick, 27));
            byId('paramTechGap').value = String(numOrDef(found.tech_gap, 7));
            byId('paramFloorGap').value = String(numOrDef(found.floor_gap, 10));
            byId('paramHingeGap').value = String(numOrDef(found.hinge_gap, 4));
            byId('paramLockGap').value = String(numOrDef(found.lock_gap, 4));
            byId('preparedBy').value = found.prepared_by || 'Người lập biểu';
            byId('productionBy').value = found.production_by || 'Bộ phận sản xuất';
            byId('approvedBy').value = found.approved_by || 'Tổng Giám đốc - LU KUO CHANG';
            if (found.drawing_note) {
              drawingNoteTouched = true;
              byId('drawingNote').value = found.drawing_note;
            } else {
              drawingNoteTouched = false;
              syncDrawingNoteWithOrderCode();
            }
            rows = (found.items || []).map(function (it) {
              return {
                door_code: it.door_code,
                door_type: (it.door_type === 'flat' || it.door_type === 'cnc') ? it.door_type : inferDoorType(it.door_code || ''),
                qty: it.qty,
                unit: it.unit || 'Bộ',
                line_total: Number(it.line_total || 0),
                note: it.note || '',
                opening_w: numOrDef(it.opening_w, 0),
                opening_h: numOrDef(it.opening_h, 0),
                wall_thick: numOrDef(it.wall_thick, 0),
                color_code: it.color_code || '',
                open_dir: it.open_dir || '',
                lock_type: it.lock_type || '',
                frame_long_override: optOverride(it.frame_long_override),
                frame_short_override: optOverride(it.frame_short_override)
              };
            });
            if (rows.length === 0) rows = createInitialRows();
            setEditOrderMode(found);
            closeModal('ordersModal');
            clearRowEditor(false);
            setStatus('Đã nạp đơn ' + found.order_code + ' vào phiếu.', false);
          }
          return;
        }
        var delBtn = ev.target.closest('[data-delete-order]');
        if (delBtn) {
          var delId = Number(delBtn.getAttribute('data-delete-order'));
          if (!confirm('Xóa đơn hàng #' + delId + '?')) return;
          var res = await fetch('/api/v1/orders/' + delId, { method: 'DELETE', headers: apiHeaders() });
          if (res.ok) {
            if (editingOrderId === delId) setEditOrderMode(null);
            fetchOrdersList();
          }
        }
      });

      byId('ordersListContainer').addEventListener('change', async function (ev) {
        var sel = ev.target.closest('[data-status-order]');
        if (!sel) return;
        var oid = Number(sel.getAttribute('data-status-order'));
        await fetch('/api/v1/orders/' + oid + '/status', {
          method: 'PATCH',
          headers: apiHeaders(),
          body: JSON.stringify({ status: sel.value })
        });
      });

      document.addEventListener('click', function (ev) {
        var closeTarget = ev.target.closest('[data-close]');
        if (closeTarget) {
          closeModal(closeTarget.getAttribute('data-close'));
          return;
        }
        if (ev.target.classList && ev.target.classList.contains('modal-backdrop')) {
          closeModal(ev.target.id);
        }
      });
      document.addEventListener('keydown', function (ev) {
        if (ev.key === 'Escape') {
          closeModal('doorModal');
          closeModal('colorModal');
          closeModal('ordersModal');
        }
      });
${ORDER_XLSX_CLIENT_JS}
    })();
  </script>
</body>
</html>
`;
