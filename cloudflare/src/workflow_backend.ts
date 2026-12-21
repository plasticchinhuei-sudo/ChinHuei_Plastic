import { QR_SVG_INLINE_JS } from './qr_svg_inline';

export interface WorkflowEnv {
  DB: D1Database;
  UPDATES_BUCKET: R2Bucket;
  ADMIN_API_KEY: string;
  LICENSE_SIGNING_SECRET: string;
}

const CATALOG_STYLE_CODES = new Set([
  'W1', 'T01', 'T02', 'T03', 'T04',
  'C1', 'C2', 'LS1', 'E1', 'E2', 'E3',
  'F1', 'F2', 'F3', 'F4', 'V1', 'V2',
]);

const LEGACY_STYLE_ALIAS: Record<string, string> = {
  T03A: 'T03',
  T03B: 'T04',
  F1A: 'F1',
  F1B: 'F2',
  F1C: 'F3',
  F1D: 'F4',
};

const CATALOG_COLOR_CODES = [
  'T05', 'S12', 'S15', 'W06', 'W18', 'W20', 'W23', 'W24', 'W36', 'W39', 'W40', 'W43',
  'W45', 'W71', 'DW06', 'DY01', 'DY02', 'DY06', 'DC02', 'DC03', 'DB01', 'DB02',
  'DB03', 'DB05', 'CHERRY', 'GREY', 'BLACK',
] as const;

const HINOKI_COLOR_ALIAS: Record<string, string> = {
  CH05: 'W06', CH06: 'W18', CH07: 'W20', CH08: 'W23', CH09: 'W24', CH10: 'W36',
  CH11: 'W39', CH12: 'W40', CH13: 'W43', CH14: 'W45', CH15: 'W71',
};

export function frameFromWall(wallThick: number): { frameNum: number; frameType: string } | null {
  if (!Number.isFinite(wallThick) || wallThick <= 0) return null;
  if (wallThick <= 115) return { frameNum: 100, frameType: 'Khung 100' };
  if (wallThick <= 145) return { frameNum: 122, frameType: 'Khung 122' };
  if (wallThick <= 185) return { frameNum: 160, frameType: 'Khung 160' };
  if (wallThick <= 260) return { frameNum: 202, frameType: 'Khung 202' };
  return { frameNum: Math.max(1, Math.round(wallThick)), frameType: 'Đặt riêng' };
}

export function normalizeColorCode(raw: string): string {
  const t = String(raw || '').trim();
  if (!t) return '';
  const up = t.toUpperCase();
  if ((CATALOG_COLOR_CODES as readonly string[]).includes(up)) return up;
  const tokens = up.split(/[^A-Z0-9]+/).filter(Boolean);
  for (const tok of tokens) {
    if ((CATALOG_COLOR_CODES as readonly string[]).includes(tok)) return tok;
  }
  for (const tok of tokens) {
    if (HINOKI_COLOR_ALIAS[tok]) return HINOKI_COLOR_ALIAS[tok];
  }
  return up;
}

export interface ParsedDoorProductCode {
  styleCode: string;
  frameNum: number;
  frameType: string;
  openingW: number;
  openingH: number;
  colorCode: string;
}

export function parseDoorProductCode(raw: string): ParsedDoorProductCode | null {
  const parts = String(raw || '').trim().split('-').map((p) => p.trim());
  if (parts.length < 3 || parts.length > 4) return null;
  let style = parts[0].toUpperCase();
  style = LEGACY_STYLE_ALIAS[style] || style;
  if (!CATALOG_STYLE_CODES.has(style)) return null;
  if (!/^\d{2,4}$/.test(parts[1])) return null;
  const frameNum = Number(parts[1]);
  if (!Number.isFinite(frameNum) || frameNum <= 0) return null;
  const dims = parts[2];
  if (!/^\d{6,8}$/.test(dims)) return null;
  const splitAt = dims.length === 8 ? 4 : 3;
  const w = Number(dims.slice(0, splitAt));
  const h = Number(dims.slice(splitAt));
  if (w < 300 || w > 3000 || h < 500 || h > 4000) return null;
  const frameType =
    frameNum === 100 || frameNum === 122 || frameNum === 160 || frameNum === 202 || frameNum === 120
      ? `Khung ${frameNum}`
      : `Khung ${frameNum}`;
  const colorCode = parts.length === 4 ? normalizeColorCode(parts[3]) : '';
  return { styleCode: style, frameNum, frameType, openingW: w, openingH: h, colorCode };
}

export function composeDoorProductCode(
  doorCode: string,
  wallThick: number,
  openingW: number,
  openingH: number,
  colorCode: string,
): string | null {
  const up = String(doorCode || '').trim().toUpperCase();
  const style = LEGACY_STYLE_ALIAS[up] || up;
  if (!CATALOG_STYLE_CODES.has(style)) return null;
  const fr = frameFromWall(wallThick);
  if (!fr || !Number.isFinite(openingW) || !Number.isFinite(openingH) || openingW <= 0 || openingH <= 0) {
    return null;
  }
  const base = `${style}-${fr.frameNum}-${Math.round(openingW)}${Math.round(openingH)}`;
  const col = normalizeColorCode(colorCode);
  return col ? `${base}-${col}` : base;
}

export function inferDoorType(doorCode: string): 'cnc' | 'flat' {
  const trimmed = String(doorCode || '').trim();
  const parsed = parseDoorProductCode(trimmed);
  if (parsed) {
    return parsed.styleCode === 'W1' ? 'flat' : 'cnc';
  }
  const rawHead = trimmed.split('-')[0].trim().toUpperCase();
  const head = LEGACY_STYLE_ALIAS[rawHead] || rawHead;
  if (CATALOG_STYLE_CODES.has(head)) {
    return head === 'W1' ? 'flat' : 'cnc';
  }
  const s = trimmed
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/g, 'd');
  if (
    s.includes('cnc') ||
    s.includes('huynh') ||
    s.includes('hut') ||
    s.includes('thuvien') ||
    s.includes('tvc') ||
    s.includes('vom') ||
    s.includes('kinh') ||
    s.includes('la sach') ||
    s.includes('khac') ||
    s.includes('ranh') ||
    s.includes('nep') ||
    s.includes('soc') ||
    s.includes('chi noi')
  ) {
    return 'cnc';
  }
  if (s.includes('phang') || s.includes('flush')) {
    return 'flat';
  }
  return 'cnc';
}

export const WORKFLOW_STAGES = [
  { code: 'sale_confirm', label: 'Nhận đơn', fullLabel: 'Bước 1: Nhận đơn hàng (App PC)', roleLabel: 'NV Sale', kind: 'order' },
  { code: 'tech_prepare', label: 'Triển khai BV', fullLabel: 'Bước 2: Triển khai bản vẽ & QR (App PC)', roleLabel: 'NV Kỹ thuật', kind: 'order' },
  { code: 'panel_cut', label: 'Cắt tấm', fullLabel: 'Cắt tấm', roleLabel: 'NV Cắt tấm', kind: 'unit' },
  { code: 'edge_banding', label: 'Dán cạnh', fullLabel: 'Dán cạnh', roleLabel: 'NV Dán cạnh', kind: 'unit' },
  { code: 'lock_drilling', label: 'Khoan / Đục khóa', fullLabel: 'Khoan khóa (CNC) / Đục khóa (Phẳng)', roleLabel: 'NV Khóa', kind: 'unit' },
  { code: 'cnc_cut', label: 'Chạy CNC', fullLabel: 'Chạy CNC (Cửa CNC)', roleLabel: 'NV CNC', kind: 'unit' },
  { code: 'film_lamination', label: 'Hút da', fullLabel: 'Hút da (Cửa CNC)', roleLabel: 'NV Hút da', kind: 'unit' },
  { code: 'packing', label: 'Đóng hộp TP', fullLabel: 'Đóng hộp thành phẩm', roleLabel: 'NV Đóng gói', kind: 'unit' },
] as const;

export const CNC_UNIT_PIPELINE_ORDER = [
  'panel_cut',
  'edge_banding',
  'lock_drilling',
  'cnc_cut',
  'film_lamination',
  'packing',
] as const;

export const FLAT_UNIT_PIPELINE_ORDER = [
  'panel_cut',
  'edge_banding',
  'lock_drilling',
  'packing',
] as const;

export const UNIT_PIPELINE_ORDER = CNC_UNIT_PIPELINE_ORDER;

export const WORKSHOP_STAGE_ORDER = CNC_UNIT_PIPELINE_ORDER;

export function normalizeDoorType(raw?: string | null, doorCode = ''): 'cnc' | 'flat' {
  const s = (raw || '').trim().toLowerCase();
  if (s === 'flat') return 'flat';
  if (s === 'cnc') return 'cnc';
  return inferDoorType(doorCode);
}

export function pipelineForDoorType(doorType?: string | null): readonly string[] {
  return doorType === 'flat' ? FLAT_UNIT_PIPELINE_ORDER : CNC_UNIT_PIPELINE_ORDER;
}

export function stageLabelForDoorType(code: string, doorType?: string | null): string {
  if (code === 'lock_drilling') {
    if (doorType === 'flat') return 'Đục khóa';
    if (doorType === 'cnc') return 'Khoan khóa';
    return 'Khoan / Đục khóa';
  }
  return WORKFLOW_STAGES.find((s) => s.code === code)?.label ?? code;
}

const ALL_STAGE_CODES: string[] = WORKFLOW_STAGES.map((s) => s.code);

const ROLE_DEFAULT_STAGES: Record<string, string[]> = {
  super_admin: ALL_STAGE_CODES,
  production_manager: ALL_STAGE_CODES,
  dealer_admin: ['sale_confirm'],
  sale: ['sale_confirm'],
  technician: ['tech_prepare', 'panel_cut', 'cnc_cut'],
  panel_cut_operator: ['panel_cut'],
  cnc_operator: ['cnc_cut'],
  film_operator: ['film_lamination'],
  edge_operator: ['edge_banding'],
  lock_operator: ['lock_drilling'],
  clean_pack_operator: ['packing'],
  warehouse_staff: ['packing'],
};

const PERM_TO_STAGE: Record<string, string> = {
  'workflow.sale.confirm': 'sale_confirm',
  'workflow.tech.prepare': 'tech_prepare',
  'workflow.step.panel_cut': 'panel_cut',
  'workflow.step.edge': 'edge_banding',
  'workflow.step.lock': 'lock_drilling',
  'workflow.step.cnc': 'cnc_cut',
  'workflow.step.film': 'film_lamination',
  'workflow.step.pack': 'packing',
};

const KEY_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';

const CORS_HEADERS: Record<string, string> = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, POST, PUT, PATCH, DELETE, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type, X-Admin-Key, X-Account-Id, X-Account-Hwid, X-Account-Proof',
};

function jsonRes(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: { 'Content-Type': 'application/json; charset=utf-8', ...CORS_HEADERS },
  });
}

function errRes(message: string, status = 400, extra: Record<string, unknown> = {}): Response {
  return jsonRes({ ok: false, error: message, ...extra }, status);
}

function nowIso(): string {
  return new Date().toISOString().replace(/\.\d{3}Z$/, 'Z');
}

function toBase64Url(bytes: Uint8Array): string {
  let bin = '';
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
  return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(str: string): Uint8Array {
  const norm = str.replace(/-/g, '+').replace(/_/g, '/');
  const pad = norm.length % 4 === 0 ? '' : '='.repeat(4 - (norm.length % 4));
  const bin = atob(norm + pad);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

function constantTimeBytesEqual(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) diff |= a[i] ^ b[i];
  return diff === 0;
}

async function sha256Bytes(input: string): Promise<Uint8Array> {
  const buf = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(input));
  return new Uint8Array(buf);
}

async function constantTimeEqual(a: string, b: string): Promise<boolean> {
  if (!a || !b) return false;
  const [ha, hb] = await Promise.all([sha256Bytes(a), sha256Bytes(b)]);
  return constantTimeBytesEqual(ha, hb);
}

async function hmacSignHex(message: string, secret: string): Promise<string> {
  const key = await crypto.subtle.importKey(
    'raw',
    new TextEncoder().encode(secret || 'chinhuei_wf_fallback'),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign'],
  );
  const sig = await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(message));
  return toBase64Url(new Uint8Array(sig)).slice(0, 24);
}

async function verifySignedProof<T>(token: string, secret: string): Promise<T | null> {
  const parts = token.split('.');
  if (parts.length !== 2) return null;
  const [payloadB64, sigB64] = parts;
  try {
    const key = await crypto.subtle.importKey(
      'raw',
      new TextEncoder().encode(secret),
      { name: 'HMAC', hash: 'SHA-256' },
      false,
      ['sign'],
    );
    const expected = new Uint8Array(
      await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(payloadB64)),
    );
    const actual = fromBase64Url(sigB64);
    if (!constantTimeBytesEqual(expected, actual)) return null;
    const decoded = new TextDecoder().decode(fromBase64Url(payloadB64));
    return JSON.parse(decoded) as T;
  } catch {
    return null;
  }
}

async function readJson<T>(request: Request): Promise<T | null> {
  try {
    return (await request.json()) as T;
  } catch {
    return null;
  }
}

function randomQrToken(): string {
  const bytes = new Uint8Array(11);
  crypto.getRandomValues(bytes);
  let out = 'U';
  for (let i = 0; i < bytes.length; i++) {
    out += KEY_ALPHABET[bytes[i] % KEY_ALPHABET.length];
  }
  return out;
}

function pad2(n: number): string {
  return String(Math.max(0, Math.floor(n))).padStart(2, '0');
}

function canonicalWingCode(itemStt: number, unitIndex: number, unitTotal: number): string {
  return `D${pad2(itemStt)}-${pad2(unitIndex)}/${pad2(unitTotal)}`;
}

function canonicalQrToken(orderCode: string, itemStt: number, unitIndex: number, unitTotal: number): string {
  return `${orderCode}|${canonicalWingCode(itemStt, unitIndex, unitTotal)}`;
}

function buildWingQrUrl(
  origin: string,
  orderCode: string,
  itemStt: number,
  unitIndex: number,
  unitTotal: number,
  doorCode: string,
): string {
  const base = origin.trim().replace(/\/+$/, '');
  const wing = canonicalWingCode(itemStt, unitIndex, unitTotal);
  const door = (doorCode || '').trim().slice(0, 64);
  return `${base}/m?ord=${encodeURIComponent(orderCode)}&wing=${encodeURIComponent(wing)}&door=${encodeURIComponent(door)}`;
}

function parseScanQueryParts(rawQuery: string): {
  raw: string;
  normalizedToken: string;
  orderCode: string;
  itemStt: number;
  unitIndex: number;
  unitTotal: number;
  doorCode: string;
  parsedProduct: ParsedDoorProductCode | null;
} {
  let s = String(rawQuery || '').trim();
  let doorFromQuery = '';
  if (s.includes('ord=')) {
    try {
      const u = new URL(s.startsWith('http') ? s : s.startsWith('/') ? `https://x${s}` : `https://x/?${s.replace(/^\?/, '')}`);
      const ordParam = (u.searchParams.get('ord') || '').trim();
      const wingParam = (u.searchParams.get('wing') || '').trim();
      doorFromQuery = (u.searchParams.get('door') || '').trim();
      if (ordParam) {
        s = wingParam ? `${ordParam}|${wingParam}` : ordParam;
      }
    } catch {
      // keep raw
    }
  } else {
    const slashS = s.match(/\/s\/(.+)$/);
    if (slashS) {
      try {
        s = decodeURIComponent(slashS[1]).trim();
      } catch {
        s = slashS[1].trim();
      }
    }
  }

  if (s.includes('|')) {
    const parts = s.split('|').map((p) => p.trim());
    const orderCode = parts[0] || '';
    const wingPart = parts[1] || '';
    const doorPart = parts[2] || doorFromQuery;
    const wm = wingPart.match(/^D(\d+)-(\d+)(?:\/(\d+))?$/i);
    return {
      raw: s,
      normalizedToken: orderCode && wingPart ? `${orderCode}|${wingPart}` : s,
      orderCode,
      itemStt: wm ? Number(wm[1]) : 0,
      unitIndex: wm ? Number(wm[2]) : 0,
      unitTotal: wm && wm[3] ? Number(wm[3]) : 0,
      doorCode: doorPart,
      parsedProduct: parseDoorProductCode(doorPart || s),
    };
  }

  const um = s.match(/^(.+)-D(\d+)-(\d+)(?:\/(\d+))?$/i);
  if (um) {
    return {
      raw: s,
      normalizedToken: s,
      orderCode: um[1].trim(),
      itemStt: Number(um[2]),
      unitIndex: Number(um[3]),
      unitTotal: um[4] ? Number(um[4]) : 0,
      doorCode: doorFromQuery,
      parsedProduct: parseDoorProductCode(doorFromQuery),
    };
  }

  const pureProduct = parseDoorProductCode(s);
  if (pureProduct) {
    return {
      raw: s,
      normalizedToken: s,
      orderCode: '',
      itemStt: 0,
      unitIndex: 0,
      unitTotal: 0,
      doorCode: s,
      parsedProduct: pureProduct,
    };
  }

  return {
    raw: s,
    normalizedToken: s,
    orderCode: s,
    itemStt: 0,
    unitIndex: 0,
    unitTotal: 0,
    doorCode: doorFromQuery,
    parsedProduct: parseDoorProductCode(doorFromQuery),
  };
}

function registerUnitLookupKeys(map: Map<string, UnitRow>, orderCode: string, units: UnitRow[]): void {
  for (const u of units) {
    if (u.qr_token) map.set(u.qr_token.toUpperCase(), u);
    if (u.unit_code) map.set(u.unit_code.toUpperCase(), u);
    const wing = canonicalWingCode(u.item_stt, u.unit_index, u.unit_total);
    map.set(wing.toUpperCase(), u);
    if (orderCode) {
      map.set(`${orderCode}|${wing}`.toUpperCase(), u);
      map.set(`${orderCode}|D${pad2(u.item_stt)}-${pad2(u.unit_index)}`.toUpperCase(), u);
    }
  }
}

function stageLabel(code: string): string {
  return WORKFLOW_STAGES.find((s) => s.code === code)?.label ?? code;
}

function escHtml(s: unknown): string {
  return String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

let workflowSchemaReady = false;

const ORDER_WF_EXTRA_COLUMNS: readonly [string, string][] = [
  ['workflow_stage', "TEXT NOT NULL DEFAULT 'new'"],
  ['sale_confirmed_by', "TEXT NOT NULL DEFAULT ''"],
  ['sale_confirmed_at', "TEXT NOT NULL DEFAULT ''"],
  ['sale_confirm_note', "TEXT NOT NULL DEFAULT ''"],
  ['tech_prepared_by', "TEXT NOT NULL DEFAULT ''"],
  ['tech_prepared_at', "TEXT NOT NULL DEFAULT ''"],
  ['total_units', 'INTEGER NOT NULL DEFAULT 0'],
  ['completed_units', 'INTEGER NOT NULL DEFAULT 0'],
  ['warehouse_in_units', 'INTEGER NOT NULL DEFAULT 0'],
  ['warehouse_out_units', 'INTEGER NOT NULL DEFAULT 0'],
  ['open_issue_count', 'INTEGER NOT NULL DEFAULT 0'],
];

export async function ensureWorkflowTables(db: D1Database): Promise<void> {
  if (workflowSchemaReady) return;
  await db.batch([
    db.prepare(
      `CREATE TABLE IF NOT EXISTS user_stage_permissions (
        user_id INTEGER NOT NULL,
        stage_code TEXT NOT NULL,
        can_confirm INTEGER NOT NULL DEFAULT 1,
        can_report_issue INTEGER NOT NULL DEFAULT 1,
        can_resolve_issue INTEGER NOT NULL DEFAULT 0,
        updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        PRIMARY KEY (user_id, stage_code),
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
      )`,
    ),
    db.prepare(
      `CREATE TABLE IF NOT EXISTS order_units (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        order_id INTEGER NOT NULL,
        order_item_id INTEGER NOT NULL,
        item_stt INTEGER NOT NULL DEFAULT 1,
        unit_index INTEGER NOT NULL,
        unit_total INTEGER NOT NULL,
        unit_code TEXT NOT NULL UNIQUE,
        qr_token TEXT NOT NULL UNIQUE,
        door_code TEXT NOT NULL DEFAULT '',
        door_type TEXT NOT NULL DEFAULT 'cnc',
        leaf_w REAL NOT NULL DEFAULT 0,
        leaf_h REAL NOT NULL DEFAULT 0,
        opening_w REAL NOT NULL DEFAULT 0,
        opening_h REAL NOT NULL DEFAULT 0,
        wall_thick REAL NOT NULL DEFAULT 0,
        color_code TEXT NOT NULL DEFAULT '',
        open_dir TEXT NOT NULL DEFAULT '',
        lock_type TEXT NOT NULL DEFAULT '',
        frame_type TEXT NOT NULL DEFAULT '',
        frame_long REAL NOT NULL DEFAULT 0,
        frame_short REAL NOT NULL DEFAULT 0,
        nesting_sheet_no INTEGER NOT NULL DEFAULT 0,
        gcode_file TEXT NOT NULL DEFAULT '',
        current_stage TEXT NOT NULL DEFAULT 'panel_cut',
        completed_stages_json TEXT NOT NULL DEFAULT '[]',
        unit_status TEXT NOT NULL DEFAULT 'pending',
        open_issue_id INTEGER DEFAULT NULL,
        last_actor_id INTEGER DEFAULT NULL,
        last_actor_name TEXT NOT NULL DEFAULT '',
        last_action_at TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE
      )`,
    ),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_order_units_order ON order_units(order_id, item_stt, unit_index)`),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_order_units_qr ON order_units(qr_token)`),
    db.prepare(
      `CREATE TABLE IF NOT EXISTS unit_step_events (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        client_event_id TEXT UNIQUE,
        order_id INTEGER NOT NULL,
        unit_id INTEGER DEFAULT NULL,
        stage_code TEXT NOT NULL,
        action TEXT NOT NULL,
        actor_user_id INTEGER DEFAULT NULL,
        actor_name TEXT NOT NULL DEFAULT '',
        note TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE
      )`,
    ),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_unit_step_events_order ON unit_step_events(order_id, id DESC)`),
    db.prepare(
      `CREATE TABLE IF NOT EXISTS unit_issues (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        order_id INTEGER NOT NULL,
        unit_id INTEGER NOT NULL,
        unit_code TEXT NOT NULL DEFAULT '',
        stage_code TEXT NOT NULL,
        category TEXT NOT NULL,
        severity TEXT NOT NULL DEFAULT 'rework',
        description TEXT NOT NULL DEFAULT '',
        photo_r2_key TEXT NOT NULL DEFAULT '',
        status TEXT NOT NULL DEFAULT 'open',
        reported_by INTEGER DEFAULT NULL,
        reported_by_name TEXT NOT NULL DEFAULT '',
        reported_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        resolved_by INTEGER DEFAULT NULL,
        resolved_by_name TEXT NOT NULL DEFAULT '',
        resolution_action TEXT NOT NULL DEFAULT '',
        resolved_note TEXT NOT NULL DEFAULT '',
        resolved_at TEXT DEFAULT NULL,
        FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE,
        FOREIGN KEY (unit_id) REFERENCES order_units(id) ON DELETE CASCADE
      )`,
    ),
    db.prepare(`CREATE INDEX IF NOT EXISTS idx_unit_issues_order ON unit_issues(order_id, status, id DESC)`),
    db.prepare(
      `CREATE TABLE IF NOT EXISTS warehouse_batches (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        order_id INTEGER NOT NULL,
        batch_type TEXT NOT NULL CHECK (batch_type IN ('in', 'out')),
        expected_qty INTEGER NOT NULL DEFAULT 0,
        scanned_qty INTEGER NOT NULL DEFAULT 0,
        is_shortage INTEGER NOT NULL DEFAULT 0,
        shortage_reason TEXT NOT NULL DEFAULT '',
        unit_codes_json TEXT NOT NULL DEFAULT '[]',
        actor_user_id INTEGER DEFAULT NULL,
        actor_name TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE
      )`,
    ),
    db.prepare(
      `CREATE TABLE IF NOT EXISTS workflow_sync_events (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        order_id INTEGER NOT NULL,
        event_type TEXT NOT NULL,
        summary TEXT NOT NULL DEFAULT '',
        actor_name TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
      )`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO roles (code, name, description) VALUES
        ('production_manager', 'Quản lý sản xuất', 'Theo dõi toàn xưởng, xử lý lỗi và duyệt chuyển bước linh hoạt'),
        ('sale', 'Nhân viên Sale', 'Nhận đơn hàng, gọi điện xác nhận & chốt Deadline'),
        ('panel_cut_operator', 'Nhân viên Cắt tấm', 'Quét QR xác nhận công đoạn Cắt tấm'),
        ('cnc_operator', 'Nhân viên Chạy CNC', 'Quét QR xác nhận công đoạn Chạy CNC (cửa CNC)'),
        ('film_operator', 'Nhân viên Hút da', 'Quét QR xác nhận công đoạn Hút da bề mặt (cửa CNC)'),
        ('edge_operator', 'Nhân viên Dán Cạnh', 'Quét QR xác nhận công đoạn Dán cạnh'),
        ('lock_operator', 'Nhân viên Khoan / Đục Khóa', 'Quét QR xác nhận công đoạn Khoan khóa (CNC) / Đục khóa (Phẳng)'),
        ('clean_pack_operator', 'Nhân viên Đóng hộp thành phẩm', 'Quét QR xác nhận công đoạn Đóng hộp thành phẩm'),
        ('warehouse_staff', 'Thủ Kho', 'Hỗ trợ xem và kiểm tra thành phẩm đóng hộp')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO permissions (code, description) VALUES
        ('workflow.sale.confirm', 'Nhận đơn hàng & chốt Deadline'),
        ('workflow.tech.prepare', 'Triển khai bản vẽ, sinh mã QR & in tem'),
        ('workflow.step.panel_cut', 'Xác nhận bước Cắt tấm'),
        ('workflow.step.cnc', 'Xác nhận bước Chạy CNC'),
        ('workflow.step.film', 'Xác nhận bước Hút da'),
        ('workflow.step.edge', 'Xác nhận bước Dán cạnh'),
        ('workflow.step.lock', 'Xác nhận bước Khoan khóa / Đục khóa'),
        ('workflow.step.clean', 'Quyền cũ (Vệ sinh)'),
        ('workflow.step.pack', 'Xác nhận bước Đóng hộp thành phẩm'),
        ('workflow.warehouse.in', 'Quyền cũ (Nhập kho)'),
        ('workflow.warehouse.out', 'Quyền cũ (Xuất kho)'),
        ('workflow.issue.report', 'Báo lỗi sự cố bằng QR & chụp ảnh'),
        ('workflow.issue.resolve', 'Xử lý, mở khóa hoặc trả về công đoạn trước'),
        ('workflow.dashboard.view', 'Xem tiến độ đơn hàng toàn xưởng'),
        ('orders.create', 'Tạo và gửi phiếu đặt hàng mới'),
        ('orders.manage', 'Sửa, đổi trạng thái và xóa đơn hàng'),
        ('workflow.qr.scan', 'Quét QR xưởng trên App Web (/m)'),
        ('admin.access', 'Truy cập trang Quản trị & Cấp quyền (/admin)')`,
    ),
    db.prepare(`UPDATE roles SET name = 'Nhân viên Chạy CNC', description = 'Quét QR xác nhận công đoạn Chạy CNC (cửa CNC)' WHERE code = 'cnc_operator'`),
    db.prepare(`UPDATE roles SET name = 'Nhân viên Hút da', description = 'Quét QR xác nhận công đoạn Hút da bề mặt (cửa CNC)' WHERE code = 'film_operator'`),
    db.prepare(`UPDATE roles SET name = 'Nhân viên Khoan / Đục Khóa', description = 'Quét QR xác nhận Khoan khóa (CNC) / Đục khóa (Phẳng)' WHERE code = 'lock_operator'`),
    db.prepare(`UPDATE roles SET name = 'Nhân viên Đóng hộp thành phẩm', description = 'Quét QR xác nhận công đoạn Đóng hộp thành phẩm' WHERE code = 'clean_pack_operator'`),
    db.prepare(`UPDATE permissions SET description = 'Nhận đơn hàng & chốt Deadline' WHERE code = 'workflow.sale.confirm'`),
    db.prepare(`UPDATE permissions SET description = 'Triển khai bản vẽ, sinh mã QR & in tem' WHERE code = 'workflow.tech.prepare'`),
    db.prepare(`UPDATE permissions SET description = 'Xác nhận bước Chạy CNC' WHERE code = 'workflow.step.cnc'`),
    db.prepare(`UPDATE permissions SET description = 'Xác nhận bước Hút da' WHERE code = 'workflow.step.film'`),
    db.prepare(`UPDATE permissions SET description = 'Xác nhận bước Khoan khóa / Đục khóa' WHERE code = 'workflow.step.lock'`),
    db.prepare(`UPDATE permissions SET description = 'Xác nhận bước Đóng hộp thành phẩm' WHERE code = 'workflow.step.pack'`),
  ]);

  // Seed role_permissions idempotently
  await db.batch([
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p WHERE r.code = 'super_admin'`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'production_manager'
         AND (p.code IN ('app.use', 'gcode.export', 'orders.create', 'orders.manage', 'workflow.qr.scan') OR p.code LIKE 'workflow.%')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'dealer_admin' AND p.code IN ('orders.create', 'orders.manage', 'workflow.sale.confirm', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'technician' AND p.code IN ('orders.create', 'workflow.qr.scan', 'workflow.tech.prepare', 'workflow.step.panel_cut', 'workflow.step.cnc', 'workflow.issue.report', 'workflow.issue.resolve', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'panel_cut_operator' AND p.code IN ('app.use', 'orders.create', 'workflow.qr.scan', 'workflow.step.panel_cut', 'workflow.issue.report', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'sale' AND p.code IN ('app.use', 'orders.create', 'orders.manage', 'workflow.qr.scan', 'workflow.sale.confirm', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'cnc_operator' AND p.code IN ('app.use', 'orders.create', 'workflow.qr.scan', 'workflow.step.panel_cut', 'workflow.step.cnc', 'workflow.issue.report', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'film_operator' AND p.code IN ('app.use', 'orders.create', 'workflow.qr.scan', 'workflow.step.film', 'workflow.issue.report', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'edge_operator' AND p.code IN ('app.use', 'orders.create', 'workflow.qr.scan', 'workflow.step.edge', 'workflow.issue.report', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'lock_operator' AND p.code IN ('app.use', 'orders.create', 'workflow.qr.scan', 'workflow.step.lock', 'workflow.issue.report', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'clean_pack_operator' AND p.code IN ('app.use', 'orders.create', 'workflow.qr.scan', 'workflow.step.clean', 'workflow.step.pack', 'workflow.issue.report', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'warehouse_staff' AND p.code IN ('app.use', 'orders.create', 'workflow.qr.scan', 'workflow.warehouse.in', 'workflow.warehouse.out', 'workflow.issue.report', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `INSERT OR IGNORE INTO role_permissions (role_id, permission_id)
       SELECT r.id, p.id FROM roles r, permissions p
       WHERE r.code = 'viewer' AND p.code IN ('app.use', 'workflow.dashboard.view')`,
    ),
    db.prepare(
      `DELETE FROM role_permissions
       WHERE role_id IN (SELECT id FROM roles WHERE code = 'viewer')
         AND permission_id IN (SELECT id FROM permissions WHERE code IN ('orders.create', 'orders.manage', 'workflow.qr.scan', 'admin.access', 'gcode.export'))`,
    ),
  ]);

  // Add extra workflow rollup columns to orders if orders already exists
  try {
    const ordersInfo = await db.prepare(`PRAGMA table_info(orders)`).all<{ name: string }>();
    const existingCols = new Set((ordersInfo.results ?? []).map((r) => r.name));
    if (existingCols.size > 0) {
      for (const [col, def] of ORDER_WF_EXTRA_COLUMNS) {
        if (!existingCols.has(col)) {
          try {
            await db.prepare(`ALTER TABLE orders ADD COLUMN ${col} ${def}`).run();
          } catch (e) {
            if (!/duplicate column/i.test(String(e))) throw e;
          }
        }
      }
    }
  } catch {
    // orders table may be created on first /orders call
  }

  // Add door_type column on order_units if missing
  try {
    const unitsInfo = await db.prepare(`PRAGMA table_info(order_units)`).all<{ name: string }>();
    const existingUnitCols = new Set((unitsInfo.results ?? []).map((r) => r.name));
    if (existingUnitCols.size > 0 && !existingUnitCols.has('door_type')) {
      try {
        await db.prepare(`ALTER TABLE order_units ADD COLUMN door_type TEXT NOT NULL DEFAULT 'cnc'`).run();
      } catch (e) {
        if (!/duplicate column/i.test(String(e))) throw e;
      }
    }
  } catch {
    // ignore
  }

  workflowSchemaReady = true;
}

export async function getUserStagePermissions(
  db: D1Database,
  userId: number,
  roleCode: string,
  rolePerms: string[] = [],
): Promise<{
  allowed_stages: string[];
  can_resolve_issue: boolean;
  has_custom_override: boolean;
}> {
  const customRows = await db
    .prepare(
      `SELECT stage_code, can_confirm, can_resolve_issue
       FROM user_stage_permissions WHERE user_id = ?`,
    )
    .bind(userId)
    .all<{ stage_code: string; can_confirm: number; can_resolve_issue: number }>();
  const rows = customRows.results ?? [];

  if (rows.length > 0) {
    const allowed = rows
      .filter((r) => r.can_confirm === 1 && r.stage_code !== '__none__' && ALL_STAGE_CODES.includes(r.stage_code))
      .map((r) => r.stage_code);
    const canResolve =
      roleCode === 'super_admin' ||
      roleCode === 'production_manager' ||
      rows.some((r) => r.can_resolve_issue === 1) ||
      rolePerms.includes('workflow.issue.resolve');
    return { allowed_stages: allowed, can_resolve_issue: canResolve, has_custom_override: true };
  }

  const fromRole = new Set<string>(ROLE_DEFAULT_STAGES[roleCode] ?? []);
  for (const p of rolePerms) {
    const mapped = PERM_TO_STAGE[p];
    if (mapped) fromRole.add(mapped);
  }
  const canResolve =
    roleCode === 'super_admin' ||
    roleCode === 'production_manager' ||
    roleCode === 'technician' ||
    roleCode === 'dealer_admin' ||
    rolePerms.includes('workflow.issue.resolve');
  return {
    allowed_stages: ALL_STAGE_CODES.filter((c) => fromRole.has(c)),
    can_resolve_issue: canResolve,
    has_custom_override: false,
  };
}

export interface UserAccessFlags {
  orders_create: boolean;
  orders_manage: boolean;
  qr_scan: boolean;
  track_view: boolean;
  pc_gcode: boolean;
  admin_panel: boolean;
}

export function computeUserAccess(
  roleCode: string,
  permissions: string[],
  allowedStages: string[],
): UserAccessFlags {
  const isSuper = roleCode === 'super_admin';
  const isMgr = isSuper || roleCode === 'production_manager';
  const has = (p: string) => permissions.includes(p);
  return {
    orders_create: isMgr || has('orders.create') || has('orders.manage'),
    orders_manage: isMgr || roleCode === 'dealer_admin' || roleCode === 'sale' || has('orders.manage'),
    qr_scan: isMgr || allowedStages.length > 0 || has('workflow.qr.scan'),
    track_view: isMgr || allowedStages.length > 0 || has('workflow.dashboard.view'),
    pc_gcode: isSuper || has('gcode.export'),
    admin_panel: isSuper || has('admin.access'),
  };
}

export interface AdminActor {
  actorType: 'admin_key' | 'account';
  userId: number | null;
  accountId: string;
  fullName: string;
  roleCode: string;
  isSuperAdmin: boolean;
}

export async function resolveAdminActor(
  request: Request,
  env: WorkflowEnv,
): Promise<AdminActor | null> {
  const adminHeader = request.headers.get('X-Admin-Key') || '';
  if (adminHeader && (await constantTimeEqual(adminHeader, env.ADMIN_API_KEY || ''))) {
    return {
      actorType: 'admin_key',
      userId: null,
      accountId: 'admin_key',
      fullName: 'Quản trị Server (Key)',
      roleCode: 'super_admin',
      isSuperAdmin: true,
    };
  }

  const accountId = (request.headers.get('X-Account-Id') || '').trim().toLowerCase();
  const hwid = (request.headers.get('X-Account-Hwid') || '').trim();
  const proofStr = (request.headers.get('X-Account-Proof') || '').trim();
  if (!accountId || !hwid || !proofStr) return null;

  const verified = await verifySignedProof<{
    auth_mode?: string;
    account_id?: string;
    machine_hwid?: string;
  }>(proofStr, env.LICENSE_SIGNING_SECRET);
  if (
    !verified ||
    verified.auth_mode !== 'account' ||
    (verified.account_id || '').toLowerCase() !== accountId ||
    verified.machine_hwid !== hwid
  ) {
    return null;
  }

  const user = await env.DB.prepare(
    `SELECT u.id, u.email, u.full_name, u.status, r.id AS role_id, r.code AS role_code
     FROM users u JOIN roles r ON r.id = u.role_id
     WHERE lower(u.email) = ? LIMIT 1`,
  )
    .bind(accountId)
    .first<{
      id: number;
      email: string;
      full_name: string;
      status: string;
      role_id: number;
      role_code: string;
    }>();
  if (!user || user.status !== 'active') return null;

  try {
    const dev = await env.DB.prepare(
      `SELECT is_active FROM user_devices WHERE user_id = ? AND machine_hwid = ? LIMIT 1`,
    )
      .bind(user.id, hwid)
      .first<{ is_active: number }>();
    if (dev && dev.is_active !== 1) return null;
  } catch {
    // user_devices table may not exist yet on fresh DB
  }

  const permsRes = await env.DB.prepare(
    `SELECT p.code FROM role_permissions rp
     JOIN permissions p ON p.id = rp.permission_id
     WHERE rp.role_id = ?`,
  )
    .bind(user.role_id)
    .all<{ code: string }>();
  const perms = (permsRes.results ?? []).map((r) => r.code);
  const canAdmin = user.role_code === 'super_admin' || perms.includes('admin.access');
  if (!canAdmin) return null;

  return {
    actorType: 'account',
    userId: user.id,
    accountId: user.email,
    fullName: user.full_name || user.email,
    roleCode: user.role_code,
    isSuperAdmin: user.role_code === 'super_admin',
  };
}

export interface WorkflowActor {
  userId: number | null;
  accountId: string;
  fullName: string;
  roleCode: string;
  isManager: boolean;
  permissions: string[];
  allowedStages: string[];
  canReportIssue: boolean;
  canResolveIssue: boolean;
  access: UserAccessFlags;
}

export async function resolveWorkflowActor(
  request: Request,
  env: WorkflowEnv,
): Promise<WorkflowActor | null> {
  const adminHeader = request.headers.get('X-Admin-Key') || '';
  if (adminHeader && (await constantTimeEqual(adminHeader, env.ADMIN_API_KEY || ''))) {
    const adminPerms = ['app.use', 'gcode.export', 'orders.create', 'orders.manage', 'workflow.qr.scan', 'admin.access'];
    return {
      userId: null,
      accountId: 'admin_key',
      fullName: 'Quản trị Server',
      roleCode: 'super_admin',
      isManager: true,
      permissions: adminPerms,
      allowedStages: ALL_STAGE_CODES,
      canReportIssue: true,
      canResolveIssue: true,
      access: computeUserAccess('super_admin', adminPerms, ALL_STAGE_CODES),
    };
  }

  const accountId = (request.headers.get('X-Account-Id') || '').trim().toLowerCase();
  const hwid = (request.headers.get('X-Account-Hwid') || '').trim();
  const proofStr = (request.headers.get('X-Account-Proof') || '').trim();
  if (!accountId || !hwid || !proofStr) return null;

  const verified = await verifySignedProof<{
    auth_mode?: string;
    account_id?: string;
    machine_hwid?: string;
  }>(proofStr, env.LICENSE_SIGNING_SECRET);
  if (
    !verified ||
    verified.auth_mode !== 'account' ||
    (verified.account_id || '').toLowerCase() !== accountId ||
    verified.machine_hwid !== hwid
  ) {
    return null;
  }

  const user = await env.DB.prepare(
    `SELECT u.id, u.email, u.full_name, u.status, r.id AS role_id, r.code AS role_code
     FROM users u JOIN roles r ON r.id = u.role_id
     WHERE lower(u.email) = ? LIMIT 1`,
  )
    .bind(accountId)
    .first<{
      id: number;
      email: string;
      full_name: string;
      status: string;
      role_id: number;
      role_code: string;
    }>();
  if (!user || user.status !== 'active') return null;

  const permsRes = await env.DB.prepare(
    `SELECT p.code FROM role_permissions rp
     JOIN permissions p ON p.id = rp.permission_id
     WHERE rp.role_id = ?`,
  )
    .bind(user.role_id)
    .all<{ code: string }>();
  const rolePerms = (permsRes.results ?? []).map((r) => r.code);

  const stageAccess = await getUserStagePermissions(env.DB, user.id, user.role_code, rolePerms);
  const isManager = user.role_code === 'super_admin' || user.role_code === 'production_manager';
  const access = computeUserAccess(user.role_code, rolePerms, stageAccess.allowed_stages);
  return {
    userId: user.id,
    accountId: user.email,
    fullName: user.full_name || user.email,
    roleCode: user.role_code,
    isManager,
    permissions: rolePerms,
    allowedStages: stageAccess.allowed_stages,
    canReportIssue:
      isManager ||
      stageAccess.allowed_stages.length > 0 ||
      rolePerms.includes('workflow.issue.report'),
    canResolveIssue: stageAccess.can_resolve_issue,
    access,
  };
}

interface UnitRow {
  id: number;
  order_id: number;
  order_item_id: number;
  item_stt: number;
  unit_index: number;
  unit_total: number;
  unit_code: string;
  qr_token: string;
  door_code: string;
  door_type?: string;
  leaf_w: number;
  leaf_h: number;
  opening_w: number;
  opening_h: number;
  wall_thick: number;
  color_code: string;
  open_dir: string;
  lock_type: string;
  frame_type: string;
  frame_long: number;
  frame_short: number;
  nesting_sheet_no: number;
  gcode_file: string;
  current_stage: string;
  completed_stages_json: string;
  unit_status: string;
  open_issue_id: number | null;
  last_actor_id: number | null;
  last_actor_name: string;
  last_action_at: string;
  created_at: string;
  updated_at: string;
}

interface OrderDbRow {
  id: number;
  order_code: string;
  project_name: string;
  customer_name: string;
  customer_phone: string;
  customer_address: string;
  note: string;
  order_date: string;
  delivery_date: string;
  status: string;
  workflow_stage: string;
  sale_confirmed_by: string;
  sale_confirmed_at: string;
  sale_confirm_note: string;
  tech_prepared_by: string;
  tech_prepared_at: string;
  total_units: number;
  completed_units: number;
  warehouse_in_units: number;
  warehouse_out_units: number;
  open_issue_count: number;
  created_at: string;
  updated_at: string;
}

interface OrderItemDbRow {
  id: number;
  order_id: number;
  stt: number;
  door_code: string;
  door_type?: string;
  qty: number;
  opening_w: number;
  opening_h: number;
  wall_thick: number;
  leaf_w: number;
  leaf_h: number;
  color_code: string;
  open_dir: string;
  lock_type: string;
  frame_type: string;
  frame_long: number;
  frame_short: number;
}

interface IssueDbRow {
  id: number;
  order_id: number;
  unit_id: number;
  unit_code: string;
  stage_code: string;
  category: string;
  severity: string;
  description: string;
  photo_r2_key: string;
  status: string;
  reported_by: number | null;
  reported_by_name: string;
  reported_at: string;
  resolved_by: number | null;
  resolved_by_name: string;
  resolution_action: string;
  resolved_note: string;
  resolved_at: string | null;
}

function parseCompletedStages(raw: string): string[] {
  try {
    const arr = JSON.parse(raw);
    return Array.isArray(arr) ? arr.map(String) : [];
  } catch {
    return [];
  }
}

function nextStageAfterCompleted(completed: string[], doorType?: string | null): string {
  const pipe = pipelineForDoorType(doorType);
  for (const st of pipe) {
    if (!completed.includes(st)) return st;
  }
  return 'done';
}

export function computeDeadlineMeta(
  deliveryDateRaw: string,
  isCompleted: boolean,
): {
  deadline_state: 'none' | 'done' | 'ok' | 'soon' | 'overdue';
  deadline_label: string;
  remaining_hours: number | null;
} {
  if (isCompleted) {
    return { deadline_state: 'done', deadline_label: 'Đã hoàn thành', remaining_hours: null };
  }
  const s = (deliveryDateRaw || '').trim();
  if (!s) {
    return { deadline_state: 'none', deadline_label: 'Chưa chốt hạn giao', remaining_hours: null };
  }
  let y = 0;
  let m = 0;
  let d = 0;
  const isoMatch = s.match(/^(\d{4})[-/](\d{1,2})[-/](\d{1,2})/);
  const vnMatch = s.match(/^(\d{1,2})[-/](\d{1,2})[-/](\d{4})/);
  if (isoMatch) {
    y = Number(isoMatch[1]);
    m = Number(isoMatch[2]);
    d = Number(isoMatch[3]);
  } else if (vnMatch) {
    d = Number(vnMatch[1]);
    m = Number(vnMatch[2]);
    y = Number(vnMatch[3]);
  }
  if (!y || m < 1 || m > 12 || d < 1 || d > 31) {
    return { deadline_state: 'none', deadline_label: s, remaining_hours: null };
  }
  // 17:30 UTC+7 = 10:30 UTC
  const dueUtcMs = Date.UTC(y, m - 1, d, 10, 30, 0);
  const diffHours = Math.round((dueUtcMs - Date.now()) / 3_600_000);
  if (diffHours < 0) {
    const absH = Math.abs(diffHours);
    const days = Math.floor(absH / 24);
    const hrs = absH % 24;
    const label = days > 0 ? `QUÁ HẠN ${days}n ${hrs}h` : `QUÁ HẠN ${hrs}h`;
    return { deadline_state: 'overdue', deadline_label: label, remaining_hours: diffHours };
  }
  if (diffHours <= 48) {
    const days = Math.floor(diffHours / 24);
    const hrs = diffHours % 24;
    const label = days > 0 ? `Còn ${days}n ${hrs}h` : `Còn ${hrs}h`;
    return { deadline_state: 'soon', deadline_label: label, remaining_hours: diffHours };
  }
  const days = Math.ceil(diffHours / 24);
  return { deadline_state: 'ok', deadline_label: `Còn ${days} ngày`, remaining_hours: diffHours };
}

export async function emitSyncEvent(
  db: D1Database,
  orderId: number,
  eventType: string,
  summary: string,
  actorName: string,
): Promise<void> {
  await db
    .prepare(
      `INSERT INTO workflow_sync_events (order_id, event_type, summary, actor_name, created_at)
       VALUES (?, ?, ?, ?, ?)`,
    )
    .bind(orderId, eventType, summary, actorName, nowIso())
    .run();
}

export async function getLatestSyncSeq(db: D1Database): Promise<number> {
  const row = await db
    .prepare(`SELECT COALESCE(MAX(seq), 0) AS max_seq FROM workflow_sync_events`)
    .first<{ max_seq: number }>();
  return Number(row?.max_seq ?? 0);
}

async function recomputeOrderWorkflowRollup(
  db: D1Database,
  orderId: number,
  eventType?: string,
  summary?: string,
  actorName?: string,
): Promise<void> {
  const ord = await db
    .prepare(`SELECT id, status, sale_confirmed_at, tech_prepared_at FROM orders WHERE id = ?`)
    .bind(orderId)
    .first<{ id: number; status: string; sale_confirmed_at: string; tech_prepared_at: string }>();
  if (!ord) return;

  const unitsRes = await db
    .prepare(`SELECT completed_stages_json, unit_status FROM order_units WHERE order_id = ?`)
    .bind(orderId)
    .all<{ completed_stages_json: string; unit_status: string }>();
  const units = unitsRes.results ?? [];

  const issueCountRow = await db
    .prepare(`SELECT COUNT(*) AS cnt FROM unit_issues WHERE order_id = ? AND status != 'resolved'`)
    .bind(orderId)
    .first<{ cnt: number }>();

  const totalUnits = units.length;
  let completedUnits = 0;
  let anyStarted = false;

  for (const u of units) {
    const comp = parseCompletedStages(u.completed_stages_json);
    if (comp.length > 0 || u.unit_status !== 'pending') anyStarted = true;
    if (comp.includes('packing') || u.unit_status === 'completed') completedUnits++;
  }

  const openIssues = Number(issueCountRow?.cnt ?? 0);

  let wfStage = 'new';
  let nextStatus = ord.status;
  if (ord.status === 'cancelled') {
    wfStage = 'cancelled';
  } else if (totalUnits > 0 && completedUnits >= totalUnits) {
    wfStage = 'completed';
    nextStatus = 'completed';
  } else if (anyStarted) {
    wfStage = 'in_production';
    nextStatus = 'in_production';
  } else if (ord.tech_prepared_at) {
    wfStage = 'tech_ready';
    nextStatus = 'in_production';
  } else if (ord.sale_confirmed_at) {
    wfStage = 'sale_confirmed';
    if (nextStatus === 'completed') nextStatus = 'in_production';
  }

  await db
    .prepare(
      `UPDATE orders
       SET total_units = ?, completed_units = ?, warehouse_in_units = 0, warehouse_out_units = 0,
           open_issue_count = ?, workflow_stage = ?, status = ?, updated_at = ?
       WHERE id = ?`,
    )
    .bind(totalUnits, completedUnits, openIssues, wfStage, nextStatus, nowIso(), orderId)
    .run();

  if (eventType) {
    await emitSyncEvent(db, orderId, eventType, summary ?? '', actorName ?? '');
  }
}

async function decorateIssue(issue: IssueDbRow, secret: string) {
  let photo_url = '';
  if (issue.photo_r2_key) {
    const sig = await hmacSignHex(`photo:${issue.id}`, secret);
    photo_url = `/api/v1/workflow/issue-photo/${issue.id}?sig=${sig}`;
  }
  return { ...issue, photo_url };
}

async function buildOrderTrackingPayload(db: D1Database, orderId: number, secret: string) {
  const ord = await db.prepare(`SELECT * FROM orders WHERE id = ?`).bind(orderId).first<OrderDbRow>();
  if (!ord) return null;

  const [unitsRes, issuesRes, eventsRes, batchesRes] = await Promise.all([
    db
      .prepare(`SELECT * FROM order_units WHERE order_id = ? ORDER BY item_stt ASC, unit_index ASC, id ASC`)
      .bind(orderId)
      .all<UnitRow>(),
    db
      .prepare(`SELECT * FROM unit_issues WHERE order_id = ? ORDER BY CASE WHEN status = 'resolved' THEN 1 ELSE 0 END, id DESC`)
      .bind(orderId)
      .all<IssueDbRow>(),
    db
      .prepare(`SELECT * FROM unit_step_events WHERE order_id = ? ORDER BY id DESC LIMIT 60`)
      .bind(orderId)
      .all(),
    db
      .prepare(`SELECT * FROM warehouse_batches WHERE order_id = ? ORDER BY id DESC LIMIT 30`)
      .bind(orderId)
      .all(),
  ]);

  const unitsRaw = unitsRes.results ?? [];
  const issuesRaw = issuesRes.results ?? [];
  const issues = await Promise.all(issuesRaw.map((iss) => decorateIssue(iss, secret)));

  const total = unitsRaw.length;
  const cncUnitsCount = unitsRaw.filter((u) => normalizeDoorType(u.door_type, u.door_code) !== 'flat').length;
  const stageCounts: Record<string, { done: number; total: number; issue_count: number; last_actor: string; last_at: string }> = {};
  for (const st of WORKFLOW_STAGES) {
    const stageTot =
      st.kind === 'order'
        ? 1
        : st.code === 'cnc_cut' || st.code === 'film_lamination'
          ? cncUnitsCount
          : total;
    stageCounts[st.code] = { done: 0, total: stageTot, issue_count: 0, last_actor: '', last_at: '' };
  }
  if (ord.sale_confirmed_at) {
    stageCounts.sale_confirm.done = 1;
    stageCounts.sale_confirm.last_actor = ord.sale_confirmed_by;
    stageCounts.sale_confirm.last_at = ord.sale_confirmed_at;
  }
  if (ord.tech_prepared_at || total > 0) {
    stageCounts.tech_prepare.done = 1;
    stageCounts.tech_prepare.last_actor = ord.tech_prepared_by;
    stageCounts.tech_prepare.last_at = ord.tech_prepared_at;
  }

  const units = unitsRaw.map((u) => {
    const doorType = normalizeDoorType(u.door_type, u.door_code);
    const applicable = [...pipelineForDoorType(doorType)];
    const completed = parseCompletedStages(u.completed_stages_json);
    for (const sc of completed) {
      if (!applicable.includes(sc)) continue;
      if (stageCounts[sc]) {
        stageCounts[sc].done += 1;
        if (!stageCounts[sc].last_at || u.last_action_at > stageCounts[sc].last_at) {
          stageCounts[sc].last_actor = u.last_actor_name;
          stageCounts[sc].last_at = u.last_action_at;
        }
      }
    }
    return {
      ...u,
      door_type: doorType,
      applicable_stages: applicable,
      completed_stages: completed,
      next_expected_stage: nextStageAfterCompleted(completed, doorType),
      qr_url: buildWingQrUrl('', ord.order_code, u.item_stt, u.unit_index, u.unit_total, u.door_code),
    };
  });

  for (const iss of issues) {
    if (iss.status !== 'resolved' && stageCounts[iss.stage_code]) {
      stageCounts[iss.stage_code].issue_count += 1;
    }
  }

  const completedUnits = units.filter((u) => u.completed_stages.includes('packing') || u.unit_status === 'completed').length;
  const deadline = computeDeadlineMeta(
    ord.delivery_date,
    ord.status === 'completed' || (total > 0 && completedUnits >= total),
  );
  const printSig = await hmacSignHex(`print:${ord.id}`, secret);

  return {
    order: {
      ...ord,
      ...deadline,
      print_labels_url: `/print-labels/${ord.id}?sig=${printSig}`,
    },
    stages_meta: WORKFLOW_STAGES,
    stage_counts: stageCounts,
    units,
    issues,
    events: eventsRes.results ?? [],
    warehouse_batches: batchesRes.results ?? [],
  };
}

async function generateUnitsForOrder(
  db: D1Database,
  orderId: number,
  actorName: string,
  actorId: number | null,
): Promise<{ ok: true; created: number; total: number } | { ok: false; error: string }> {
  const ord = await db.prepare(`SELECT * FROM orders WHERE id = ?`).bind(orderId).first<OrderDbRow>();
  if (!ord) return { ok: false, error: 'Không tìm thấy đơn hàng' };

  const itemsRes = await db
    .prepare(`SELECT * FROM order_items WHERE order_id = ? ORDER BY stt ASC, id ASC`)
    .bind(orderId)
    .all<OrderItemDbRow>();
  const items = itemsRes.results ?? [];
  if (items.length === 0) {
    return { ok: false, error: 'Đơn hàng chưa có dòng cửa nào để sinh tem QR' };
  }

  const existingRes = await db
    .prepare(`SELECT * FROM order_units WHERE order_id = ?`)
    .bind(orderId)
    .all<UnitRow>();
  const existingMap = new Map<string, UnitRow>();
  for (const u of existingRes.results ?? []) {
    existingMap.set(`${u.item_stt}:${u.unit_index}`, u);
  }

  const ts = nowIso();
  const stmts: D1PreparedStatement[] = [];
  let createdCount = 0;
  let totalCount = 0;

  for (const it of items) {
    const qty = Math.max(1, Math.min(500, Math.round(Number(it.qty) || 1)));
    const doorType = normalizeDoorType(it.door_type, it.door_code);
    for (let seq = 1; seq <= qty; seq++) {
      totalCount++;
      const mapKey = `${it.stt}:${seq}`;
      const unitCode = `${ord.order_code}-D${pad2(it.stt)}-${pad2(seq)}/${pad2(qty)}`;
      const prev = existingMap.get(mapKey);
      if (prev) {
        stmts.push(
          db
            .prepare(
              `UPDATE order_units
               SET order_item_id = ?, unit_total = ?, unit_code = ?, door_code = ?, door_type = ?,
                   leaf_w = ?, leaf_h = ?, opening_w = ?, opening_h = ?, wall_thick = ?,
                   color_code = ?, open_dir = ?, lock_type = ?, frame_type = ?,
                   frame_long = ?, frame_short = ?, updated_at = ?
               WHERE id = ?`,
            )
            .bind(
              it.id,
              qty,
              unitCode,
              it.door_code,
              doorType,
              it.leaf_w,
              it.leaf_h,
              it.opening_w,
              it.opening_h,
              it.wall_thick,
              it.color_code,
              it.open_dir,
              it.lock_type,
              it.frame_type,
              it.frame_long,
              it.frame_short,
              ts,
              prev.id,
            ),
        );
      } else {
        createdCount++;
        const token = canonicalQrToken(ord.order_code, it.stt, seq, qty);
        stmts.push(
          db
            .prepare(
              `INSERT INTO order_units (
                order_id, order_item_id, item_stt, unit_index, unit_total, unit_code, qr_token,
                door_code, door_type, leaf_w, leaf_h, opening_w, opening_h, wall_thick,
                color_code, open_dir, lock_type, frame_type, frame_long, frame_short,
                current_stage, completed_stages_json, unit_status, created_at, updated_at
              ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'panel_cut', '[]', 'pending', ?, ?)`,
            )
            .bind(
              orderId,
              it.id,
              it.stt,
              seq,
              qty,
              unitCode,
              token,
              it.door_code,
              doorType,
              it.leaf_w,
              it.leaf_h,
              it.opening_w,
              it.opening_h,
              it.wall_thick,
              it.color_code,
              it.open_dir,
              it.lock_type,
              it.frame_type,
              it.frame_long,
              it.frame_short,
              ts,
              ts,
            ),
        );
      }
    }
  }

  stmts.push(
    db
      .prepare(
        `UPDATE orders
         SET tech_prepared_by = CASE WHEN tech_prepared_by = '' THEN ? ELSE tech_prepared_by END,
             tech_prepared_at = CASE WHEN tech_prepared_at = '' THEN ? ELSE tech_prepared_at END,
             updated_at = ?
         WHERE id = ?`,
      )
      .bind(actorName, ts, ts, orderId),
  );

  stmts.push(
    db
      .prepare(
        `INSERT INTO unit_step_events (order_id, unit_id, stage_code, action, actor_user_id, actor_name, note, created_at)
         VALUES (?, NULL, 'tech_prepare', 'confirm', ?, ?, ?, ?)`,
      )
      .bind(
        orderId,
        actorId,
        actorName,
        `Kỹ thuật triển khai SX & sinh ${totalCount} mã QR cánh (mới ${createdCount})`,
        ts,
      ),
  );

  await db.batch(stmts);
  await recomputeOrderWorkflowRollup(
    db,
    orderId,
    'order.tech_prepared',
    `Đơn ${ord.order_code}: Kỹ thuật đã sinh ${totalCount} tem QR cánh`,
    actorName,
  );
  return { ok: true, created: createdCount, total: totalCount };
}

async function resolveOrProvisionScannedUnit(
  db: D1Database,
  rawQuery: string,
  actorName: string,
  actorId: number | null,
): Promise<UnitRow | null> {
  const parsed = parseScanQueryParts(rawQuery);
  if (!parsed.raw) return null;

  const direct = await db
    .prepare(
      `SELECT * FROM order_units
       WHERE upper(qr_token) = upper(?) OR upper(unit_code) = upper(?) OR upper(qr_token) = upper(?)
       LIMIT 1`,
    )
    .bind(parsed.raw, parsed.raw, parsed.normalizedToken)
    .first<UnitRow>();
  if (direct) return direct;

  if (!parsed.orderCode && parsed.parsedProduct) {
    const byDoorCode = await db
      .prepare(
        `SELECT * FROM order_units
         WHERE upper(door_code) = upper(?)
         ORDER BY CASE WHEN unit_status != 'completed' THEN 0 ELSE 1 END, id DESC
         LIMIT 1`,
      )
      .bind(parsed.raw)
      .first<UnitRow>();
    if (byDoorCode) return byDoorCode;
    return null;
  }

  if (!parsed.orderCode) return null;
  let ord = await db
    .prepare(`SELECT * FROM orders WHERE upper(order_code) = upper(?) LIMIT 1`)
    .bind(parsed.orderCode)
    .first<OrderDbRow>();

  if (!ord && parsed.itemStt > 0 && parsed.unitIndex > 0) {
    const ts = nowIso();
    const provActor = actorName || 'auto_qr_scan';
    await db
      .prepare(
        `INSERT OR IGNORE INTO orders (
          order_code, project_name, customer_name, status, workflow_stage,
          order_date, tech_prepared_by, tech_prepared_at, created_by_account, created_at, updated_at
        ) VALUES (?, ?, 'Đơn khởi tạo từ Tem QR', 'in_production', 'tech_ready', ?, ?, ?, ?, ?, ?)`,
      )
      .bind(
        parsed.orderCode,
        `Đơn từ Tem QR ${parsed.orderCode}`,
        ts.slice(0, 10),
        provActor,
        ts,
        provActor,
        ts,
        ts,
      )
      .run();
    ord = await db
      .prepare(`SELECT * FROM orders WHERE upper(order_code) = upper(?) LIMIT 1`)
      .bind(parsed.orderCode)
      .first<OrderDbRow>();
  }
  if (!ord) return null;

  if (parsed.itemStt > 0 && parsed.unitIndex > 0) {
    const existingByStt = await db
      .prepare(`SELECT * FROM order_units WHERE order_id = ? AND item_stt = ? AND unit_index = ? LIMIT 1`)
      .bind(ord.id, parsed.itemStt, parsed.unitIndex)
      .first<UnitRow>();
    if (existingByStt) return existingByStt;

    const existingItem = await db
      .prepare(`SELECT id FROM order_items WHERE order_id = ? AND stt = ? LIMIT 1`)
      .bind(ord.id, parsed.itemStt)
      .first<{ id: number }>();
    if (!existingItem) {
      const totalQty = Math.max(parsed.unitTotal, parsed.unitIndex, 1);
      const inferredDoor = parsed.doorCode || 'W1';
      const inferredType = inferDoorType(inferredDoor);
      const prodSpec = parsed.parsedProduct || parseDoorProductCode(inferredDoor);
      const openW = prodSpec ? prodSpec.openingW : 0;
      const openH = prodSpec ? prodSpec.openingH : 0;
      const wallT = prodSpec ? prodSpec.frameNum : 0;
      const leafW = openW > 0 ? Math.max(0, Math.round((openW - 76) * 10) / 10) : 0;
      const leafH = openH > 0 ? Math.max(0, Math.round((openH - 44) * 10) / 10) : 0;
      const colorCode = prodSpec ? prodSpec.colorCode : '';
      const frameType = prodSpec ? prodSpec.frameType : '';
      await db
        .prepare(
          `INSERT INTO order_items (
            order_id, stt, door_code, door_type, qty, unit, opening_w, opening_h, wall_thick, leaf_w, leaf_h, color_code, open_dir, lock_type, frame_type
          ) VALUES (?, ?, ?, ?, ?, 'Bộ', ?, ?, ?, ?, ?, ?, '', '', ?)`,
        )
        .bind(ord.id, parsed.itemStt, inferredDoor, inferredType, totalQty, openW, openH, wallT, leafW, leafH, colorCode, frameType)
        .run();
    }
  }

  await generateUnitsForOrder(db, ord.id, actorName || 'auto_qr_scan', actorId);
  if (parsed.itemStt > 0 && parsed.unitIndex > 0) {
    const provisioned = await db
      .prepare(`SELECT * FROM order_units WHERE order_id = ? AND item_stt = ? AND unit_index = ? LIMIT 1`)
      .bind(ord.id, parsed.itemStt, parsed.unitIndex)
      .first<UnitRow>();
    if (provisioned) return provisioned;
  }
  return await db
    .prepare(`SELECT * FROM order_units WHERE order_id = ? ORDER BY item_stt ASC, unit_index ASC, id ASC LIMIT 1`)
    .bind(ord.id)
    .first<UnitRow>();
}

function renderPrintLabelsHtml(
  order: OrderDbRow,
  units: UnitRow[],
  origin: string,
  initialSize: '80x80' | '100x100' = '80x80',
): string {
  const payload = units.map((u) => {
    const doorType = normalizeDoorType(u.door_type, u.door_code);
    return {
      unit_code: u.unit_code,
      qr_url: buildWingQrUrl(origin, order.order_code, u.item_stt, u.unit_index, u.unit_total, u.door_code),
      door_code: u.door_code,
      door_type: doorType,
      dims: `${Math.round(u.leaf_w)}×${Math.round(u.leaf_h)}mm`,
      color: u.color_code || '—',
      open_dir: u.open_dir || '—',
      lock_type: u.lock_type || '—',
      sheet_no: u.nesting_sheet_no || 0,
    };
  });
  const payloadJson = JSON.stringify(payload).replace(/</g, '\\u003c');
  const initMm = initialSize === '100x100' ? 100 : 80;
  const initDisp = initialSize === '100x100' ? '100×100mm' : '80×80mm';

  return `<!DOCTYPE html>
<html lang="vi">
<head>
  <meta charset="utf-8" />
  <title>In Tem QR ${initDisp} - ${escHtml(order.order_code)}</title>
  <style id="dynPageStyle">@page { size: ${initMm}mm ${initMm}mm; margin: 0; }</style>
  <style>
    * { box-sizing: border-box; }
    body { margin: 0; padding: 14px; background: #eef2f6; font-family: 'Segoe UI', Arial, sans-serif; color: #0f172a; }
    .toolbar { max-width: 1080px; margin: 0 auto 14px; background: #fff; border: 1px solid #d5dbe3; border-radius: 10px; padding: 10px 14px; display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; }
    .size-group { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
    .btn { border: 0; border-radius: 6px; padding: 8px 14px; font-weight: 700; cursor: pointer; background: #e10009; color: #fff; font-size: 13px; }
    .btn-sz { border: 1px solid #cbd5e1; border-radius: 6px; padding: 7px 12px; font-weight: 700; cursor: pointer; background: #f8fafc; color: #1e293b; font-size: 12.5px; }
    .btn-sz.active { background: #1e3a8a; color: #fff; border-color: #1e3a8a; }
    .grid { max-width: 1080px; margin: 0 auto; display: flex; flex-wrap: wrap; gap: 12px; }
    .label { background: #fff; border: 1px dashed #94a3b8; overflow: hidden; page-break-after: always; break-after: page; }
    body[data-size="80x80"] .label { width: 80mm; height: 80mm; padding: 2.5mm; }
    body[data-size="100x100"] .label { width: 100mm; height: 100mm; padding: 3mm; }
    .frame { border: 0.45mm solid #0f172a; border-radius: 1.5mm; width: 100%; height: 100%; display: flex; flex-direction: column; justify-content: space-between; overflow: hidden; }
    .hdr { display: flex; justify-content: space-between; align-items: center; gap: 2mm; background: #f8fafc; border-bottom: 0.35mm solid #0f172a; padding: 1.5mm 2.2mm; }
    .hdr-ord { font-weight: 800; color: #e10009; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .seq-badge { background: #0f172a; color: #fff; font-weight: 800; padding: 0.6mm 1.8mm; border-radius: 1mm; white-space: nowrap; }
    .subhdr { border-bottom: 0.3mm solid #cbd5e1; padding: 1.2mm 2.2mm; display: flex; justify-content: space-between; align-items: baseline; gap: 2mm; }
    .cust { color: #334155; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .door { font-weight: 800; color: #0f172a; white-space: nowrap; }
    .mid { flex: 1; display: grid; align-items: center; gap: 2.5mm; padding: 2mm 2.2mm; min-height: 0; }
    body[data-size="80x80"] .mid { grid-template-columns: 33mm 1fr; }
    body[data-size="100x100"] .mid { grid-template-columns: 42mm 1fr; }
    .qr-box { display: flex; flex-direction: column; align-items: center; justify-content: center; }
    body[data-size="80x80"] .qr-box svg { width: 31mm; height: 31mm; display: block; }
    body[data-size="100x100"] .qr-box svg { width: 40mm; height: 40mm; display: block; }
    .unit-full { font-weight: 700; color: #1e3a8a; margin-top: 1mm; text-align: center; word-break: break-all; }
    .specs { display: flex; flex-direction: column; gap: 1.5mm; min-width: 0; }
    .spec-row { border-bottom: 0.25mm dashed #cbd5e1; padding-bottom: 0.8mm; }
    .spec-lbl { color: #64748b; font-weight: 600; display: block; }
    .spec-val { color: #0f172a; font-weight: 800; word-break: break-word; }
    .stages { display: grid; grid-template-columns: repeat(6, 1fr); border-top: 0.35mm solid #0f172a; background: #f8fafc; }
    .stg { text-align: center; font-weight: 700; color: #1e293b; padding: 1.3mm 0.4mm; border-right: 0.25mm solid #cbd5e1; white-space: nowrap; }
    .stg:last-child { border-right: 0; }
    body[data-size="80x80"] .hdr-ord { font-size: 9.5pt; }
    body[data-size="80x80"] .seq-badge { font-size: 9pt; }
    body[data-size="80x80"] .cust { font-size: 8.5pt; }
    body[data-size="80x80"] .door { font-size: 10pt; }
    body[data-size="80x80"] .unit-full { font-size: 7.2pt; }
    body[data-size="80x80"] .spec-lbl { font-size: 7pt; }
    body[data-size="80x80"] .spec-val { font-size: 9pt; }
    body[data-size="80x80"] .stg { font-size: 6.5pt; }
    body[data-size="100x100"] .hdr-ord { font-size: 11.5pt; }
    body[data-size="100x100"] .seq-badge { font-size: 11pt; }
    body[data-size="100x100"] .cust { font-size: 10pt; }
    body[data-size="100x100"] .door { font-size: 12.5pt; }
    body[data-size="100x100"] .unit-full { font-size: 8.5pt; }
    body[data-size="100x100"] .spec-lbl { font-size: 8.5pt; }
    body[data-size="100x100"] .spec-val { font-size: 11pt; }
    body[data-size="100x100"] .stg { font-size: 8pt; }
    @media print {
      body { background: #fff; padding: 0; }
      .toolbar { display: none !important; }
      .grid { display: block; max-width: none; margin: 0; }
      .label { border: 0; margin: 0; }
    }
  </style>
</head>
<body data-size="${initialSize}">
  <div class="toolbar">
    <div>
      <strong id="hdrTitle">TEM QR SẢN XUẤT CHIN HUEI (${initDisp})</strong> · Đơn <strong>${escHtml(order.order_code)}</strong> · KH: ${escHtml(order.customer_name)} · Tổng ${units.length} tem
    </div>
    <div class="size-group">
      <button type="button" id="btn80" class="btn-sz" onclick="window.__setLabelSize('80x80')">Khổ 80×80 mm</button>
      <button type="button" id="btn100" class="btn-sz" onclick="window.__setLabelSize('100x100')">Khổ 100×100 mm</button>
      <button type="button" id="btnPrint" class="btn" onclick="window.print()">🖨 In tất cả tem (${initDisp})</button>
    </div>
  </div>
  <div id="grid" class="grid"></div>
  <script>${QR_SVG_INLINE_JS}</script>
  <script>
    (function(){
      var items = ${payloadJson};
      var orderCode = ${JSON.stringify(order.order_code)};
      var custName = ${JSON.stringify(order.customer_name)};
      var grid = document.getElementById('grid');
      function esc(t){ return String(t||'').replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;'); }
      window.__setLabelSize = function(sz){
        var is100 = (sz === '100x100');
        var mm = is100 ? 100 : 80;
        var disp = is100 ? '100×100mm' : '80×80mm';
        document.body.setAttribute('data-size', is100 ? '100x100' : '80x80');
        document.getElementById('dynPageStyle').textContent = '@page { size: ' + mm + 'mm ' + mm + 'mm; margin: 0; }';
        document.getElementById('hdrTitle').textContent = 'TEM QR SẢN XUẤT CHIN HUEI (' + disp + ')';
        document.getElementById('btnPrint').textContent = '🖨 In tất cả tem (' + disp + ')';
        document.title = 'In Tem QR ' + disp + ' - ' + orderCode;
        document.getElementById('btn80').classList.toggle('active', !is100);
        document.getElementById('btn100').classList.toggle('active', is100);
      };
      window.__setLabelSize('${initialSize}');
      grid.innerHTML = items.map(function(it){
        var svg = window.MnQrSvg.toSvg(it.qr_url, 240);
        var parts = String(it.unit_code || '').split('-');
        var seqBadge = parts.length >= 2 ? parts.slice(-2).join('-') : (it.unit_code || '');
        var sheetTag = (it.sheet_no && it.sheet_no > 0) ? (' · Tấm #' + it.sheet_no) : '';
        var isFlat = (it.door_type === 'flat');
        var typeBadge = isFlat ? ' [PHẲNG]' : ' [CNC]';
        var stageRowHtml = isFlat
          ? '<div class="stages" style="grid-template-columns:repeat(4,1fr);">' +
              '<div class="stg">☐ CẮT TẤM</div>' +
              '<div class="stg">☐ DÁN CẠNH</div>' +
              '<div class="stg">☐ ĐỤC KHÓA</div>' +
              '<div class="stg">☐ ĐÓNG HỘP</div>' +
            '</div>'
          : '<div class="stages">' +
              '<div class="stg">☐ CẮT TẤM</div>' +
              '<div class="stg">☐ DÁN CẠNH</div>' +
              '<div class="stg">☐ K.KHÓA</div>' +
              '<div class="stg">☐ CNC</div>' +
              '<div class="stg">☐ HÚT DA</div>' +
              '<div class="stg">☐ ĐÓNG HỘP</div>' +
            '</div>';
        return '<div class="label"><div class="frame">' +
          '<div class="hdr">' +
            '<div class="hdr-ord">CHIN HUEI · ' + esc(orderCode) + esc(sheetTag) + esc(typeBadge) + '</div>' +
            '<div class="seq-badge">' + esc(seqBadge) + '</div>' +
          '</div>' +
          '<div class="subhdr">' +
            '<div class="cust">KH: ' + esc(custName || '—') + '</div>' +
            '<div class="door">' + esc(it.door_code) + '</div>' +
          '</div>' +
          '<div class="mid">' +
            '<div class="qr-box">' + svg + '<div class="unit-full">' + esc(it.unit_code || '') + '</div></div>' +
            '<div class="specs">' +
              '<div class="spec-row"><span class="spec-lbl">KT Cánh</span><span class="spec-val">' + esc(it.dims) + '</span></div>' +
              '<div class="spec-row"><span class="spec-lbl">Mã màu</span><span class="spec-val">' + esc(it.color) + '</span></div>' +
              '<div class="spec-row"><span class="spec-lbl">Hướng mở</span><span class="spec-val">' + esc(it.open_dir) + '</span></div>' +
              '<div class="spec-row" style="border-bottom:0;"><span class="spec-lbl">Loại khóa</span><span class="spec-val">' + esc(it.lock_type) + '</span></div>' +
            '</div>' +
          '</div>' +
          stageRowHtml +
        '</div></div>';
      }).join('');
    })();
  </script>
</body>
</html>`;
}

export async function handleWorkflowApi(
  request: Request,
  env: WorkflowEnv,
  url: URL,
): Promise<Response | null> {
  const path = url.pathname;
  const method = request.method.toUpperCase();

  if (
    !path.startsWith('/api/v1/workflow') &&
    !path.match(/^\/api\/v1\/admin\/users\/\d+\/stages$/) &&
    !path.startsWith('/print-labels/')
  ) {
    return null;
  }

  await ensureWorkflowTables(env.DB);

  // Public signed issue photo proxy
  const photoMatch = path.match(/^\/api\/v1\/workflow\/issue-photo\/(\d+)$/);
  if (photoMatch && method === 'GET') {
    const issueId = Number(photoMatch[1]);
    const sig = url.searchParams.get('sig') || '';
    const expected = await hmacSignHex(`photo:${issueId}`, env.LICENSE_SIGNING_SECRET);
    const actor = sig === expected ? null : await resolveWorkflowActor(request, env);
    if (sig !== expected && !actor) {
      return errRes('Unauthorized photo request', 401);
    }
    const iss = await env.DB.prepare(`SELECT photo_r2_key FROM unit_issues WHERE id = ?`)
      .bind(issueId)
      .first<{ photo_r2_key: string }>();
    if (!iss || !iss.photo_r2_key) return errRes('Không tìm thấy ảnh lỗi', 404);
    const obj = await env.UPDATES_BUCKET.get(iss.photo_r2_key);
    if (!obj) return errRes('File ảnh không còn trên R2', 404);
    const headers = new Headers(CORS_HEADERS);
    headers.set('Content-Type', obj.httpMetadata?.contentType || 'image/jpeg');
    headers.set('Cache-Control', 'public, max-age=86400');
    return new Response(obj.body, { status: 200, headers });
  }

  // Signed Thermal QR Labels Print HTML
  const printMatch = path.match(/^\/print-labels\/(\d+)$/);
  if (printMatch && method === 'GET') {
    const orderId = Number(printMatch[1]);
    const sig = url.searchParams.get('sig') || '';
    const expected = await hmacSignHex(`print:${orderId}`, env.LICENSE_SIGNING_SECRET);
    if (sig !== expected) {
      return new Response('Link in tem không hợp lệ hoặc thiếu chữ ký xác thực.', { status: 403 });
    }
    const ord = await env.DB.prepare(`SELECT * FROM orders WHERE id = ?`).bind(orderId).first<OrderDbRow>();
    if (!ord) return new Response('Không tìm thấy đơn hàng.', { status: 404 });
    let unitsRes = await env.DB.prepare(
      `SELECT * FROM order_units WHERE order_id = ? ORDER BY item_stt ASC, unit_index ASC, id ASC`,
    )
      .bind(orderId)
      .all<UnitRow>();
    if ((unitsRes.results ?? []).length === 0) {
      await generateUnitsForOrder(env.DB, orderId, 'auto_print_qr', null);
      unitsRes = await env.DB.prepare(
        `SELECT * FROM order_units WHERE order_id = ? ORDER BY item_stt ASC, unit_index ASC, id ASC`,
      )
        .bind(orderId)
        .all<UnitRow>();
    }
    const reqSize = url.searchParams.get('size') === '100x100' ? '100x100' : '80x80';
    return new Response(renderPrintLabelsHtml(ord, unitsRes.results ?? [], url.origin, reqSize), {
      status: 200,
      headers: { 'Content-Type': 'text/html; charset=utf-8' },
    });
  }

  // Admin per-user stage permissions endpoint
  const userStageMatch = path.match(/^\/api\/v1\/admin\/users\/(\d+)\/stages$/);
  if (userStageMatch) {
    const adminActor = await resolveAdminActor(request, env);
    if (!adminActor) {
      return errRes('Unauthorized admin access', 401);
    }
    const userId = Number(userStageMatch[1]);
    const userRow = await env.DB.prepare(
      `SELECT u.id, u.email, u.full_name, r.id AS role_id, r.code AS role_code, r.name AS role_name
       FROM users u JOIN roles r ON r.id = u.role_id WHERE u.id = ?`,
    )
      .bind(userId)
      .first<{ id: number; email: string; full_name: string; role_id: number; role_code: string; role_name: string }>();
    if (!userRow) return errRes('Không tìm thấy tài khoản', 404);
    if (!adminActor.isSuperAdmin && userRow.role_code === 'super_admin') {
      return errRes('Chỉ Super Admin mới được chỉnh quyền của tài khoản Super Admin', 403);
    }

    if (method === 'GET') {
      const permsRes = await env.DB.prepare(
        `SELECT p.code FROM role_permissions rp JOIN permissions p ON p.id = rp.permission_id WHERE rp.role_id = ?`,
      )
        .bind(userRow.role_id)
        .all<{ code: string }>();
      const access = await getUserStagePermissions(
        env.DB,
        userId,
        userRow.role_code,
        (permsRes.results ?? []).map((p) => p.code),
      );
      return jsonRes({
        ok: true,
        user: userRow,
        stages_meta: WORKFLOW_STAGES,
        ...access,
      });
    }

    if (method === 'PUT') {
      const body = await readJson<{
        stages?: string[];
        can_resolve_issue?: boolean;
        reset_to_role_default?: boolean;
      }>(request);
      const ts = nowIso();
      if (body?.reset_to_role_default) {
        await env.DB.prepare(`DELETE FROM user_stage_permissions WHERE user_id = ?`).bind(userId).run();
        return jsonRes({ ok: true, reset: true });
      }
      const wanted = Array.isArray(body?.stages)
        ? body.stages.filter((c) => ALL_STAGE_CODES.includes(c))
        : [];
      const canResolve = body?.can_resolve_issue ? 1 : 0;
      const stmts: D1PreparedStatement[] = [
        env.DB.prepare(`DELETE FROM user_stage_permissions WHERE user_id = ?`).bind(userId),
      ];
      if (wanted.length === 0) {
        stmts.push(
          env.DB.prepare(
            `INSERT INTO user_stage_permissions (user_id, stage_code, can_confirm, can_report_issue, can_resolve_issue, updated_at)
             VALUES (?, '__none__', 0, 1, ?, ?)`,
          ).bind(userId, canResolve, ts),
        );
      } else {
        for (const st of wanted) {
          stmts.push(
            env.DB.prepare(
              `INSERT INTO user_stage_permissions (user_id, stage_code, can_confirm, can_report_issue, can_resolve_issue, updated_at)
               VALUES (?, ?, 1, 1, ?, ?)`,
            ).bind(userId, st, canResolve, ts),
          );
        }
      }
      await env.DB.batch(stmts);
      return jsonRes({ ok: true, stages: wanted, can_resolve_issue: canResolve === 1 });
    }
    return errRes('Method not allowed', 405);
  }

  // All remaining /api/v1/workflow/* endpoints require authenticated actor
  const actor = await resolveWorkflowActor(request, env);
  if (!actor) {
    return errRes('Unauthorized: Vui lòng đăng nhập tài khoản nhân sự hợp lệ', 401);
  }

  if (method === 'GET' && path === '/api/v1/workflow/me') {
    return jsonRes({
      ok: true,
      actor: {
        user_id: actor.userId,
        account_id: actor.accountId,
        full_name: actor.fullName,
        role_code: actor.roleCode,
        is_manager: actor.isManager,
        permissions: actor.permissions,
        allowed_stages: actor.allowedStages,
        can_report_issue: actor.canReportIssue,
        can_resolve_issue: actor.canResolveIssue,
        access: actor.access,
      },
      stages_meta: WORKFLOW_STAGES,
    });
  }

  // 1. Sale confirms order + sets delivery_date deadline
  const saleConfirmMatch = path.match(/^\/api\/v1\/workflow\/orders\/(\d+)\/sale-confirm$/);
  if (saleConfirmMatch && method === 'POST') {
    if (!actor.isManager && !actor.allowedStages.includes('sale_confirm')) {
      return errRes('Tài khoản không có quyền Sale xác nhận đơn hàng', 403);
    }
    const orderId = Number(saleConfirmMatch[1]);
    const ord = await env.DB.prepare(`SELECT id, order_code, delivery_date, status FROM orders WHERE id = ?`)
      .bind(orderId)
      .first<{ id: number; order_code: string; delivery_date: string; status: string }>();
    if (!ord) return errRes('Không tìm thấy đơn hàng', 404);
    const body = await readJson<{ delivery_date?: string; note?: string }>(request);
    const nextDelivery = (body?.delivery_date ?? ord.delivery_date ?? '').trim();
    const note = (body?.note || 'Sale đã gọi điện xác nhận đơn hàng').trim();
    const ts = nowIso();

    await env.DB.batch([
      env.DB.prepare(
        `UPDATE orders
         SET delivery_date = ?, sale_confirmed_by = ?, sale_confirmed_at = ?, sale_confirm_note = ?,
             workflow_stage = CASE WHEN workflow_stage = 'new' THEN 'sale_confirmed' ELSE workflow_stage END,
             status = CASE WHEN status = 'new' THEN 'in_production' ELSE status END,
             updated_at = ?
         WHERE id = ?`,
      ).bind(nextDelivery, actor.fullName, ts, note, ts, orderId),
      env.DB.prepare(
        `INSERT INTO unit_step_events (order_id, unit_id, stage_code, action, actor_user_id, actor_name, note, created_at)
         VALUES (?, NULL, 'sale_confirm', 'confirm', ?, ?, ?, ?)`,
      ).bind(orderId, actor.userId, actor.accountId, `${actor.fullName}: ${note}`, ts),
    ]);
    await recomputeOrderWorkflowRollup(
      env.DB,
      orderId,
      'order.sale_confirmed',
      `Đơn ${ord.order_code}: Sale (${actor.fullName}) đã xác nhận${nextDelivery ? ` · Hạn giao ${nextDelivery}` : ''}`,
      actor.accountId,
    );
    const [tracking, latestSeq] = await Promise.all([
      buildOrderTrackingPayload(env.DB, orderId, env.LICENSE_SIGNING_SECRET),
      getLatestSyncSeq(env.DB),
    ]);
    return jsonRes({ ok: true, latest_seq: latestSeq, tracking });
  }

  // 2. Tech prepares & generates 1..N physical door units + QR tokens
  const genUnitsMatch = path.match(/^\/api\/v1\/workflow\/orders\/(\d+)\/generate-units$/);
  if (genUnitsMatch && method === 'POST') {
    if (!actor.isManager && !actor.allowedStages.includes('tech_prepare')) {
      return errRes('Tài khoản không có quyền Kỹ thuật triển khai sản xuất & sinh tem QR', 403);
    }
    const orderId = Number(genUnitsMatch[1]);
    const body = await readJson<{ sheet_map?: Record<string, { sheet_no?: number; gcode_file?: string }> }>(request);
    const res = await generateUnitsForOrder(env.DB, orderId, actor.accountId, actor.userId);
    if (!res.ok) return errRes(res.error, 400);

    if (body?.sheet_map && typeof body.sheet_map === 'object') {
      const updates: D1PreparedStatement[] = [];
      for (const [unitCode, info] of Object.entries(body.sheet_map)) {
        updates.push(
          env.DB.prepare(
            `UPDATE order_units SET nesting_sheet_no = ?, gcode_file = ? WHERE order_id = ? AND unit_code = ?`,
          ).bind(Number(info?.sheet_no || 0), String(info?.gcode_file || ''), orderId, unitCode),
        );
      }
      if (updates.length > 0) await env.DB.batch(updates);
    }

    const [tracking, latestSeq] = await Promise.all([
      buildOrderTrackingPayload(env.DB, orderId, env.LICENSE_SIGNING_SECRET),
      getLatestSyncSeq(env.DB),
    ]);
    return jsonRes({ ok: true, latest_seq: latestSeq, created: res.created, total: res.total, tracking });
  }

  // 3. Full Order Tracking payload
  const trackMatch = path.match(/^\/api\/v1\/workflow\/orders\/(\d+)\/tracking$/);
  if (trackMatch && method === 'GET') {
    const orderId = Number(trackMatch[1]);
    const [tracking, latestSeq] = await Promise.all([
      buildOrderTrackingPayload(env.DB, orderId, env.LICENSE_SIGNING_SECRET),
      getLatestSyncSeq(env.DB),
    ]);
    if (!tracking) return errRes('Không tìm thấy đơn hàng', 404);
    return jsonRes({ ok: true, latest_seq: latestSeq, tracking });
  }

  // 4. QR Scan Lookup (?q=... or /scan/:token)
  const buildScanLookupResponse = async (rawQuery: string) => {
    const unit = await resolveOrProvisionScannedUnit(env.DB, rawQuery, actor.accountId, actor.userId);
    if (!unit) return errRes('Không tìm thấy mã QR / đơn hàng này trên hệ thống', 404);

    const ord = await env.DB.prepare(`SELECT * FROM orders WHERE id = ?`).bind(unit.order_id).first<OrderDbRow>();
    const [openIssRaw, histRes, orderUnitsRes, latestSeq] = await Promise.all([
      unit.open_issue_id
        ? env.DB.prepare(`SELECT * FROM unit_issues WHERE id = ?`).bind(unit.open_issue_id).first<IssueDbRow>()
        : Promise.resolve(null),
      env.DB.prepare(`SELECT * FROM unit_step_events WHERE unit_id = ? ORDER BY id DESC LIMIT 20`).bind(unit.id).all(),
      env.DB.prepare(`SELECT * FROM order_units WHERE order_id = ? ORDER BY item_stt ASC, unit_index ASC, id ASC`)
        .bind(unit.order_id)
        .all<UnitRow>(),
      getLatestSyncSeq(env.DB),
    ]);
    const openIssue = openIssRaw ? await decorateIssue(openIssRaw, env.LICENSE_SIGNING_SECRET) : null;
    const unitDoorType = normalizeDoorType(unit.door_type, unit.door_code);
    const completed = parseCompletedStages(unit.completed_stages_json);
    const nextExpected = nextStageAfterCompleted(completed, unitDoorType);
    const orderUnits = (orderUnitsRes.results ?? []).map((u) => {
      const uType = normalizeDoorType(u.door_type, u.door_code);
      const uComp = parseCompletedStages(u.completed_stages_json);
      return {
        ...u,
        door_type: uType,
        applicable_stages: [...pipelineForDoorType(uType)],
        completed_stages: uComp,
        next_expected_stage: nextStageAfterCompleted(uComp, uType),
      };
    });
    const deadline = ord
      ? computeDeadlineMeta(ord.delivery_date, ord.status === 'completed')
      : { deadline_state: 'none', deadline_label: '', remaining_hours: null };

    return jsonRes({
      ok: true,
      latest_seq: latestSeq,
      unit: {
        ...unit,
        door_type: unitDoorType,
        applicable_stages: [...pipelineForDoorType(unitDoorType)],
        completed_stages: completed,
        next_expected_stage: nextExpected,
      },
      order: ord ? { ...ord, ...deadline } : null,
      order_units: orderUnits,
      open_issue: openIssue,
      history: histRes.results ?? [],
      stages_meta: WORKFLOW_STAGES,
      actor_allowed_stages: actor.allowedStages,
      actor_is_manager: actor.isManager,
      can_resolve_issue: actor.canResolveIssue,
      can_confirm_expected:
        nextExpected !== 'done' && (actor.isManager || actor.allowedStages.includes(nextExpected)),
    });
  };

  if (path === '/api/v1/workflow/scan' && method === 'GET') {
    if (!actor.access.qr_scan) {
      return errRes(
        'Tài khoản chưa được cấp quyền Check QR / công đoạn xưởng. Liên hệ Quản trị viên để cấp quyền.',
        403,
        { code: 'qr_access_denied' },
      );
    }
    const q = (url.searchParams.get('q') || url.searchParams.get('ord') || '').trim();
    const wing = (url.searchParams.get('wing') || '').trim();
    const door = (url.searchParams.get('door') || '').trim();
    const rawQuery = url.searchParams.get('q')
      ? q
      : wing && q
        ? `${q}|${wing}${door ? `|${door}` : ''}`
        : q;
    return await buildScanLookupResponse(rawQuery);
  }

  const scanGetMatch = path.match(/^\/api\/v1\/workflow\/scan\/(.+)$/);
  if (scanGetMatch && method === 'GET') {
    if (!actor.access.qr_scan) {
      return errRes(
        'Tài khoản chưa được cấp quyền Check QR / công đoạn xưởng. Liên hệ Quản trị viên để cấp quyền.',
        403,
        { code: 'qr_access_denied' },
      );
    }
    return await buildScanLookupResponse(decodeURIComponent(scanGetMatch[1]).trim());
  }

  // 5. QR Scan Confirm Step
  const scanConfirmMatch = path.match(/^\/api\/v1\/workflow\/scan\/(.+)\/confirm$/);
  if (scanConfirmMatch && method === 'POST') {
    const token = decodeURIComponent(scanConfirmMatch[1]).trim();
    const body = await readJson<{
      stage_code?: string;
      note?: string;
      client_event_id?: string;
      force_skip?: boolean;
    }>(request);

    const unit = await resolveOrProvisionScannedUnit(env.DB, token, actor.accountId, actor.userId);
    if (!unit) return errRes('Không tìm thấy mã QR / cánh cửa', 404);

    if (unit.unit_status === 'issue_open') {
      return errRes('Cánh cửa này đang bị báo lỗi chưa xử lý xong! Cần mở khóa / xử lý lỗi trước khi đi tiếp.', 409);
    }

    const unitDoorType = normalizeDoorType(unit.door_type, unit.door_code);
    const unitPipe = pipelineForDoorType(unitDoorType);
    const completed = parseCompletedStages(unit.completed_stages_json);
    const targetStage = (body?.stage_code || nextStageAfterCompleted(completed, unitDoorType)).trim();
    if (!UNIT_PIPELINE_ORDER.includes(targetStage as (typeof UNIT_PIPELINE_ORDER)[number])) {
      return errRes(`Công đoạn '${targetStage}' không hợp lệ`, 400);
    }
    if (!unitPipe.includes(targetStage)) {
      return errRes(
        `Cửa phẳng (${unit.unit_code}) không có công đoạn '${stageLabelForDoorType(targetStage, unitDoorType)}'`,
        400,
      );
    }
    if (!actor.isManager && !actor.allowedStages.includes(targetStage)) {
      return errRes(`Bạn không được cấp quyền xác nhận bước '${stageLabelForDoorType(targetStage, unitDoorType)}'`, 403);
    }

    const clientEventId = (body?.client_event_id || '').trim() || null;
    if (clientEventId) {
      const dupEv = await env.DB.prepare(`SELECT id FROM unit_step_events WHERE client_event_id = ?`)
        .bind(clientEventId)
        .first<{ id: number }>();
      if (dupEv) {
        const tracking = await buildOrderTrackingPayload(env.DB, unit.order_id, env.LICENSE_SIGNING_SECRET);
        return jsonRes({ ok: true, already_done: true, tracking });
      }
    }

    if (completed.includes(targetStage)) {
      const tracking = await buildOrderTrackingPayload(env.DB, unit.order_id, env.LICENSE_SIGNING_SECRET);
      return jsonRes({
        ok: true,
        already_done: true,
        message: `${unit.unit_code} đã xác nhận bước '${stageLabelForDoorType(targetStage, unitDoorType)}' trước đó.`,
        tracking,
      });
    }

    let missingPrevStage = '';
    const idx = unitPipe.indexOf(targetStage);
    if (idx > 0) {
      const prevStage = unitPipe[idx - 1];
      if (!completed.includes(prevStage)) {
        if (!body?.force_skip) {
          return errRes(
            `Chưa xác nhận bước trước (${stageLabelForDoorType(prevStage, unitDoorType)}). Kiểm tra lại hoặc chọn Xác nhận vượt bước nếu cần.`,
            409,
            { needs_force_skip: true, missing_prev_stage: prevStage },
          );
        }
        missingPrevStage = prevStage;
      }
    }

    const nextCompleted = [...completed, targetStage];
    const nextExpected = nextStageAfterCompleted(nextCompleted, unitDoorType);
    const nextUnitStatus =
      nextExpected === 'done' || targetStage === 'packing' ? 'completed' : 'in_progress';
    const ts = nowIso();
    const note = (body?.note || '').trim();
    const skipSuffix = missingPrevStage
      ? ` [VƯỢT BƯỚC: chưa xác nhận ${stageLabelForDoorType(missingPrevStage, unitDoorType)}]`
      : '';
    const stName = stageLabelForDoorType(targetStage, unitDoorType);
    const eventNote = `${note || `${actor.fullName} xác nhận ${stName}`}${skipSuffix}`;

    await env.DB.batch([
      env.DB.prepare(
        `UPDATE order_units
         SET completed_stages_json = ?, current_stage = ?, unit_status = ?,
             last_actor_id = ?, last_actor_name = ?, last_action_at = ?, updated_at = ?
         WHERE id = ?`,
      ).bind(
        JSON.stringify(nextCompleted),
        nextExpected,
        nextUnitStatus,
        actor.userId,
        actor.accountId,
        ts,
        ts,
        unit.id,
      ),
      env.DB.prepare(
        `INSERT INTO unit_step_events (client_event_id, order_id, unit_id, stage_code, action, actor_user_id, actor_name, note, created_at)
         VALUES (?, ?, ?, ?, 'confirm', ?, ?, ?, ?)`,
      ).bind(
        clientEventId,
        unit.order_id,
        unit.id,
        targetStage,
        actor.userId,
        actor.accountId,
        eventNote,
        ts,
      ),
    ]);

    await recomputeOrderWorkflowRollup(
      env.DB,
      unit.order_id,
      'unit.confirmed',
      `${unit.unit_code}: ${actor.fullName} xong ${stageLabel(targetStage)}${missingPrevStage ? ' (vượt bước)' : ''}`,
      actor.accountId,
    );
    const [tracking, latestSeq] = await Promise.all([
      buildOrderTrackingPayload(env.DB, unit.order_id, env.LICENSE_SIGNING_SECRET),
      getLatestSyncSeq(env.DB),
    ]);
    return jsonRes({ ok: true, latest_seq: latestSeq, unit_code: unit.unit_code, stage_code: targetStage, tracking });
  }

  // 5b. Batch Workshop Confirm (multi-unit x multi-stage for workshop steps 3..8)
  const batchConfirmMatch = path.match(/^\/api\/v1\/workflow\/orders\/(\d+)\/batch-confirm$/);
  if (batchConfirmMatch && method === 'POST') {
    const orderId = Number(batchConfirmMatch[1]);
    if (!orderId) return errRes('Thiếu order_id', 400);

    const body = await readJson<{
      unit_tokens?: string[];
      stage_codes?: string[];
      note?: string;
      client_event_id?: string;
      force_skip?: boolean;
    }>(request);

    const rawTokens = Array.isArray(body?.unit_tokens)
      ? body.unit_tokens.map((t) => String(t).trim()).filter(Boolean)
      : [];
    const rawStages = Array.isArray(body?.stage_codes)
      ? body.stage_codes.map((s) => String(s).trim()).filter(Boolean)
      : [];
    if (rawTokens.length === 0) return errRes('Vui lòng chọn ít nhất 1 cánh cửa', 400);
    if (rawStages.length === 0) return errRes('Vui lòng chọn ít nhất 1 công đoạn', 400);

    for (const sc of rawStages) {
      if (sc === 'warehouse_in' || sc === 'warehouse_out') {
        return errRes('Nhập Kho và Xuất Kho bắt buộc quét từng tem QR thực tế tại mục Nhập/Xuất Kho', 400);
      }
      if (!WORKSHOP_STAGE_ORDER.includes(sc as (typeof WORKSHOP_STAGE_ORDER)[number])) {
        return errRes(`Công đoạn '${sc}' không hợp lệ cho xác nhận lô sản xuất`, 400);
      }
    }

    const stageSet = new Set(rawStages);
    const sortedStages = WORKSHOP_STAGE_ORDER.filter((sc) => stageSet.has(sc));
    for (const sc of sortedStages) {
      if (!actor.isManager && !actor.allowedStages.includes(sc)) {
        return errRes(`Bạn không được cấp quyền xác nhận bước '${stageLabel(sc)}'`, 403);
      }
    }

    const baseClientEventId = (body?.client_event_id || '').trim();
    if (baseClientEventId) {
      const dupEv = await env.DB.prepare(`SELECT id FROM unit_step_events WHERE client_event_id LIKE ? LIMIT 1`)
        .bind(`${baseClientEventId}:%`)
        .first<{ id: number }>();
      if (dupEv) {
        const tracking = await buildOrderTrackingPayload(env.DB, orderId, env.LICENSE_SIGNING_SECRET);
        return jsonRes({ ok: true, already_done: true, applied_units: 0, applied_events: 0, tracking });
      }
    }

    const ordRow = await env.DB.prepare(`SELECT order_code FROM orders WHERE id = ?`)
      .bind(orderId)
      .first<{ order_code: string }>();
    if (!ordRow) return errRes('Không tìm thấy đơn hàng', 404);

    let allUnitsRes = await env.DB.prepare(`SELECT * FROM order_units WHERE order_id = ?`)
      .bind(orderId)
      .all<UnitRow>();
    if ((allUnitsRes.results ?? []).length === 0) {
      await generateUnitsForOrder(env.DB, orderId, actor.accountId, actor.userId);
      allUnitsRes = await env.DB.prepare(`SELECT * FROM order_units WHERE order_id = ?`)
        .bind(orderId)
        .all<UnitRow>();
    }
    const orderUnits = allUnitsRes.results ?? [];
    if (orderUnits.length === 0) return errRes('Đơn hàng chưa có dòng cửa nào', 404);

    const byKey = new Map<string, UnitRow>();
    registerUnitLookupKeys(byKey, ordRow.order_code, orderUnits);

    const selectedUnits: UnitRow[] = [];
    const seenIds = new Set<number>();
    for (const tok of rawTokens) {
      const u = byKey.get(tok.toUpperCase());
      if (!u) return errRes(`Mã '${tok}' không thuộc đơn hàng này`, 404);
      if (u.unit_status === 'issue_open') {
        return errRes(`Cánh ${u.unit_code} đang bị khóa lỗi, cần bỏ chọn hoặc xử lý lỗi trước.`, 409);
      }
      if (!seenIds.has(u.id)) {
        seenIds.add(u.id);
        selectedUnits.push(u);
      }
    }

    const missingItems: Array<{
      unit_code: string;
      stage_code: string;
      stage_label: string;
      missing_prev_code: string;
      missing_prev_label: string;
    }> = [];
    const plannedUpdates: Array<{
      unit: UnitRow;
      nextCompleted: string[];
      appliedStages: Array<{ stageCode: string; stageName: string; missingPrevLabel: string }>;
    }> = [];

    for (const u of selectedUnits) {
      const uDoorType = normalizeDoorType(u.door_type, u.door_code);
      const uPipe = pipelineForDoorType(uDoorType);
      const virtualCompleted = [...parseCompletedStages(u.completed_stages_json)];
      const appliedStages: Array<{ stageCode: string; stageName: string; missingPrevLabel: string }> = [];
      for (const sc of sortedStages) {
        if (!uPipe.includes(sc) || virtualCompleted.includes(sc)) continue;
        const idx = uPipe.indexOf(sc);
        let missingPrevLabel = '';
        if (idx > 0) {
          const prevStage = uPipe[idx - 1];
          if (!virtualCompleted.includes(prevStage)) {
            missingPrevLabel = stageLabelForDoorType(prevStage, uDoorType);
            missingItems.push({
              unit_code: u.unit_code,
              stage_code: sc,
              stage_label: stageLabelForDoorType(sc, uDoorType),
              missing_prev_code: prevStage,
              missing_prev_label: missingPrevLabel,
            });
          }
        }
        virtualCompleted.push(sc);
        appliedStages.push({
          stageCode: sc,
          stageName: stageLabelForDoorType(sc, uDoorType),
          missingPrevLabel,
        });
      }
      if (appliedStages.length > 0) {
        plannedUpdates.push({ unit: u, nextCompleted: virtualCompleted, appliedStages });
      }
    }

    if (missingItems.length > 0 && !body?.force_skip) {
      const preview = missingItems
        .slice(0, 4)
        .map((m) => `• ${m.unit_code} (${m.stage_label}) thiếu bước trước: ${m.missing_prev_label}`)
        .join('\n');
      const more = missingItems.length > 4 ? `\n... và ${missingItems.length - 4} mục khác` : '';
      return errRes(
        `Chưa xác nhận bước liền trước:\n${preview}${more}\n\nKiểm tra lại hoặc chọn Xác nhận vượt bước (có lưu vết lịch sử).`,
        409,
        { needs_force_skip: true, missing_items: missingItems },
      );
    }

    if (plannedUpdates.length === 0) {
      const tracking = await buildOrderTrackingPayload(env.DB, orderId, env.LICENSE_SIGNING_SECRET);
      return jsonRes({
        ok: true,
        already_done: true,
        applied_units: 0,
        applied_events: 0,
        message: 'Các cánh và công đoạn đã chọn đều đã xác nhận trước đó.',
        tracking,
      });
    }

    const ts = nowIso();
    const baseNote = (body?.note || '').trim();
    const stmts: D1PreparedStatement[] = [];
    let totalEvents = 0;

    for (const plan of plannedUpdates) {
      const u = plan.unit;
      const uDoorType = normalizeDoorType(u.door_type, u.door_code);
      const nextExpected = nextStageAfterCompleted(plan.nextCompleted, uDoorType);
      const nextUnitStatus = nextExpected === 'done' || plan.nextCompleted.includes('packing') ? 'completed' : 'in_progress';
      stmts.push(
        env.DB.prepare(
          `UPDATE order_units
           SET completed_stages_json = ?, current_stage = ?, unit_status = ?,
               last_actor_id = ?, last_actor_name = ?, last_action_at = ?, updated_at = ?
           WHERE id = ?`,
        ).bind(
          JSON.stringify(plan.nextCompleted),
          nextExpected,
          nextUnitStatus,
          actor.userId,
          actor.accountId,
          ts,
          ts,
          u.id,
        ),
      );
      for (const ap of plan.appliedStages) {
        totalEvents++;
        const evId = baseClientEventId ? `${baseClientEventId}:${u.id}:${ap.stageCode}` : null;
        const skipSuffix = ap.missingPrevLabel ? ` [VƯỢT BƯỚC: chưa xác nhận ${ap.missingPrevLabel}]` : '';
        const evNote = `${baseNote || `${actor.fullName} xác nhận gộp ${ap.stageName}`}${skipSuffix}`;
        stmts.push(
          env.DB.prepare(
            `INSERT INTO unit_step_events (client_event_id, order_id, unit_id, stage_code, action, actor_user_id, actor_name, note, created_at)
             VALUES (?, ?, ?, ?, 'confirm', ?, ?, ?, ?)`,
          ).bind(evId, orderId, u.id, ap.stageCode, actor.userId, actor.accountId, evNote, ts),
        );
      }
    }

    await env.DB.batch(stmts);
    const stageNames = sortedStages.map((s) => stageLabel(s)).join(' + ');
    await recomputeOrderWorkflowRollup(
      env.DB,
      orderId,
      'unit.batch_confirmed',
      `${actor.fullName} xác nhận gộp ${plannedUpdates.length} cánh × [${stageNames}]${missingItems.length > 0 ? ' (có vượt bước)' : ''}`,
      actor.accountId,
    );
    const [tracking, latestSeq] = await Promise.all([
      buildOrderTrackingPayload(env.DB, orderId, env.LICENSE_SIGNING_SECRET),
      getLatestSyncSeq(env.DB),
    ]);
    return jsonRes({
      ok: true,
      latest_seq: latestSeq,
      applied_units: plannedUpdates.length,
      applied_events: totalEvents,
      tracking,
    });
  }

  // 6. Report Defect Issue (with optional R2 photo upload; supports POST /issues/report and /scan/:token/issue)
  const submitDefectIssue = async (
    unit: UnitRow,
    body: {
      stage_code?: string;
      category?: string;
      severity?: string;
      description?: string;
      photo_base64?: string;
      photo_mime?: string;
    } | null,
  ) => {
    const stageCode = (body?.stage_code || unit.current_stage || 'panel_cut').trim();
    const category = (body?.category || 'Lỗi sản xuất').trim();
    const severity = body?.severity === 'remake_cnc' ? 'remake_cnc' : 'rework';
    const description = (body?.description || '').trim();
    const ts = nowIso();

    let photoKey = '';
    if (body?.photo_base64 && body.photo_base64.trim().length > 20) {
      try {
        const rawB64 = body.photo_base64.replace(/^data:image\/\w+;base64,/, '').trim();
        const binStr = atob(rawB64);
        if (binStr.length > 2_600_000) {
          return errRes('Ảnh lỗi vượt quá giới hạn 2.5 MB', 400);
        }
        const bytes = new Uint8Array(binStr.length);
        for (let i = 0; i < binStr.length; i++) bytes[i] = binStr.charCodeAt(i);
        const mime = body.photo_mime === 'image/png' ? 'image/png' : 'image/jpeg';
        const ext = mime === 'image/png' ? 'png' : 'jpg';
        photoKey = `defects/${unit.order_id}/${unit.id}_${Date.now()}.${ext}`;
        await env.UPDATES_BUCKET.put(photoKey, bytes, { httpMetadata: { contentType: mime } });
      } catch {
        return errRes('Dữ liệu ảnh đính kèm không hợp lệ', 400);
      }
    }

    const ins = await env.DB.prepare(
      `INSERT INTO unit_issues (
        order_id, unit_id, unit_code, stage_code, category, severity, description,
        photo_r2_key, status, reported_by, reported_by_name, reported_at
      ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'open', ?, ?, ?)`,
    )
      .bind(
        unit.order_id,
        unit.id,
        unit.unit_code,
        stageCode,
        category,
        severity,
        description,
        photoKey,
        actor.userId,
        actor.fullName,
        ts,
      )
      .run();
    const issueId = Number(ins.meta.last_row_id);

    await env.DB.batch([
      env.DB.prepare(
        `UPDATE order_units
         SET unit_status = 'issue_open', open_issue_id = ?, current_stage = ?,
             last_actor_id = ?, last_actor_name = ?, last_action_at = ?, updated_at = ?
         WHERE id = ?`,
      ).bind(issueId, stageCode, actor.userId, actor.accountId, ts, ts, unit.id),
      env.DB.prepare(
        `INSERT INTO unit_step_events (order_id, unit_id, stage_code, action, actor_user_id, actor_name, note, created_at)
         VALUES (?, ?, ?, 'report_issue', ?, ?, ?, ?)`,
      ).bind(
        unit.order_id,
        unit.id,
        stageCode,
        actor.userId,
        actor.accountId,
        `⚠ BÁO LỖI [${category}] tại ${stageLabel(stageCode)}: ${description || 'Không có ghi chú'}`,
        ts,
      ),
    ]);

    await recomputeOrderWorkflowRollup(
      env.DB,
      unit.order_id,
      'issue.reported',
      `⚠ ${unit.unit_code} báo lỗi "${category}" tại ${stageLabel(stageCode)} (${actor.fullName})`,
      actor.accountId,
    );
    const [tracking, latestSeq] = await Promise.all([
      buildOrderTrackingPayload(env.DB, unit.order_id, env.LICENSE_SIGNING_SECRET),
      getLatestSyncSeq(env.DB),
    ]);
    return jsonRes({ ok: true, latest_seq: latestSeq, issue_id: issueId, tracking }, 201);
  };

  if (path === '/api/v1/workflow/issues/report' && method === 'POST') {
    if (!actor.canReportIssue) {
      return errRes('Tài khoản không có quyền báo lỗi', 403);
    }
    const body = await readJson<{
      unit_token?: string;
      stage_code?: string;
      category?: string;
      severity?: string;
      description?: string;
      photo_base64?: string;
      photo_mime?: string;
    }>(request);
    const unit = await resolveOrProvisionScannedUnit(env.DB, body?.unit_token || '', actor.accountId, actor.userId);
    if (!unit) return errRes('Không tìm thấy mã QR / cánh cửa', 404);
    return await submitDefectIssue(unit, body);
  }

  const scanIssueMatch = path.match(/^\/api\/v1\/workflow\/scan\/(.+)\/issue$/);
  if (scanIssueMatch && method === 'POST') {
    if (!actor.canReportIssue) {
      return errRes('Tài khoản không có quyền báo lỗi', 403);
    }
    const token = decodeURIComponent(scanIssueMatch[1]).trim();
    const unit = await resolveOrProvisionScannedUnit(env.DB, token, actor.accountId, actor.userId);
    if (!unit) return errRes('Không tìm thấy mã QR / cánh cửa', 404);
    const body = await readJson<{
      stage_code?: string;
      category?: string;
      severity?: string;
      description?: string;
      photo_base64?: string;
      photo_mime?: string;
    }>(request);
    return await submitDefectIssue(unit, body);
  }

  // 7. Resolve / Unlock / Return to previous stage
  const resolveMatch = path.match(/^\/api\/v1\/workflow\/issues\/(\d+)\/resolve$/);
  if (resolveMatch && method === 'POST') {
    if (!actor.canResolveIssue) {
      return errRes('Tài khoản không có quyền xử lý / mở khóa lỗi', 403);
    }
    const issueId = Number(resolveMatch[1]);
    const iss = await env.DB.prepare(`SELECT * FROM unit_issues WHERE id = ?`).bind(issueId).first<IssueDbRow>();
    if (!iss) return errRes('Không tìm thấy phiếu lỗi', 404);

    const unit = await env.DB.prepare(`SELECT * FROM order_units WHERE id = ?`).bind(iss.unit_id).first<UnitRow>();
    if (!unit) return errRes('Không tìm thấy cánh cửa', 404);

    const body = await readJson<{ action?: string; target_stage?: string; note?: string }>(request);
    const action = body?.action === 'return_to_stage' ? 'return_to_stage' : 'rework_same_step';
    const note = (body?.note || '').trim();
    const ts = nowIso();

    const uDoorType = normalizeDoorType(unit.door_type, unit.door_code);
    const uPipe = pipelineForDoorType(uDoorType);
    let nextCompleted = parseCompletedStages(unit.completed_stages_json);
    let nextStage = nextStageAfterCompleted(nextCompleted, uDoorType);

    if (action === 'return_to_stage') {
      const target = (body?.target_stage || 'panel_cut').trim();
      const targetIdx = uPipe.indexOf(target);
      if (targetIdx >= 0) {
        const keepStages = new Set<string>(uPipe.slice(0, targetIdx));
        nextCompleted = nextCompleted.filter((s) => keepStages.has(s));
        nextStage = target;
      } else {
        nextCompleted = [];
        nextStage = uPipe[0];
      }
    }

    const nextUnitStatus = nextStage === 'done' || nextCompleted.includes('packing') ? 'completed' : 'in_progress';

    await env.DB.batch([
      env.DB.prepare(
        `UPDATE unit_issues
         SET status = 'resolved', resolved_by = ?, resolved_by_name = ?,
             resolution_action = ?, resolved_note = ?, resolved_at = ?
         WHERE id = ?`,
      ).bind(actor.userId, actor.fullName, action, note, ts, issueId),
      env.DB.prepare(
        `UPDATE order_units
         SET unit_status = ?, open_issue_id = NULL, completed_stages_json = ?, current_stage = ?,
             last_actor_id = ?, last_actor_name = ?, last_action_at = ?, updated_at = ?
         WHERE id = ?`,
      ).bind(
        nextUnitStatus,
        JSON.stringify(nextCompleted),
        nextStage,
        actor.userId,
        actor.accountId,
        ts,
        ts,
        unit.id,
      ),
      env.DB.prepare(
        `INSERT INTO unit_step_events (order_id, unit_id, stage_code, action, actor_user_id, actor_name, note, created_at)
         VALUES (?, ?, ?, 'rework', ?, ?, ?, ?)`,
      ).bind(
        unit.order_id,
        unit.id,
        nextStage,
        actor.userId,
        actor.accountId,
        action === 'return_to_stage'
          ? `${actor.fullName} xử lý lỗi -> trả về ${stageLabel(nextStage)}${note ? `: ${note}` : ''}`
          : `${actor.fullName} mở khóa sửa xong tại ${stageLabel(iss.stage_code)}${note ? `: ${note}` : ''}`,
        ts,
      ),
    ]);

    await recomputeOrderWorkflowRollup(
      env.DB,
      unit.order_id,
      'issue.resolved',
      `✓ ${unit.unit_code} đã xử lý xong lỗi (${actor.fullName})`,
      actor.accountId,
    );
    const [tracking, latestSeq] = await Promise.all([
      buildOrderTrackingPayload(env.DB, unit.order_id, env.LICENSE_SIGNING_SECRET),
      getLatestSyncSeq(env.DB),
    ]);
    return jsonRes({ ok: true, latest_seq: latestSeq, tracking });
  }

  // 8. Warehouse IN/OUT Batch Scan (supports shortage)
  if (method === 'POST' && path === '/api/v1/workflow/warehouse/batch') {
    const body = await readJson<{
      order_id?: number;
      batch_type?: string;
      tokens?: string[];
      is_shortage?: boolean;
      shortage_reason?: string;
    }>(request);

    const orderId = Number(body?.order_id || 0);
    const batchType = body?.batch_type === 'out' ? 'out' : 'in';
    const stageCode = batchType === 'out' ? 'warehouse_out' : 'warehouse_in';
    if (!actor.isManager && !actor.allowedStages.includes(stageCode)) {
      return errRes(`Bạn không có quyền xác nhận '${stageLabel(stageCode)}'`, 403);
    }
    if (!orderId) return errRes('Thiếu order_id', 400);

    const rawTokens = Array.isArray(body?.tokens) ? body.tokens.map((t) => String(t).trim()).filter(Boolean) : [];
    if (rawTokens.length === 0) return errRes('Chưa quét được kiện cửa nào', 400);

    const ordWh = await env.DB.prepare(`SELECT order_code FROM orders WHERE id = ?`)
      .bind(orderId)
      .first<{ order_code: string }>();
    if (!ordWh) return errRes('Không tìm thấy đơn hàng', 404);

    let allUnitsRes = await env.DB.prepare(`SELECT * FROM order_units WHERE order_id = ?`)
      .bind(orderId)
      .all<UnitRow>();
    if ((allUnitsRes.results ?? []).length === 0) {
      await generateUnitsForOrder(env.DB, orderId, actor.accountId, actor.userId);
      allUnitsRes = await env.DB.prepare(`SELECT * FROM order_units WHERE order_id = ?`)
        .bind(orderId)
        .all<UnitRow>();
    }
    const orderUnits = allUnitsRes.results ?? [];
    if (orderUnits.length === 0) return errRes('Đơn hàng chưa có dòng cửa nào', 400);

    const byToken = new Map<string, UnitRow>();
    registerUnitLookupKeys(byToken, ordWh.order_code, orderUnits);

    const matched: UnitRow[] = [];
    const seenIds = new Set<number>();
    for (const t of rawTokens) {
      const u = byToken.get(t.toUpperCase());
      if (!u) {
        return errRes(`Mã '${t}' không thuộc đơn hàng này!`, 409);
      }
      if (u.unit_status === 'issue_open') {
        return errRes(`Kiện ${u.unit_code} đang có lỗi chưa xử lý xong!`, 409);
      }
      if (!seenIds.has(u.id)) {
        seenIds.add(u.id);
        matched.push(u);
      }
    }

    const expectedRemaining = orderUnits.filter((u) => !parseCompletedStages(u.completed_stages_json).includes(stageCode)).length;
    const isShortage = matched.length < expectedRemaining;
    const shortageReason = (body?.shortage_reason || '').trim();
    if (isShortage && !body?.is_shortage) {
      return errRes(
        `Mới quét ${matched.length}/${expectedRemaining} kiện còn lại. Hãy quét đủ hoặc chọn Xuất/Nhập thiếu kèm lý do.`,
        400,
        { needs_shortage_confirm: true, scanned: matched.length, expected: expectedRemaining },
      );
    }
    if (isShortage && !shortageReason) {
      return errRes('Vui lòng nhập lý do khi xác nhận số lượng thiếu', 400);
    }

    const ts = nowIso();
    const stmts: D1PreparedStatement[] = [];
    const scannedCodes: string[] = [];

    for (const u of matched) {
      const comp = parseCompletedStages(u.completed_stages_json);
      if (!comp.includes(stageCode)) {
        comp.push(stageCode);
      }
      const nextStage = nextStageAfterCompleted(comp);
      const nextStatus = batchType === 'out' ? 'shipped' : 'in_stock';
      scannedCodes.push(u.unit_code);
      stmts.push(
        env.DB.prepare(
          `UPDATE order_units
           SET completed_stages_json = ?, current_stage = ?, unit_status = ?,
               last_actor_id = ?, last_actor_name = ?, last_action_at = ?, updated_at = ?
           WHERE id = ?`,
        ).bind(JSON.stringify(comp), nextStage, nextStatus, actor.userId, actor.accountId, ts, ts, u.id),
      );
      stmts.push(
        env.DB.prepare(
          `INSERT INTO unit_step_events (order_id, unit_id, stage_code, action, actor_user_id, actor_name, note, created_at)
           VALUES (?, ?, ?, 'confirm', ?, ?, ?, ?)`,
        ).bind(
          orderId,
          u.id,
          stageCode,
          actor.userId,
          actor.accountId,
          `${actor.fullName} quét ${stageLabel(stageCode)}${isShortage ? ` (Thiếu: ${shortageReason})` : ''}`,
          ts,
        ),
      );
    }

    stmts.push(
      env.DB.prepare(
        `INSERT INTO warehouse_batches (order_id, batch_type, expected_qty, scanned_qty, is_shortage, shortage_reason, unit_codes_json, actor_user_id, actor_name, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      ).bind(
        orderId,
        batchType,
        expectedRemaining,
        matched.length,
        isShortage ? 1 : 0,
        shortageReason,
        JSON.stringify(scannedCodes),
        actor.userId,
        actor.fullName,
        ts,
      ),
    );

    await env.DB.batch(stmts);
    await recomputeOrderWorkflowRollup(
      env.DB,
      orderId,
      `warehouse.${batchType}`,
      `${stageLabel(stageCode)} ${matched.length}/${expectedRemaining} kiện${isShortage ? ` (Thiếu: ${shortageReason})` : ' (Đủ)'}`,
      actor.accountId,
    );
    const [tracking, latestSeq] = await Promise.all([
      buildOrderTrackingPayload(env.DB, orderId, env.LICENSE_SIGNING_SECRET),
      getLatestSyncSeq(env.DB),
    ]);
    return jsonRes({ ok: true, latest_seq: latestSeq, scanned_qty: matched.length, is_shortage: isShortage, tracking });
  }

  // 9. Factory Dashboard (all orders + stage progress + deadline + open issues)
  if (method === 'GET' && path === '/api/v1/workflow/dashboard') {
    if (!actor.access.track_view) {
      return errRes(
        'Tài khoản chưa được cấp quyền xem Bảng Tiến Độ toàn xưởng. Liên hệ Quản trị viên để cấp quyền.',
        403,
        { code: 'track_access_denied' },
      );
    }
    const [ordersRes, unitsRes, latestSeqRow] = await Promise.all([
      env.DB.prepare(`SELECT * FROM orders ORDER BY id DESC LIMIT 200`).all<OrderDbRow>(),
      env.DB.prepare(`SELECT order_id, door_code, door_type, completed_stages_json, unit_status FROM order_units`).all<{
        order_id: number;
        door_code: string;
        door_type?: string;
        completed_stages_json: string;
        unit_status: string;
      }>(),
      env.DB.prepare(`SELECT COALESCE(MAX(seq), 0) AS max_seq FROM workflow_sync_events`).first<{ max_seq: number }>(),
    ]);

    const perOrderStages = new Map<number, Record<string, number>>();
    const perOrderCncUnits = new Map<number, number>();
    const perOrderFlatUnits = new Map<number, number>();
    for (const u of unitsRes.results ?? []) {
      let map = perOrderStages.get(u.order_id);
      if (!map) {
        map = {};
        for (const s of UNIT_PIPELINE_ORDER) map[s] = 0;
        perOrderStages.set(u.order_id, map);
      }
      const uType = normalizeDoorType(u.door_type, u.door_code);
      if (uType === 'flat') {
        perOrderFlatUnits.set(u.order_id, (perOrderFlatUnits.get(u.order_id) ?? 0) + 1);
      } else {
        perOrderCncUnits.set(u.order_id, (perOrderCncUnits.get(u.order_id) ?? 0) + 1);
      }
      const applicable = pipelineForDoorType(uType);
      for (const sc of parseCompletedStages(u.completed_stages_json)) {
        if (applicable.includes(sc) && map[sc] !== undefined) map[sc] += 1;
      }
    }

    const kpis = {
      total_orders: 0,
      waiting_sale: 0,
      waiting_tech: 0,
      in_production: 0,
      with_issues: 0,
      deadline_urgent: 0,
      in_stock: 0,
      completed: 0,
    };

    const orders = (ordersRes.results ?? []).map((o) => {
      const isDone = o.status === 'completed' || (o.total_units > 0 && o.completed_units >= o.total_units);
      const deadline = computeDeadlineMeta(o.delivery_date, isDone);
      const cncCount = perOrderCncUnits.get(o.id) ?? 0;
      const flatCount = perOrderFlatUnits.get(o.id) ?? 0;
      const stageTotals: Record<string, number> = {};
      for (const s of UNIT_PIPELINE_ORDER) {
        stageTotals[s] = s === 'cnc_cut' || s === 'film_lamination' ? cncCount : (o.total_units || 0);
      }
      kpis.total_orders++;
      if (o.status !== 'cancelled') {
        if (isDone) kpis.completed++;
        else if (!o.sale_confirmed_at) kpis.waiting_sale++;
        else if (!o.tech_prepared_at && o.total_units === 0) kpis.waiting_tech++;
        else kpis.in_production++;
        if (o.open_issue_count > 0) kpis.with_issues++;
        if (deadline.deadline_state === 'soon' || deadline.deadline_state === 'overdue') {
          kpis.deadline_urgent++;
        }
      }
      return {
        ...o,
        ...deadline,
        cnc_units: cncCount,
        flat_units: flatCount,
        unit_stage_counts: perOrderStages.get(o.id) ?? {},
        unit_stage_totals: stageTotals,
      };
    });

    return jsonRes({
      ok: true,
      latest_seq: Number(latestSeqRow?.max_seq ?? 0),
      stages_meta: WORKFLOW_STAGES,
      kpis,
      orders,
    });
  }

  // 10. Lightweight Delta Sync Stream
  if (method === 'GET' && path === '/api/v1/workflow/delta') {
    const headSeq = await getLatestSyncSeq(env.DB);
    const bootstrap = url.searchParams.get('bootstrap') === '1';
    if (bootstrap) {
      const recent = Math.min(50, Math.max(0, Number(url.searchParams.get('recent') || 0)));
      let events: Array<{
        seq: number;
        order_id: number;
        event_type: string;
        summary: string;
        actor_name: string;
        created_at: string;
      }> = [];
      if (recent > 0) {
        const rowsRes = await env.DB.prepare(
          `SELECT seq, order_id, event_type, summary, actor_name, created_at
           FROM workflow_sync_events ORDER BY seq DESC LIMIT ?`,
        )
          .bind(recent)
          .all<{
            seq: number;
            order_id: number;
            event_type: string;
            summary: string;
            actor_name: string;
            created_at: string;
          }>();
        events = (rowsRes.results ?? []).slice().reverse();
      }
      return jsonRes({ ok: true, latest_seq: headSeq, head_seq: headSeq, has_more: false, events });
    }

    const since = Math.max(0, Number(url.searchParams.get('since') || 0));
    const rowsRes = await env.DB.prepare(
      `SELECT seq, order_id, event_type, summary, actor_name, created_at
       FROM workflow_sync_events WHERE seq > ? ORDER BY seq ASC LIMIT 100`,
    )
      .bind(since)
      .all<{ seq: number; order_id: number; event_type: string; summary: string; actor_name: string; created_at: string }>();
    const events = rowsRes.results ?? [];
    const latestSeq = events.length > 0 ? events[events.length - 1].seq : Math.max(since, headSeq);
    const hasMore = headSeq > latestSeq;
    return jsonRes({ ok: true, latest_seq: latestSeq, head_seq: headSeq, has_more: hasMore, events });
  }

  return errRes('Workflow route not found', 404);
}
