import { ADMIN_HTML } from './admin_ui';
import { JSQR_INLINE_JS } from './jsqr_inline';
import { MOBILE_MANIFEST_JSON, MOBILE_PWA_HTML, MOBILE_SW_JS } from './mobile_pwa_ui';
import { ORDER_HTML } from './order_ui';
import { REGISTER_HTML } from './register_ui';
import { TRACK_DASHBOARD_HTML } from './track_dashboard_ui';
import {
  composeDoorProductCode,
  computeUserAccess,
  emitSyncEvent,
  ensureWorkflowTables,
  frameFromWall,
  getLatestSyncSeq,
  getUserStagePermissions,
  handleWorkflowApi,
  inferDoorType,
  resolveAdminActor,
} from './workflow_backend';

export interface Env {
  DB: D1Database;
  UPDATES_BUCKET: R2Bucket;
  APP_NAME: string;
  BRAND_OWNER: string;
  ADMIN_API_KEY: string;
  LICENSE_SIGNING_SECRET: string;
  MAIL_WEBHOOK_URL?: string;
  MAIL_WEBHOOK_SECRET?: string;
  RESEND_API_KEY?: string;
  BREVO_API_KEY?: string;
  MAIL_FROM?: string;
}

interface LicenseRow {
  id: number;
  license_key: string;
  plan: string;
  status: string;
  user_id: number | null;
  customer_name: string;
  customer_phone: string;
  max_devices: number;
  issued_by: number | null;
  issued_at: string;
  expires_at: string | null;
  note: string;
  updated_at: string;
}

interface DeviceRow {
  id: number;
  license_id: number;
  machine_hwid: string;
  machine_name: string;
  os_info: string;
  app_version: string;
  activated_at: string;
  last_seen_at: string;
  is_active: number;
}

interface ReleaseRow {
  id: number;
  version: string;
  channel: string;
  exe_r2_key: string;
  setup_r2_key: string;
  sha256: string;
  file_size: number;
  release_notes: string;
  is_mandatory: number;
  is_published: number;
  published_by: number | null;
  published_at: string | null;
}

const KEY_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';

const CORS_HEADERS: Record<string, string> = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, POST, PUT, PATCH, DELETE, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type, X-Admin-Key, X-Account-Id, X-Account-Hwid, X-Account-Proof',
};

function jsonResponse(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      'Content-Type': 'application/json; charset=utf-8',
      ...CORS_HEADERS,
    },
  });
}

function errorResponse(message: string, status = 400): Response {
  return jsonResponse({ ok: false, error: message }, status);
}

function nowIso(): string {
  return new Date().toISOString().replace(/\.\d{3}Z$/, 'Z');
}

function toBase64Url(bytes: Uint8Array): string {
  let bin = '';
  for (let i = 0; i < bytes.length; i++) {
    bin += String.fromCharCode(bytes[i]);
  }
  return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(str: string): Uint8Array {
  const norm = str.replace(/-/g, '+').replace(/_/g, '/');
  const pad = norm.length % 4 === 0 ? '' : '='.repeat(4 - (norm.length % 4));
  const bin = atob(norm + pad);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}

function constantTimeBytesEqual(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) {
    diff |= a[i] ^ b[i];
  }
  return diff === 0;
}

async function sha256Bytes(input: string): Promise<Uint8Array> {
  const buf = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(input));
  return new Uint8Array(buf);
}

async function constantTimeEqual(a: string, b: string): Promise<boolean> {
  if (!a || !b) return false;
  const [ha, hb] = await Promise.all([sha256Bytes(a), sha256Bytes(b)]);
  let diff = 0;
  for (let i = 0; i < ha.length; i++) {
    diff |= ha[i] ^ hb[i];
  }
  return diff === 0;
}

async function verifyAdmin(request: Request, env: Env): Promise<boolean> {
  const provided = request.headers.get('X-Admin-Key') || '';
  return constantTimeEqual(provided, env.ADMIN_API_KEY || '');
}

async function hashPassword(password: string): Promise<string> {
  const salt = new Uint8Array(16);
  crypto.getRandomValues(salt);
  const keyMaterial = await crypto.subtle.importKey(
    'raw',
    new TextEncoder().encode(password),
    'PBKDF2',
    false,
    ['deriveBits'],
  );
  const derived = await crypto.subtle.deriveBits(
    { name: 'PBKDF2', salt, iterations: 100_000, hash: 'SHA-256' },
    keyMaterial,
    256,
  );
  return `pbkdf2_sha256$100000$${toBase64Url(salt)}$${toBase64Url(new Uint8Array(derived))}`;
}

async function verifyPassword(password: string, storedHash: string): Promise<boolean> {
  const parts = storedHash.split('$');
  if (parts.length !== 4 || parts[0] !== 'pbkdf2_sha256') return false;
  const iterations = parseInt(parts[1], 10);
  if (!Number.isFinite(iterations) || iterations < 1000 || iterations > 500_000) return false;
  let salt: Uint8Array;
  let expected: Uint8Array;
  try {
    salt = fromBase64Url(parts[2]);
    expected = fromBase64Url(parts[3]);
  } catch {
    return false;
  }
  const keyMaterial = await crypto.subtle.importKey(
    'raw',
    new TextEncoder().encode(password),
    'PBKDF2',
    false,
    ['deriveBits'],
  );
  const derived = await crypto.subtle.deriveBits(
    { name: 'PBKDF2', salt, iterations, hash: 'SHA-256' },
    keyMaterial,
    expected.length * 8,
  );
  return constantTimeBytesEqual(new Uint8Array(derived), expected);
}

async function signLicensePayload(payload: unknown, secret: string): Promise<string> {
  const payloadBytes = new TextEncoder().encode(JSON.stringify(payload));
  const payloadB64 = toBase64Url(payloadBytes);
  const key = await crypto.subtle.importKey(
    'raw',
    new TextEncoder().encode(secret),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign'],
  );
  const sig = await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(payloadB64));
  return `${payloadB64}.${toBase64Url(new Uint8Array(sig))}`;
}

async function verifySignedProof<T>(proof: string, secret: string): Promise<T | null> {
  const dot = proof.indexOf('.');
  if (dot <= 0) return null;
  const payloadB64 = proof.slice(0, dot);
  const sigB64 = proof.slice(dot + 1);
  if (!payloadB64 || !sigB64 || !secret) return null;
  try {
    const key = await crypto.subtle.importKey(
      'raw',
      new TextEncoder().encode(secret),
      { name: 'HMAC', hash: 'SHA-256' },
      false,
      ['sign'],
    );
    const expectedSig = new Uint8Array(
      await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(payloadB64)),
    );
    const providedSig = fromBase64Url(sigB64);
    if (!constantTimeBytesEqual(providedSig, expectedSig)) return null;
    const decoded = new TextDecoder().decode(fromBase64Url(payloadB64));
    return JSON.parse(decoded) as T;
  } catch {
    return null;
  }
}

async function ensureUserDevicesTable(db: D1Database): Promise<void> {
  await db
    .prepare(
      `CREATE TABLE IF NOT EXISTS user_devices (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER NOT NULL,
        machine_hwid TEXT NOT NULL,
        machine_name TEXT DEFAULT '',
        os_info TEXT DEFAULT '',
        app_version TEXT DEFAULT '',
        activated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        last_seen_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        is_active INTEGER NOT NULL DEFAULT 1,
        UNIQUE (user_id, machine_hwid),
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
      )`,
    )
    .run();
}

async function sha256Hex(input: string): Promise<string> {
  const bytes = await sha256Bytes(input);
  return Array.from(bytes)
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}

let authSchemaReady = false;
async function ensureAuthVerificationTables(db: D1Database): Promise<void> {
  if (authSchemaReady) return;
  try {
    const info = await db.prepare(`PRAGMA table_info(users)`).all<{ name: string }>();
    const cols = new Set((info.results ?? []).map((c) => c.name));
    if (!cols.has('email_verified')) {
      await db.prepare(`ALTER TABLE users ADD COLUMN email_verified INTEGER NOT NULL DEFAULT 1`).run();
    }
    if (!cols.has('email_verified_at')) {
      await db.prepare(`ALTER TABLE users ADD COLUMN email_verified_at TEXT NOT NULL DEFAULT ''`).run();
    }
  } catch {
    // ignore if table not ready yet
  }
  await db
    .prepare(
      `CREATE TABLE IF NOT EXISTS email_verifications (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        user_id INTEGER NOT NULL,
        email TEXT NOT NULL,
        token_hash TEXT NOT NULL,
        otp_code TEXT NOT NULL,
        expires_at TEXT NOT NULL,
        used_at TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
      )`,
    )
    .run();
  await db
    .prepare(`CREATE INDEX IF NOT EXISTS idx_email_verifications_email ON email_verifications(lower(email), id DESC)`)
    .run();
  authSchemaReady = true;
}

let defaultAdminSynced = false;
const SUPER_ADMIN_EMAIL = 'plasticchinhuei@gmail.com';
const SUPER_ADMIN_DEFAULT_PASS = 'admin@1';

async function ensureDefaultAdminUser(db: D1Database): Promise<void> {
  if (defaultAdminSynced) return;
  await ensureAuthVerificationTables(db);
  await db.batch([
    db.prepare(`DELETE FROM user_devices WHERE user_id IN (SELECT id FROM users WHERE lower(email) = 'admin')`),
    db.prepare(`DELETE FROM email_verifications WHERE lower(email) = 'admin'`),
    db.prepare(`DELETE FROM users WHERE lower(email) = 'admin'`),
  ]);
  try {
    await db
      .prepare(`DELETE FROM user_stage_permissions WHERE user_id NOT IN (SELECT id FROM users)`)
      .run();
  } catch {
    // ignore if table not created yet
  }

  const roleRow = await db
    .prepare(`SELECT id FROM roles WHERE code = 'super_admin' LIMIT 1`)
    .first<{ id: number }>();
  const roleId = roleRow?.id ?? 1;
  const ts = nowIso();

  const existing = await db
    .prepare(`SELECT id FROM users WHERE lower(email) = ? LIMIT 1`)
    .bind(SUPER_ADMIN_EMAIL)
    .first<{ id: number }>();
  if (!existing) {
    const passHash = await hashPassword(SUPER_ADMIN_DEFAULT_PASS);
    await db
      .prepare(
        `INSERT OR IGNORE INTO users (email, full_name, phone, password_hash, role_id, status, email_verified, email_verified_at, created_at, updated_at)
         VALUES (?, 'Super Admin ChinHuei', '', ?, ?, 'active', 1, ?, ?, ?)`,
      )
      .bind(SUPER_ADMIN_EMAIL, passHash, roleId, ts, ts, ts)
      .run();
  } else {
    await db
      .prepare(
        `UPDATE users
         SET role_id = ?, status = 'active', email_verified = 1,
             email_verified_at = CASE WHEN email_verified_at = '' THEN ? ELSE email_verified_at END,
             updated_at = ?
         WHERE id = ?`,
      )
      .bind(roleId, ts, ts, existing.id)
      .run();
  }
  defaultAdminSynced = true;
}

function generateEmailOtpCode(): string {
  const arr = new Uint32Array(1);
  crypto.getRandomValues(arr);
  return String(100000 + (arr[0] % 900000));
}

function generateEmailVerifyToken(): string {
  const bytes = new Uint8Array(24);
  crypto.getRandomValues(bytes);
  return toBase64Url(bytes);
}

async function sendVerificationEmail(
  env: Env,
  params: { to: string; fullName: string; verifyUrl: string; otpCode: string },
): Promise<{ delivered: boolean; provider: string; error?: string }> {
  const subject = '[CHIN HUEI] Xác nhận Gmail đăng ký tài khoản';
  const html = `<div style="font-family:Segoe UI,Arial,sans-serif;max-width:520px;margin:0 auto;padding:22px;border:1px solid #e2e8f0;border-radius:12px;">
    <h2 style="color:#e10009;margin:0 0 10px;">CHIN HUEI Door Studio</h2>
    <p>Xin chào <strong>${params.fullName}</strong>,</p>
    <p>Bạn vừa đăng ký tài khoản bằng Gmail <strong>${params.to}</strong>.</p>
    <p>Vui lòng bấm nút bên dưới để xác nhận Gmail ngay:</p>
    <p style="margin:20px 0;">
      <a href="${params.verifyUrl}" style="display:inline-block;background:#e10009;color:#ffffff;text-decoration:none;padding:12px 22px;border-radius:8px;font-weight:700;">Xác Nhận Gmail Ngay</a>
    </p>
    <p style="font-size:12px;color:#64748b;word-break:break-all;">Hoặc copy đường dẫn này mở trên trình duyệt:<br/>${params.verifyUrl}</p>
    <p style="font-size:12.5px;color:#475569;">Lưu ý: Sau khi xác nhận Gmail, tài khoản ở chế độ <strong>Chỉ Xem</strong>. Chỉ Quản trị viên (<code>${SUPER_ADMIN_EMAIL}</code>) mới có thể cấp quyền thao tác.</p>
  </div>`;
  const text = `Xin chao ${params.fullName},\nBam link sau de xac nhan Gmail ngay:\n${params.verifyUrl}\n(Sau khi xac nhan, tai khoan mac dinh Chi Xem cho den khi Admin cap quyen).`;

  const readErrDetail = async (res: Response): Promise<string> => {
    try {
      const raw = (await res.text()).trim().replace(/\s+/g, ' ');
      return raw ? `HTTP ${res.status}: ${raw.slice(0, 180)}` : `HTTP ${res.status}`;
    } catch {
      return `HTTP ${res.status}`;
    }
  };

  if (env.MAIL_WEBHOOK_URL && env.MAIL_WEBHOOK_URL.trim()) {
    try {
      const res = await fetch(env.MAIL_WEBHOOK_URL.trim(), {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          secret: env.MAIL_WEBHOOK_SECRET || '',
          to: params.to,
          subject,
          html,
          text,
        }),
      });
      const raw = (await res.text()).trim();
      let parsed: { ok?: boolean; error?: string } | null = null;
      try {
        parsed = JSON.parse(raw) as { ok?: boolean; error?: string };
      } catch {
        parsed = null;
      }
      if (res.ok && parsed && parsed.ok === true) {
        return { delivered: true, provider: 'apps_script_gmail' };
      }
      const errDetail =
        parsed?.error ||
        (raw ? `HTTP ${res.status}: ${raw.replace(/\s+/g, ' ').slice(0, 180)}` : `HTTP ${res.status}`);
      return { delivered: false, provider: 'apps_script_gmail', error: errDetail };
    } catch (e) {
      return { delivered: false, provider: 'apps_script_gmail', error: String(e) };
    }
  }

  if (env.RESEND_API_KEY && env.RESEND_API_KEY.trim()) {
    try {
      const res = await fetch('https://api.resend.com/emails', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Authorization: `Bearer ${env.RESEND_API_KEY.trim()}`,
        },
        body: JSON.stringify({
          from: env.MAIL_FROM?.trim() || 'CHIN HUEI <onboarding@resend.dev>',
          to: [params.to],
          subject,
          html,
          text,
        }),
      });
      if (res.ok) return { delivered: true, provider: 'resend' };
      return { delivered: false, provider: 'resend', error: await readErrDetail(res) };
    } catch (e) {
      return { delivered: false, provider: 'resend', error: String(e) };
    }
  }

  if (env.BREVO_API_KEY && env.BREVO_API_KEY.trim()) {
    try {
      const res = await fetch('https://api.brevo.com/v3/smtp/email', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'api-key': env.BREVO_API_KEY.trim(),
        },
        body: JSON.stringify({
          sender: { name: 'CHIN HUEI Door Studio', email: env.MAIL_FROM?.trim() || SUPER_ADMIN_EMAIL },
          to: [{ email: params.to, name: params.fullName }],
          subject,
          htmlContent: html,
          textContent: text,
        }),
      });
      if (res.ok) return { delivered: true, provider: 'brevo' };
      return { delivered: false, provider: 'brevo', error: await readErrDetail(res) };
    } catch (e) {
      return { delivered: false, provider: 'brevo', error: String(e) };
    }
  }

  return { delivered: false, provider: 'none', error: 'mail_relay_not_configured' };
}

function renderEmailVerifyPage(ok: boolean, message: string, email?: string): string {
  const color = ok ? '#16a34a' : '#b91c1c';
  const bg = ok ? '#f0fdf4' : '#fef2f2';
  const title = ok ? 'Xác Nhận Gmail Thành Công' : 'Xác Nhận Gmail Không Thành Công';
  return `<!DOCTYPE html>
<html lang="vi">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>CHIN HUEI · ${title}</title>
  <style>
    body { margin: 0; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; background: #f1f5f9; color: #0f172a; padding: 24px 14px; }
    .card { max-width: 480px; margin: 36px auto; background: #fff; border: 1.5px solid #cbd5e1; border-radius: 14px; padding: 22px; box-shadow: 0 12px 28px rgba(15,23,42,0.08); }
    .box { background: ${bg}; border: 1.5px solid ${color}; border-radius: 10px; padding: 14px; margin: 14px 0; color: ${color}; font-weight: 700; }
    .btn { display: inline-block; padding: 10px 16px; border-radius: 8px; background: #e10009; color: #fff; text-decoration: none; font-weight: 700; font-size: 13.5px; }
  </style>
</head>
<body>
  <div class="card">
    <h2 style="margin:0;color:#e10009;">CHIN HUEI · Xác Thực Gmail</h2>
    <div class="box">${message}</div>
    ${email ? `<p style="font-size:13px;color:#475569;">Gmail: <strong>${email}</strong></p>` : ''}
    <p style="font-size:13px;color:#475569;line-height:1.5;">Lưu ý: Tài khoản mới đăng ký mặc định chỉ có quyền <strong>Chỉ Xem</strong>. Hãy liên hệ Quản trị viên (<strong>${SUPER_ADMIN_EMAIL}</strong>) tại cổng Quản trị để được cấp quyền thao tác.</p>
    <div style="display:flex;gap:10px;flex-wrap:wrap;margin-top:14px;">
      <a class="btn" href="/orders">Đăng Nhập Xem Hệ Thống</a>
      <a class="btn" style="background:#33449c;" href="/register">Quay Lại Đăng Ký</a>
    </div>
  </div>
</body>
</html>`;
}

async function ensureDefaultAdminUserLegacyRemoved(): Promise<void> {
  // replaced by ensureDefaultAdminUser above
}

function generateLicenseKey(): string {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  const groups: string[] = [];
  for (let g = 0; g < 4; g++) {
    let chunk = '';
    for (let i = 0; i < 4; i++) {
      chunk += KEY_ALPHABET[bytes[g * 4 + i] % KEY_ALPHABET.length];
    }
    groups.push(chunk);
  }
  return `CH-${groups.join('-')}`;
}

function compareSemver(a: string, b: string): number {
  const pa = a.replace(/^v/i, '').split('.').map((n) => parseInt(n, 10) || 0);
  const pb = b.replace(/^v/i, '').split('.').map((n) => parseInt(n, 10) || 0);
  const len = Math.max(pa.length, pb.length, 3);
  for (let i = 0; i < len; i++) {
    const va = pa[i] ?? 0;
    const vb = pb[i] ?? 0;
    if (va > vb) return 1;
    if (va < vb) return -1;
  }
  return 0;
}

async function logAudit(
  db: D1Database,
  action: string,
  targetType: string,
  targetId: string,
  detail: unknown,
  ip: string,
  actorUserId: number | null = null,
): Promise<void> {
  await db
    .prepare(
      `INSERT INTO audit_logs (actor_user_id, action, target_type, target_id, detail_json, ip_address)
       VALUES (?, ?, ?, ?, ?, ?)`,
    )
    .bind(actorUserId, action, targetType, targetId, JSON.stringify(detail ?? {}), ip)
    .run();
}

async function getLicensePermissions(db: D1Database, userId: number | null): Promise<{
  role: string | null;
  permissions: string[];
}> {
  if (!userId) {
    return { role: 'standard_client', permissions: ['app.use', 'gcode.export'] };
  }
  const userRow = await db
    .prepare(
      `SELECT u.status AS user_status, r.id AS role_id, r.code AS role_code
       FROM users u JOIN roles r ON r.id = u.role_id
       WHERE u.id = ?`,
    )
    .bind(userId)
    .first<{ user_status: string; role_id: number; role_code: string }>();

  if (!userRow || userRow.user_status !== 'active') {
    return { role: userRow?.role_code ?? null, permissions: [] };
  }

  const permsRes = await db
    .prepare(
      `SELECT p.code FROM role_permissions rp
       JOIN permissions p ON p.id = rp.permission_id
       WHERE rp.role_id = ?
       ORDER BY p.id`,
    )
    .bind(userRow.role_id)
    .all<{ code: string }>();

  return {
    role: userRow.role_code,
    permissions: (permsRes.results ?? []).map((r) => r.code),
  };
}

function isExpired(expiresAt: string | null): boolean {
  if (!expiresAt) return false;
  const ts = Date.parse(expiresAt);
  return Number.isFinite(ts) && ts < Date.now();
}

async function readJson<T>(request: Request): Promise<T | null> {
  try {
    return (await request.json()) as T;
  } catch {
    return null;
  }
}

function clientIp(request: Request): string {
  return request.headers.get('CF-Connecting-IP') || '';
}

interface OrderRow {
  id: number;
  order_code: string;
  project_name: string;
  customer_name: string;
  customer_phone: string;
  customer_address: string;
  note: string;
  order_date: string;
  delivery_date: string;
  wall_thickness_note: string;
  frame_type_note: string;
  drawing_note: string;
  prepared_by: string;
  production_by: string;
  approved_by: string;
  frame_thick: number;
  tech_gap: number;
  floor_gap: number;
  hinge_gap: number;
  lock_gap: number;
  total_amount: number;
  status: string;
  created_by_user_id: number | null;
  created_by_account: string;
  created_at: string;
  updated_at: string;
}

interface OrderItemRow {
  id: number;
  order_id: number;
  stt: number;
  door_code: string;
  qty: number;
  unit: string;
  line_total: number;
  note: string;
  opening_w: number;
  opening_h: number;
  wall_thick: number;
  leaf_w: number;
  leaf_h: number;
  color_code: string;
  open_dir: string;
  lock_type: string;
  board_size: string;
  frame_type: string;
  frame_long: number;
  frame_short: number;
  frame_long_override: number | null;
  frame_short_override: number | null;
}

interface OrderItemInput {
  stt?: number;
  door_code?: string;
  door_type?: string;
  qty?: number;
  unit?: string;
  line_total?: number;
  note?: string;
  opening_w?: number;
  opening_h?: number;
  wall_thick?: number;
  leaf_w?: number;
  leaf_h?: number;
  color_code?: string;
  open_dir?: string;
  lock_type?: string;
  board_size?: string;
  frame_type?: string;
  frame_long?: number;
  frame_short?: number;
  frame_long_override?: number | null;
  frame_short_override?: number | null;
}

interface OrderPayloadInput {
  order_code?: string;
  project_name?: string;
  customer_name?: string;
  customer_phone?: string;
  customer_address?: string;
  note?: string;
  order_date?: string;
  delivery_date?: string;
  wall_thickness_note?: string;
  frame_type_note?: string;
  drawing_note?: string;
  prepared_by?: string;
  production_by?: string;
  approved_by?: string;
  frame_thick?: number;
  tech_gap?: number;
  floor_gap?: number;
  hinge_gap?: number;
  lock_gap?: number;
  status?: string;
  items?: OrderItemInput[];
}

interface OrderTechParams {
  frame_thick: number;
  tech_gap: number;
  floor_gap: number;
  hinge_gap: number;
  lock_gap: number;
}

const ORDER_EXTRA_COLUMNS: readonly [string, string][] = [
  ['order_date', "TEXT NOT NULL DEFAULT ''"],
  ['delivery_date', "TEXT NOT NULL DEFAULT ''"],
  ['wall_thickness_note', "TEXT NOT NULL DEFAULT ''"],
  ['frame_type_note', "TEXT NOT NULL DEFAULT ''"],
  ['drawing_note', "TEXT NOT NULL DEFAULT ''"],
  ['prepared_by', "TEXT NOT NULL DEFAULT 'Người lập biểu'"],
  ['production_by', "TEXT NOT NULL DEFAULT 'Bộ phận sản xuất'"],
  ['approved_by', "TEXT NOT NULL DEFAULT 'Tổng Giám đốc - LU KUO CHANG'"],
  ['frame_thick', 'REAL NOT NULL DEFAULT 27'],
  ['tech_gap', 'REAL NOT NULL DEFAULT 7'],
  ['floor_gap', 'REAL NOT NULL DEFAULT 10'],
  ['hinge_gap', 'REAL NOT NULL DEFAULT 4'],
  ['lock_gap', 'REAL NOT NULL DEFAULT 4'],
];

const ORDER_ITEM_EXTRA_COLUMNS: readonly [string, string][] = [
  ['opening_w', 'REAL NOT NULL DEFAULT 0'],
  ['opening_h', 'REAL NOT NULL DEFAULT 0'],
  ['wall_thick', 'REAL NOT NULL DEFAULT 0'],
  ['leaf_w', 'REAL NOT NULL DEFAULT 0'],
  ['leaf_h', 'REAL NOT NULL DEFAULT 0'],
  ['color_code', "TEXT NOT NULL DEFAULT ''"],
  ['open_dir', "TEXT NOT NULL DEFAULT ''"],
  ['lock_type', "TEXT NOT NULL DEFAULT ''"],
  ['board_size', "TEXT NOT NULL DEFAULT ''"],
  ['frame_type', "TEXT NOT NULL DEFAULT ''"],
  ['frame_long', 'REAL NOT NULL DEFAULT 0'],
  ['frame_short', 'REAL NOT NULL DEFAULT 0'],
  ['frame_long_override', 'REAL DEFAULT NULL'],
  ['frame_short_override', 'REAL DEFAULT NULL'],
  ['door_type', "TEXT NOT NULL DEFAULT 'cnc'"],
];

let ordersSchemaReady = false;

async function ensureOrdersTables(db: D1Database): Promise<void> {
  if (ordersSchemaReady) return;
  await db.batch([
    db.prepare(
      `CREATE TABLE IF NOT EXISTS orders (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        order_code TEXT NOT NULL UNIQUE,
        project_name TEXT NOT NULL,
        customer_name TEXT NOT NULL,
        customer_phone TEXT DEFAULT '',
        customer_address TEXT DEFAULT '',
        note TEXT DEFAULT '',
        order_date TEXT NOT NULL DEFAULT '',
        delivery_date TEXT NOT NULL DEFAULT '',
        wall_thickness_note TEXT NOT NULL DEFAULT '',
        frame_type_note TEXT NOT NULL DEFAULT '',
        drawing_note TEXT NOT NULL DEFAULT '',
        prepared_by TEXT NOT NULL DEFAULT 'Người lập biểu',
        production_by TEXT NOT NULL DEFAULT 'Bộ phận sản xuất',
        approved_by TEXT NOT NULL DEFAULT 'Tổng Giám đốc - LU KUO CHANG',
        frame_thick REAL NOT NULL DEFAULT 27,
        tech_gap REAL NOT NULL DEFAULT 7,
        floor_gap REAL NOT NULL DEFAULT 10,
        hinge_gap REAL NOT NULL DEFAULT 4,
        lock_gap REAL NOT NULL DEFAULT 4,
        total_amount REAL NOT NULL DEFAULT 0,
        status TEXT NOT NULL DEFAULT 'new' CHECK (status IN ('new', 'in_production', 'completed', 'cancelled')),
        created_by_user_id INTEGER,
        created_by_account TEXT DEFAULT '',
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        FOREIGN KEY (created_by_user_id) REFERENCES users(id) ON DELETE SET NULL
      )`,
    ),
    db.prepare(
      `CREATE TABLE IF NOT EXISTS order_items (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        order_id INTEGER NOT NULL,
        stt INTEGER NOT NULL,
        door_code TEXT NOT NULL,
        door_type TEXT NOT NULL DEFAULT 'cnc',
        qty REAL NOT NULL DEFAULT 1,
        unit TEXT NOT NULL DEFAULT 'Bộ',
        line_total REAL NOT NULL DEFAULT 0,
        note TEXT DEFAULT '',
        opening_w REAL NOT NULL DEFAULT 0,
        opening_h REAL NOT NULL DEFAULT 0,
        wall_thick REAL NOT NULL DEFAULT 0,
        leaf_w REAL NOT NULL DEFAULT 0,
        leaf_h REAL NOT NULL DEFAULT 0,
        color_code TEXT NOT NULL DEFAULT '',
        open_dir TEXT NOT NULL DEFAULT '',
        lock_type TEXT NOT NULL DEFAULT '',
        board_size TEXT NOT NULL DEFAULT '',
        frame_type TEXT NOT NULL DEFAULT '',
        frame_long REAL NOT NULL DEFAULT 0,
        frame_short REAL NOT NULL DEFAULT 0,
        frame_long_override REAL DEFAULT NULL,
        frame_short_override REAL DEFAULT NULL,
        FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE
      )`,
    ),
  ]);

  const [ordersInfo, itemsInfo] = await db.batch([
    db.prepare(`PRAGMA table_info(orders)`),
    db.prepare(`PRAGMA table_info(order_items)`),
  ]);
  const existingOrderCols = new Set(
    ((ordersInfo.results ?? []) as { name: string }[]).map((r) => r.name),
  );
  const existingItemCols = new Set(
    ((itemsInfo.results ?? []) as { name: string }[]).map((r) => r.name),
  );

  for (const [col, def] of ORDER_EXTRA_COLUMNS) {
    if (!existingOrderCols.has(col)) {
      try {
        await db.prepare(`ALTER TABLE orders ADD COLUMN ${col} ${def}`).run();
      } catch (err) {
        if (!/duplicate column/i.test(String(err))) throw err;
      }
    }
  }
  for (const [col, def] of ORDER_ITEM_EXTRA_COLUMNS) {
    if (!existingItemCols.has(col)) {
      try {
        await db.prepare(`ALTER TABLE order_items ADD COLUMN ${col} ${def}`).run();
      } catch (err) {
        if (!/duplicate column/i.test(String(err))) throw err;
      }
    }
  }
  ordersSchemaReady = true;
}

function numOrDef(v: unknown, def: number): number {
  if (v === undefined || v === null || v === '') return def;
  const n = Number(v);
  return Number.isFinite(n) && n >= 0 ? n : def;
}

function optOverride(v: unknown): number | null {
  if (v === undefined || v === null || v === '') return null;
  const n = Number(v);
  return Number.isFinite(n) && n >= 0 ? n : null;
}

function round1(v: number): number {
  return Math.round(v * 10) / 10;
}

function extractOrderMeta(body: OrderPayloadInput | null) {
  return {
    order_date: String(body?.order_date ?? '').trim(),
    delivery_date: String(body?.delivery_date ?? '').trim(),
    wall_thickness_note: String(body?.wall_thickness_note ?? '').trim(),
    frame_type_note: String(body?.frame_type_note ?? '').trim(),
    drawing_note: String(body?.drawing_note ?? '').trim(),
    prepared_by: String(body?.prepared_by ?? 'Người lập biểu').trim() || 'Người lập biểu',
    production_by: String(body?.production_by ?? 'Bộ phận sản xuất').trim() || 'Bộ phận sản xuất',
    approved_by:
      String(body?.approved_by ?? 'Tổng Giám đốc - LU KUO CHANG').trim() ||
      'Tổng Giám đốc - LU KUO CHANG',
    frame_thick: numOrDef(body?.frame_thick, 27),
    tech_gap: numOrDef(body?.tech_gap, 7),
    floor_gap: numOrDef(body?.floor_gap, 10),
    hinge_gap: numOrDef(body?.hinge_gap, 4),
    lock_gap: numOrDef(body?.lock_gap, 4),
  };
}

function computeCompositeItem(raw: OrderItemInput, tech: OrderTechParams) {
  const openingW = numOrDef(raw.opening_w, 0);
  const openingH = numOrDef(raw.opening_h, 0);
  const wallThick = numOrDef(raw.wall_thick, 0);
  const deductW = 2 * (tech.frame_thick + tech.tech_gap) + tech.hinge_gap + tech.lock_gap;
  const deductH = tech.frame_thick + tech.tech_gap + tech.floor_gap;
  const leafW = openingW > 0 ? Math.max(0, round1(openingW - deductW)) : 0;
  const leafH = openingH > 0 ? Math.max(0, round1(openingH - deductH)) : 0;
  const boardSize =
    openingW <= 0 || leafW <= 0
      ? ''
      : leafW <= 720
        ? 'Khổ 725'
        : leafW <= 835
          ? 'Khổ 840'
          : leafW <= 950
            ? 'Khổ 960'
            : 'Ngoại cỡ';
  const frameType = frameFromWall(wallThick)?.frameType ?? '';
  const frameLongOverride = optOverride(raw.frame_long_override);
  const frameShortOverride = optOverride(raw.frame_short_override);
  const frameLong =
    frameLongOverride !== null
      ? round1(frameLongOverride)
      : openingH > 0
        ? round1(openingH - tech.tech_gap + 30)
        : 0;
  const frameShort =
    frameShortOverride !== null
      ? round1(frameShortOverride)
      : openingW > 0
        ? round1(openingW - 2 * tech.tech_gap)
        : 0;
  return {
    opening_w: openingW,
    opening_h: openingH,
    wall_thick: wallThick,
    leaf_w: leafW,
    leaf_h: leafH,
    color_code: String(raw.color_code || '').trim(),
    open_dir: String(raw.open_dir || '').trim(),
    lock_type: String(raw.lock_type || '').trim(),
    board_size: boardSize,
    frame_type: frameType,
    frame_long: frameLong,
    frame_short: frameShort,
    frame_long_override: frameLongOverride,
    frame_short_override: frameShortOverride,
  };
}

async function verifyOrderActor(
  request: Request,
  env: Env,
): Promise<{
  userId: number | null;
  accountId: string;
  roleCode: string;
  permissions: string[];
  isAdmin: boolean;
  canCreateOrders: boolean;
  canManageOrders: boolean;
} | null> {
  if (await verifyAdmin(request, env)) {
    return {
      userId: null,
      accountId: 'admin_key',
      roleCode: 'super_admin',
      permissions: ['app.use', 'orders.create', 'orders.manage'],
      isAdmin: true,
      canCreateOrders: true,
      canManageOrders: true,
    };
  }
  const accountId = (request.headers.get('X-Account-Id') || '').trim().toLowerCase();
  const hwid = (request.headers.get('X-Account-Hwid') || '').trim();
  const proofStr = (request.headers.get('X-Account-Proof') || '').trim();
  if (!accountId || !hwid || !proofStr) return null;

  const verified = await verifySignedProof<{
    auth_mode?: string;
    user_id?: number;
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
    `SELECT u.id, u.email, u.status, r.code AS role_code
     FROM users u JOIN roles r ON r.id = u.role_id
     WHERE lower(u.email) = ? LIMIT 1`,
  )
    .bind(accountId)
    .first<{ id: number; email: string; status: string; role_code: string }>();
  if (!user || user.status !== 'active') return null;

  try {
    const dev = await env.DB.prepare(
      `SELECT is_active FROM user_devices WHERE user_id = ? AND machine_hwid = ? LIMIT 1`,
    )
      .bind(user.id, hwid)
      .first<{ is_active: number }>();
    if (dev && dev.is_active !== 1) return null;
  } catch {
    // ignore if table not initialized
  }

  const rbac = await getLicensePermissions(env.DB, user.id);
  const access = computeUserAccess(user.role_code, rbac.permissions, []);
  return {
    userId: user.id,
    accountId: user.email,
    roleCode: user.role_code,
    permissions: rbac.permissions,
    isAdmin: user.role_code === 'super_admin' || user.role_code === 'dealer_admin' || user.role_code === 'production_manager',
    canCreateOrders: access.orders_create,
    canManageOrders: access.orders_manage,
  };
}

async function loadOrderWithItems(db: D1Database, orderId: number) {
  const ord = await db.prepare(`SELECT * FROM orders WHERE id = ?`).bind(orderId).first<OrderRow>();
  if (!ord) return null;
  const itemsRes = await db
    .prepare(`SELECT * FROM order_items WHERE order_id = ? ORDER BY stt ASC, id ASC`)
    .bind(orderId)
    .all<OrderItemRow>();
  return { ...ord, items: itemsRes.results ?? [] };
}

interface NormalizedOrderItem {
  stt: number;
  door_code: string;
  door_type: 'cnc' | 'flat';
  qty: number;
  unit: string;
  line_total: number;
  note: string;
  opening_w: number;
  opening_h: number;
  wall_thick: number;
  leaf_w: number;
  leaf_h: number;
  color_code: string;
  open_dir: string;
  lock_type: string;
  board_size: string;
  frame_type: string;
  frame_long: number;
  frame_short: number;
  frame_long_override: number | null;
  frame_short_override: number | null;
}

function normalizeOrderItems(
  raw: OrderItemInput[] | undefined,
  tech: OrderTechParams,
): {
  items: NormalizedOrderItem[];
  totalAmount: number;
  error?: string;
} {
  if (!Array.isArray(raw) || raw.length === 0) {
    return { items: [], totalAmount: 0, error: 'Đơn hàng phải có ít nhất 1 dòng cửa' };
  }
  const items: NormalizedOrderItem[] = [];
  let totalAmount = 0;
  for (let i = 0; i < raw.length; i++) {
    const r = raw[i];
    const doorCode = String(r?.door_code || '').trim();
    const qty = Number(r?.qty ?? 1);
    const unit = String(r?.unit || 'Bộ').trim() || 'Bộ';
    const lineTotal = Number(r?.line_total ?? 0);
    if (!doorCode) {
      return { items: [], totalAmount: 0, error: `Dòng ${i + 1}: Thiếu Tên sản phẩm / Mã Cửa` };
    }
    if (!Number.isFinite(qty) || qty <= 0) {
      return { items: [], totalAmount: 0, error: `Dòng ${i + 1}: Số lượng phải > 0` };
    }
    if (!Number.isFinite(lineTotal) || lineTotal < 0) {
      return { items: [], totalAmount: 0, error: `Dòng ${i + 1}: Thành tiền không hợp lệ` };
    }
    const comp = computeCompositeItem(r, tech);
    const composedDoor = composeDoorProductCode(
      doorCode,
      comp.wall_thick,
      comp.opening_w,
      comp.opening_h,
      comp.color_code,
    );
    const finalDoorCode = composedDoor || doorCode;
    const rawType = String(r?.door_type || '').trim().toLowerCase();
    const doorType: 'cnc' | 'flat' =
      rawType === 'flat' ? 'flat' : rawType === 'cnc' ? 'cnc' : inferDoorType(finalDoorCode);
    items.push({
      stt: i + 1,
      door_code: finalDoorCode,
      door_type: doorType,
      qty,
      unit,
      line_total: lineTotal,
      note: String(r?.note || '').trim(),
      ...comp,
    });
    totalAmount += lineTotal;
  }
  return { items, totalAmount };
}

function prepareInsertOrderItems(db: D1Database, orderId: number, items: NormalizedOrderItem[]) {
  return items.map((it) =>
    db
      .prepare(
        `INSERT INTO order_items (
          order_id, stt, door_code, door_type, qty, unit, line_total, note,
          opening_w, opening_h, wall_thick, leaf_w, leaf_h,
          color_code, open_dir, lock_type, board_size, frame_type,
          frame_long, frame_short, frame_long_override, frame_short_override
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      )
      .bind(
        orderId,
        it.stt,
        it.door_code,
        it.door_type,
        it.qty,
        it.unit,
        it.line_total,
        it.note,
        it.opening_w,
        it.opening_h,
        it.wall_thick,
        it.leaf_w,
        it.leaf_h,
        it.color_code,
        it.open_dir,
        it.lock_type,
        it.board_size,
        it.frame_type,
        it.frame_long,
        it.frame_short,
        it.frame_long_override,
        it.frame_short_override,
      ),
  );
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    if (request.method === 'OPTIONS') {
      return new Response(null, { status: 204, headers: CORS_HEADERS });
    }

    const url = new URL(request.url);
    const path = url.pathname;
    const method = request.method.toUpperCase();
    const ip = clientIp(request);

    try {
      // 1. Standalone Public Ordering App, Admin Web Portal & Registration Page
      if (method === 'GET' && (path === '/' || path === '/orders')) {
        return new Response(ORDER_HTML, {
          status: 200,
          headers: { 'Content-Type': 'text/html; charset=utf-8' },
        });
      }
      if (method === 'GET' && path === '/admin') {
        return new Response(ADMIN_HTML, {
          status: 200,
          headers: { 'Content-Type': 'text/html; charset=utf-8' },
        });
      }
      if (method === 'GET' && path === '/register') {
        return new Response(REGISTER_HTML, {
          status: 200,
          headers: { 'Content-Type': 'text/html; charset=utf-8' },
        });
      }
      if (method === 'GET' && path === '/verify-email') {
        await ensureWorkflowTables(env.DB);
        await ensureDefaultAdminUser(env.DB);
        const token = (url.searchParams.get('token') || '').trim();
        const email = (url.searchParams.get('email') || '').trim().toLowerCase();
        if (!token || !email) {
          return new Response(renderEmailVerifyPage(false, 'Thiếu token hoặc địa chỉ Gmail xác nhận.'), {
            status: 400,
            headers: { 'Content-Type': 'text/html; charset=utf-8' },
          });
        }
        const tokenHash = await sha256Hex(token);
        const row = await env.DB.prepare(
          `SELECT id, user_id, expires_at, used_at FROM email_verifications
           WHERE lower(email) = ? AND token_hash = ?
           ORDER BY id DESC LIMIT 1`,
        )
          .bind(email, tokenHash)
          .first<{ id: number; user_id: number; expires_at: string; used_at: string }>();
        if (!row) {
          return new Response(renderEmailVerifyPage(false, 'Link xác nhận Gmail không hợp lệ hoặc đã hết hạn.', email), {
            status: 400,
            headers: { 'Content-Type': 'text/html; charset=utf-8' },
          });
        }
        const ts = nowIso();
        if (row.used_at) {
          return new Response(renderEmailVerifyPage(true, '✓ Gmail này đã được xác nhận trước đó!', email), {
            status: 200,
            headers: { 'Content-Type': 'text/html; charset=utf-8' },
          });
        }
        if (row.expires_at < ts) {
          return new Response(renderEmailVerifyPage(false, 'Link xác nhận đã hết hạn. Vui lòng bấm Gửi lại email trên trang /register.', email), {
            status: 400,
            headers: { 'Content-Type': 'text/html; charset=utf-8' },
          });
        }
        await env.DB.batch([
          env.DB.prepare(`UPDATE users SET email_verified = 1, email_verified_at = ?, updated_at = ? WHERE id = ?`).bind(ts, ts, row.user_id),
          env.DB.prepare(`UPDATE email_verifications SET used_at = ? WHERE id = ?`).bind(ts, row.id),
        ]);
        await logAudit(env.DB, 'auth.verify_email', 'user', String(row.user_id), { email, via: 'link' }, ip, row.user_id);
        return new Response(
          renderEmailVerifyPage(true, '✓ Xác nhận Gmail thành công! Bạn đã có thể đăng nhập ở chế độ Chỉ Xem.', email),
          { status: 200, headers: { 'Content-Type': 'text/html; charset=utf-8' } },
        );
      }
      if (method === 'GET' && path === '/track') {
        return new Response(TRACK_DASHBOARD_HTML, {
          status: 200,
          headers: { 'Content-Type': 'text/html; charset=utf-8' },
        });
      }
      if (method === 'GET' && path === '/m') {
        return new Response(MOBILE_PWA_HTML, {
          status: 200,
          headers: { 'Content-Type': 'text/html; charset=utf-8' },
        });
      }
      if (method === 'GET' && path === '/m/manifest.json') {
        return new Response(MOBILE_MANIFEST_JSON, {
          status: 200,
          headers: { 'Content-Type': 'application/manifest+json; charset=utf-8' },
        });
      }
      if (method === 'GET' && path === '/m/sw.js') {
        return new Response(MOBILE_SW_JS, {
          status: 200,
          headers: { 'Content-Type': 'application/javascript; charset=utf-8' },
        });
      }
      if (method === 'GET' && path === '/m/jsqr.js') {
        return new Response(JSQR_INLINE_JS, {
          status: 200,
          headers: {
            'Content-Type': 'application/javascript; charset=utf-8',
            'Cache-Control': 'public, max-age=604800',
          },
        });
      }
      const scanPageMatch = path.match(/^\/s\/(.+)$/);
      if (method === 'GET' && scanPageMatch) {
        const tok = decodeURIComponent(scanPageMatch[1]).trim();
        const html = MOBILE_PWA_HTML.replace('"__PREFILL_TOKEN__"', JSON.stringify(tok));
        return new Response(html, {
          status: 200,
          headers: { 'Content-Type': 'text/html; charset=utf-8' },
        });
      }

      const wfRes = await handleWorkflowApi(request, env, url);
      if (wfRes) return wfRes;

      // 2. Health check
      if (method === 'GET' && path === '/api/v1/health') {
        await env.DB.prepare('SELECT 1 AS ok').first();
        await env.UPDATES_BUCKET.list({ limit: 1 });
        return jsonResponse({
          ok: true,
          app: env.APP_NAME,
          brand: env.BRAND_OWNER,
          db: 'ok',
          storage: 'ok',
          time: nowIso(),
        });
      }

      // 3. Auto Update APIs
      if (method === 'GET' && path === '/api/v1/update/latest') {
        const channel = url.searchParams.get('channel') === 'beta' ? 'beta' : 'stable';
        const current = (url.searchParams.get('current') || '0.0.0').trim();
        const rel = await env.DB.prepare(
          `SELECT * FROM app_releases
           WHERE channel = ? AND is_published = 1
           ORDER BY id DESC LIMIT 1`,
        )
          .bind(channel)
          .first<ReleaseRow>();

        if (!rel) {
          return jsonResponse({ ok: true, has_update: false, channel, current, latest: null });
        }

        const hasUpdate = compareSemver(rel.version, current) > 0;
        const origin = url.origin;
        return jsonResponse({
          ok: true,
          has_update: hasUpdate,
          channel,
          current,
          version: rel.version,
          sha256: rel.sha256,
          file_size: rel.file_size,
          is_mandatory: rel.is_mandatory === 1,
          release_notes: rel.release_notes,
          published_at: rel.published_at,
          download_url: `${origin}/api/v1/update/download/${encodeURIComponent(rel.version)}/exe`,
          setup_url: rel.setup_r2_key
            ? `${origin}/api/v1/update/download/${encodeURIComponent(rel.version)}/setup`
            : null,
        });
      }

      const dlMatch = path.match(/^\/api\/v1\/update\/download\/([^/]+)\/(exe|setup)$/);
      if (dlMatch && (method === 'GET' || method === 'HEAD')) {
        const version = decodeURIComponent(dlMatch[1]);
        const kind = dlMatch[2];
        const rel = await env.DB.prepare(
          `SELECT * FROM app_releases WHERE version = ? AND is_published = 1 ORDER BY id DESC LIMIT 1`,
        )
          .bind(version)
          .first<ReleaseRow>();

        if (!rel) {
          return errorResponse('Release not found or not published', 404);
        }
        const r2Key = kind === 'setup' ? rel.setup_r2_key : rel.exe_r2_key;
        if (!r2Key) {
          return errorResponse('Requested artifact not available for this release', 404);
        }

        const obj =
          method === 'HEAD'
            ? await env.UPDATES_BUCKET.head(r2Key)
            : await env.UPDATES_BUCKET.get(r2Key);
        if (!obj) {
          return errorResponse('Artifact missing on Server storage', 404);
        }

        const fileName =
          kind === 'setup' ? 'ChinHuei_Door_Studio_Setup.exe' : 'ChinHuei_Door_Studio.exe';
        const headers = new Headers(CORS_HEADERS);
        headers.set('Content-Type', 'application/octet-stream');
        headers.set('Content-Disposition', `attachment; filename="${fileName}"`);
        headers.set('Content-Length', String(obj.size));
        headers.set('ETag', obj.httpEtag);
        headers.set('X-SHA256', rel.sha256);

        if (method === 'HEAD') {
          return new Response(null, { status: 200, headers });
        }
        const bodyObj = obj as R2ObjectBody;
        return new Response(bodyObj.body, { status: 200, headers });
      }

      // 4. Client License Activation / Verification / Deactivation
      if (method === 'POST' && path === '/api/v1/license/activate') {
        const body = await readJson<{
          license_key?: string;
          machine_hwid?: string;
          machine_name?: string;
          os_info?: string;
          app_version?: string;
        }>(request);
        const licenseKey = (body?.license_key || '').trim().toUpperCase();
        const hwid = (body?.machine_hwid || '').trim();
        if (!licenseKey || !hwid) {
          return errorResponse('Thiếu license_key hoặc machine_hwid', 400);
        }

        const lic = await env.DB.prepare(`SELECT * FROM licenses WHERE license_key = ?`)
          .bind(licenseKey)
          .first<LicenseRow>();
        if (!lic) return errorResponse('License Key không tồn tại', 404);
        if (lic.status !== 'active') return errorResponse(`License đang ở trạng thái: ${lic.status}`, 403);
        if (isExpired(lic.expires_at)) return errorResponse('License Key đã hết hạn', 403);

        const rbac = await getLicensePermissions(env.DB, lic.user_id);
        if (lic.user_id && !rbac.permissions.includes('app.use')) {
          return errorResponse('Tài khoản liên kết không có quyền sử dụng phần mềm (app.use)', 403);
        }

        const existingDev = await env.DB.prepare(
          `SELECT * FROM license_devices WHERE license_id = ? AND machine_hwid = ?`,
        )
          .bind(lic.id, hwid)
          .first<DeviceRow>();

        const activeCountRow = await env.DB.prepare(
          `SELECT COUNT(*) AS cnt FROM license_devices WHERE license_id = ? AND is_active = 1`,
        )
          .bind(lic.id)
          .first<{ cnt: number }>();
        const activeCount = Number(activeCountRow?.cnt ?? 0);

        const ts = nowIso();
        const mName = (body?.machine_name || '').trim();
        const osInfo = (body?.os_info || '').trim();
        const appVer = (body?.app_version || '').trim();

        let newActiveCount = activeCount;
        if (existingDev) {
          if (existingDev.is_active === 0 && activeCount >= lic.max_devices) {
            return errorResponse(
              `Đã đạt giới hạn tối đa ${lic.max_devices} thiết bị cho key này`,
              403,
            );
          }
          await env.DB.prepare(
            `UPDATE license_devices
             SET is_active = 1, machine_name = ?, os_info = ?, app_version = ?, last_seen_at = ?
             WHERE id = ?`,
          )
            .bind(mName || existingDev.machine_name, osInfo || existingDev.os_info, appVer || existingDev.app_version, ts, existingDev.id)
            .run();
          if (existingDev.is_active === 0) newActiveCount += 1;
        } else {
          if (activeCount >= lic.max_devices) {
            return errorResponse(
              `Đã đạt giới hạn tối đa ${lic.max_devices} thiết bị cho key này`,
              403,
            );
          }
          await env.DB.prepare(
            `INSERT INTO license_devices (license_id, machine_hwid, machine_name, os_info, app_version, activated_at, last_seen_at, is_active)
             VALUES (?, ?, ?, ?, ?, ?, ?, 1)`,
          )
            .bind(lic.id, hwid, mName, osInfo, appVer, ts, ts)
            .run();
          newActiveCount += 1;
        }

        const proofPayload = {
          license_key: lic.license_key,
          plan: lic.plan,
          machine_hwid: hwid,
          role: rbac.role,
          permissions: rbac.permissions,
          expires_at: lic.expires_at,
          verified_at: ts,
        };
        const proof = await signLicensePayload(proofPayload, env.LICENSE_SIGNING_SECRET);
        await logAudit(env.DB, 'license.activate', 'license', String(lic.id), { hwid, mName, appVer }, ip, lic.user_id);

        return jsonResponse({
          ok: true,
          valid: true,
          license_key: lic.license_key,
          plan: lic.plan,
          customer_name: lic.customer_name,
          expires_at: lic.expires_at,
          max_devices: lic.max_devices,
          active_devices: newActiveCount,
          role: rbac.role,
          permissions: rbac.permissions,
          proof,
        });
      }

      if (method === 'POST' && path === '/api/v1/license/verify') {
        const body = await readJson<{
          license_key?: string;
          machine_hwid?: string;
          app_version?: string;
        }>(request);
        const licenseKey = (body?.license_key || '').trim().toUpperCase();
        const hwid = (body?.machine_hwid || '').trim();
        if (!licenseKey || !hwid) {
          return errorResponse('Thiếu license_key hoặc machine_hwid', 400);
        }

        const lic = await env.DB.prepare(`SELECT * FROM licenses WHERE license_key = ?`)
          .bind(licenseKey)
          .first<LicenseRow>();
        if (!lic) return jsonResponse({ ok: false, valid: false, reason: 'not_found' }, 404);
        if (lic.status !== 'active') {
          return jsonResponse({ ok: false, valid: false, reason: `status_${lic.status}` }, 403);
        }
        if (isExpired(lic.expires_at)) {
          return jsonResponse({ ok: false, valid: false, reason: 'expired' }, 403);
        }

        const dev = await env.DB.prepare(
          `SELECT * FROM license_devices WHERE license_id = ? AND machine_hwid = ? AND is_active = 1`,
        )
          .bind(lic.id, hwid)
          .first<DeviceRow>();
        if (!dev) {
          return jsonResponse({ ok: false, valid: false, reason: 'device_not_activated' }, 403);
        }

        const rbac = await getLicensePermissions(env.DB, lic.user_id);
        if (lic.user_id && !rbac.permissions.includes('app.use')) {
          return jsonResponse({ ok: false, valid: false, reason: 'permission_denied' }, 403);
        }

        const ts = nowIso();
        await env.DB.prepare(`UPDATE license_devices SET last_seen_at = ?, app_version = ? WHERE id = ?`)
          .bind(ts, (body?.app_version || '').trim() || dev.app_version, dev.id)
          .run();

        const proofPayload = {
          license_key: lic.license_key,
          plan: lic.plan,
          machine_hwid: hwid,
          role: rbac.role,
          permissions: rbac.permissions,
          expires_at: lic.expires_at,
          verified_at: ts,
        };
        const proof = await signLicensePayload(proofPayload, env.LICENSE_SIGNING_SECRET);

        return jsonResponse({
          ok: true,
          valid: true,
          plan: lic.plan,
          expires_at: lic.expires_at,
          role: rbac.role,
          permissions: rbac.permissions,
          proof,
        });
      }

      if (method === 'POST' && path === '/api/v1/license/deactivate') {
        const body = await readJson<{ license_key?: string; machine_hwid?: string }>(request);
        const licenseKey = (body?.license_key || '').trim().toUpperCase();
        const hwid = (body?.machine_hwid || '').trim();
        if (!licenseKey || !hwid) {
          return errorResponse('Thiếu license_key hoặc machine_hwid', 400);
        }
        const lic = await env.DB.prepare(`SELECT id FROM licenses WHERE license_key = ?`)
          .bind(licenseKey)
          .first<{ id: number }>();
        if (!lic) return errorResponse('License Key không tồn tại', 404);

        await env.DB.prepare(
          `UPDATE license_devices SET is_active = 0, last_seen_at = ? WHERE license_id = ? AND machine_hwid = ?`,
        )
          .bind(nowIso(), lic.id, hwid)
          .run();
        await logAudit(env.DB, 'license.deactivate', 'license', String(lic.id), { hwid }, ip);
        return jsonResponse({ ok: true });
      }

      // 4b. Independent Account Registration & ID+Password Login (bound to HWID)
      if (method === 'POST' && path === '/api/v1/auth/register') {
        const body = await readJson<{
          account_id?: string;
          email?: string;
          full_name?: string;
          phone?: string;
          password?: string;
        }>(request);
        const accountId = (body?.account_id || body?.email || '').trim().toLowerCase();
        const fullName = (body?.full_name || '').trim();
        const phone = (body?.phone || '').trim();
        const password = body?.password || '';
        if (!/^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(accountId)) {
          return errorResponse('Vui lòng nhập địa chỉ Gmail / Email hợp lệ để đăng ký và nhận xác nhận.', 400);
        }
        if (fullName.length < 2) {
          return errorResponse('Họ và tên phải có ít nhất 2 ký tự', 400);
        }
        if (password.length < 4) {
          return errorResponse('Mật khẩu phải có ít nhất 4 ký tự', 400);
        }

        await ensureWorkflowTables(env.DB);
        await ensureDefaultAdminUser(env.DB);
        const dup = await env.DB.prepare(`SELECT id FROM users WHERE lower(email) = ?`)
          .bind(accountId)
          .first<{ id: number }>();
        if (dup) {
          return errorResponse('Gmail / Tài khoản này đã tồn tại trên hệ thống', 409);
        }

        const roleRow = await env.DB.prepare(`SELECT id FROM roles WHERE code = 'viewer' LIMIT 1`)
          .first<{ id: number }>();
        const roleId = roleRow?.id ?? 4;
        const passHash = await hashPassword(password);
        const ts = nowIso();
        const res = await env.DB.prepare(
          `INSERT INTO users (email, full_name, phone, password_hash, role_id, status, email_verified, email_verified_at, created_at, updated_at)
           VALUES (?, ?, ?, ?, ?, 'active', 0, '', ?, ?)`,
        )
          .bind(accountId, fullName, phone, passHash, roleId, ts, ts)
          .run();
        const newId = Number(res.meta.last_row_id);

        const rawToken = generateEmailVerifyToken();
        const tokenHash = await sha256Hex(rawToken);
        const otpCode = generateEmailOtpCode();
        const expiresAt = new Date(Date.now() + 24 * 60 * 60 * 1000).toISOString().replace(/\.\d{3}Z$/, 'Z');
        await env.DB.prepare(
          `INSERT INTO email_verifications (user_id, email, token_hash, otp_code, expires_at, used_at, created_at)
           VALUES (?, ?, ?, ?, ?, '', ?)`,
        )
          .bind(newId, accountId, tokenHash, otpCode, expiresAt, ts)
          .run();

        const verifyUrl = `${url.origin}/verify-email?token=${encodeURIComponent(rawToken)}&email=${encodeURIComponent(accountId)}`;
        const mailRes = await sendVerificationEmail(env, {
          to: accountId,
          fullName,
          verifyUrl,
          otpCode,
        });

        await logAudit(
          env.DB,
          'auth.register',
          'user',
          String(newId),
          { account_id: accountId, role: 'viewer', mail_sent: mailRes.delivered, mail_provider: mailRes.provider },
          ip,
          newId,
        );
        return jsonResponse(
          {
            ok: true,
            id: newId,
            account_id: accountId,
            full_name: fullName,
            role: 'viewer',
            status: 'active',
            email_verified: false,
            mail_sent: mailRes.delivered,
            mail_provider: mailRes.provider,
            mail_notice: mailRes.delivered
              ? `Đã gửi email xác nhận tới ${accountId}. Mở Gmail và bấm nút "Xác Nhận Gmail Ngay" trong thư là hoàn tất.`
              : `Chưa cấu hình máy chủ gửi Gmail tự động (${mailRes.error || 'none'}). Hãy báo Admin (${SUPER_ADMIN_EMAIL}) duyệt Gmail tại trang Quản trị (/admin).`,
          },
          201,
        );
      }

      if (method === 'POST' && path === '/api/v1/auth/verify-email') {
        await ensureWorkflowTables(env.DB);
        await ensureDefaultAdminUser(env.DB);
        const body = await readJson<{ email?: string; account_id?: string; otp?: string; token?: string }>(request);
        const email = (body?.email || body?.account_id || '').trim().toLowerCase();
        const otp = (body?.otp || '').trim();
        const token = (body?.token || '').trim();
        if (!email || (!otp && !token)) {
          return errorResponse('Thiếu Gmail hoặc mã OTP xác nhận', 400);
        }
        const user = await env.DB.prepare(`SELECT id, email_verified FROM users WHERE lower(email) = ? LIMIT 1`)
          .bind(email)
          .first<{ id: number; email_verified: number }>();
        if (!user) return errorResponse('Không tìm thấy tài khoản Gmail này', 404);
        if (user.email_verified === 1) {
          return jsonResponse({ ok: true, email_verified: true, message: 'Gmail đã được xác nhận trước đó.' });
        }

        const ts = nowIso();
        let verRow: { id: number; expires_at: string; used_at: string } | null = null;
        if (token) {
          const tHash = await sha256Hex(token);
          verRow = await env.DB.prepare(
            `SELECT id, expires_at, used_at FROM email_verifications
             WHERE user_id = ? AND token_hash = ? ORDER BY id DESC LIMIT 1`,
          )
            .bind(user.id, tHash)
            .first<{ id: number; expires_at: string; used_at: string }>();
        } else {
          verRow = await env.DB.prepare(
            `SELECT id, expires_at, used_at FROM email_verifications
             WHERE user_id = ? AND otp_code = ? AND used_at = '' ORDER BY id DESC LIMIT 1`,
          )
            .bind(user.id, otp)
            .first<{ id: number; expires_at: string; used_at: string }>();
        }
        if (!verRow || verRow.used_at || verRow.expires_at < ts) {
          return errorResponse('Mã OTP / link xác nhận không đúng hoặc đã hết hạn.', 400);
        }
        await env.DB.batch([
          env.DB.prepare(`UPDATE users SET email_verified = 1, email_verified_at = ?, updated_at = ? WHERE id = ?`).bind(ts, ts, user.id),
          env.DB.prepare(`UPDATE email_verifications SET used_at = ? WHERE id = ?`).bind(ts, verRow.id),
        ]);
        await logAudit(env.DB, 'auth.verify_email', 'user', String(user.id), { email, via: 'otp' }, ip, user.id);
        return jsonResponse({
          ok: true,
          email_verified: true,
          message: '✓ Đã xác nhận Gmail! Bạn có thể đăng nhập ở chế độ Chỉ Xem; liên hệ Admin để được cấp quyền thao tác.',
        });
      }

      if (method === 'POST' && path === '/api/v1/auth/resend-verification') {
        await ensureWorkflowTables(env.DB);
        await ensureDefaultAdminUser(env.DB);
        const body = await readJson<{ email?: string; account_id?: string }>(request);
        const email = (body?.email || body?.account_id || '').trim().toLowerCase();
        if (!email) return errorResponse('Thiếu địa chỉ Gmail', 400);
        const user = await env.DB.prepare(`SELECT id, full_name, email_verified FROM users WHERE lower(email) = ? LIMIT 1`)
          .bind(email)
          .first<{ id: number; full_name: string; email_verified: number }>();
        if (!user) return errorResponse('Không tìm thấy tài khoản Gmail này', 404);
        if (user.email_verified === 1) {
          return jsonResponse({ ok: true, already_verified: true, mail_sent: false, mail_notice: 'Gmail này đã được xác nhận.' });
        }

        const latest = await env.DB.prepare(
          `SELECT created_at FROM email_verifications WHERE user_id = ? ORDER BY id DESC LIMIT 1`,
        )
          .bind(user.id)
          .first<{ created_at: string }>();
        if (latest && Date.now() - Date.parse(latest.created_at) < 45_000) {
          return errorResponse('Vui lòng đợi khoảng 45 giây trước khi gửi lại email xác nhận.', 429);
        }

        const rawToken = generateEmailVerifyToken();
        const tokenHash = await sha256Hex(rawToken);
        const otpCode = generateEmailOtpCode();
        const ts = nowIso();
        const expiresAt = new Date(Date.now() + 24 * 60 * 60 * 1000).toISOString().replace(/\.\d{3}Z$/, 'Z');
        await env.DB.prepare(
          `INSERT INTO email_verifications (user_id, email, token_hash, otp_code, expires_at, used_at, created_at)
           VALUES (?, ?, ?, ?, ?, '', ?)`,
        )
          .bind(user.id, email, tokenHash, otpCode, expiresAt, ts)
          .run();

        const verifyUrl = `${url.origin}/verify-email?token=${encodeURIComponent(rawToken)}&email=${encodeURIComponent(email)}`;
        const mailRes = await sendVerificationEmail(env, {
          to: email,
          fullName: user.full_name || email,
          verifyUrl,
          otpCode,
        });
        return jsonResponse({
          ok: true,
          mail_sent: mailRes.delivered,
          mail_provider: mailRes.provider,
          mail_notice: mailRes.delivered
            ? `Đã gửi lại email xác nhận tới ${email}. Mở Gmail và bấm link xác nhận trong thư.`
            : `Chưa cấu hình gửi mail tự động (${mailRes.error || 'none'}). Hãy báo Admin (${SUPER_ADMIN_EMAIL}) duyệt Gmail tại /admin.`,
        });
      }

      if (method === 'POST' && path === '/api/v1/auth/login') {
        const body = await readJson<{
          account_id?: string;
          email?: string;
          password?: string;
          machine_hwid?: string;
          machine_name?: string;
          os_info?: string;
          app_version?: string;
        }>(request);
        const accountId = (body?.account_id || body?.email || '').trim().toLowerCase();
        const password = body?.password || '';
        const hwid = (body?.machine_hwid || '').trim();
        if (!accountId || !password || !hwid) {
          return errorResponse('Thiếu tài khoản, mật khẩu hoặc machine_hwid', 400);
        }

        await ensureUserDevicesTable(env.DB);
        await ensureWorkflowTables(env.DB);
        await ensureDefaultAdminUser(env.DB);
        await ensureDefaultAdminUser(env.DB);

        const user = await env.DB.prepare(
          `SELECT id, email, full_name, password_hash, role_id, status, email_verified
           FROM users WHERE lower(email) = ? LIMIT 1`,
        )
          .bind(accountId)
          .first<{
            id: number;
            email: string;
            full_name: string;
            password_hash: string;
            role_id: number;
            status: string;
            email_verified: number;
          }>();

        if (!user || !(await verifyPassword(password, user.password_hash))) {
          return errorResponse('Sai tài khoản hoặc mật khẩu', 401);
        }
        if (user.status !== 'active') {
          return errorResponse(`Tài khoản đang ở trạng thái: ${user.status}`, 403);
        }

        const rbac = await getLicensePermissions(env.DB, user.id);
        if (user.email_verified !== 1 && rbac.role !== 'super_admin') {
          return jsonResponse(
            {
              ok: false,
              code: 'email_not_verified',
              error: `Gmail ${user.email} chưa được xác nhận. Vui lòng mở hộp thư Gmail bấm link xác nhận hoặc xác nhận OTP tại /register (hoặc nhờ Admin duyệt).`,
            },
            403,
          );
        }
        if (!rbac.permissions.includes('app.use')) {
          return errorResponse('Tài khoản không có quyền sử dụng phần mềm (app.use)', 403);
        }

        const ts = nowIso();
        const mName = (body?.machine_name || '').trim();
        const osInfo = (body?.os_info || '').trim();
        const appVer = (body?.app_version || '').trim();

        await env.DB.prepare(
          `INSERT INTO user_devices (user_id, machine_hwid, machine_name, os_info, app_version, activated_at, last_seen_at, is_active)
           VALUES (?, ?, ?, ?, ?, ?, ?, 1)
           ON CONFLICT(user_id, machine_hwid) DO UPDATE SET
             is_active = 1,
             machine_name = CASE WHEN excluded.machine_name != '' THEN excluded.machine_name ELSE user_devices.machine_name END,
             os_info = CASE WHEN excluded.os_info != '' THEN excluded.os_info ELSE user_devices.os_info END,
             app_version = CASE WHEN excluded.app_version != '' THEN excluded.app_version ELSE user_devices.app_version END,
             last_seen_at = excluded.last_seen_at`,
        )
          .bind(user.id, hwid, mName, osInfo, appVer, ts, ts)
          .run();

        const proofPayload = {
          auth_mode: 'account',
          user_id: user.id,
          account_id: user.email,
          machine_hwid: hwid,
          role: rbac.role,
          permissions: rbac.permissions,
          verified_at: ts,
        };
        const proof = await signLicensePayload(proofPayload, env.LICENSE_SIGNING_SECRET);
        await logAudit(env.DB, 'auth.login', 'user', String(user.id), { account_id: user.email, hwid, mName, appVer }, ip, user.id);

        const stageAccess = await getUserStagePermissions(
          env.DB,
          user.id,
          rbac.role || '',
          rbac.permissions,
        );
        const access = computeUserAccess(
          rbac.role || '',
          rbac.permissions,
          stageAccess.allowed_stages,
        );
        return jsonResponse({
          ok: true,
          valid: true,
          auth_mode: 'account',
          user_id: user.id,
          account_id: user.email,
          customer_name: user.full_name,
          plan: rbac.role || 'account',
          role: rbac.role,
          permissions: rbac.permissions,
          allowed_stages: stageAccess.allowed_stages,
          can_resolve_issue: stageAccess.can_resolve_issue,
          access,
          proof,
        });
      }

      if (method === 'POST' && path === '/api/v1/auth/verify') {
        const body = await readJson<{
          account_id?: string;
          machine_hwid?: string;
          proof?: string;
          app_version?: string;
        }>(request);
        const accountId = (body?.account_id || '').trim().toLowerCase();
        const hwid = (body?.machine_hwid || '').trim();
        const proofStr = (body?.proof || '').trim();
        if (!accountId || !hwid || !proofStr) {
          return errorResponse('Thiếu account_id, machine_hwid hoặc proof', 400);
        }

        const verified = await verifySignedProof<{
          auth_mode?: string;
          user_id?: number;
          account_id?: string;
          machine_hwid?: string;
        }>(proofStr, env.LICENSE_SIGNING_SECRET);
        if (
          !verified ||
          verified.auth_mode !== 'account' ||
          (verified.account_id || '').toLowerCase() !== accountId ||
          verified.machine_hwid !== hwid
        ) {
          return jsonResponse({ ok: false, valid: false, reason: 'invalid_proof' }, 401);
        }

        await ensureUserDevicesTable(env.DB);
        await ensureWorkflowTables(env.DB);
        await ensureDefaultAdminUser(env.DB);
        const user = await env.DB.prepare(
          `SELECT id, email, full_name, status FROM users WHERE lower(email) = ? LIMIT 1`,
        )
          .bind(accountId)
          .first<{ id: number; email: string; full_name: string; status: string }>();
        if (!user) return jsonResponse({ ok: false, valid: false, reason: 'user_not_found' }, 404);
        if (user.status !== 'active') {
          return jsonResponse({ ok: false, valid: false, reason: `user_${user.status}` }, 403);
        }

        const dev = await env.DB.prepare(
          `SELECT id, app_version FROM user_devices WHERE user_id = ? AND machine_hwid = ? AND is_active = 1`,
        )
          .bind(user.id, hwid)
          .first<{ id: number; app_version: string }>();
        if (!dev) {
          return jsonResponse({ ok: false, valid: false, reason: 'device_logged_out' }, 403);
        }

        const rbac = await getLicensePermissions(env.DB, user.id);
        if (!rbac.permissions.includes('app.use')) {
          return jsonResponse({ ok: false, valid: false, reason: 'permission_denied' }, 403);
        }

        const ts = nowIso();
        await env.DB.prepare(`UPDATE user_devices SET last_seen_at = ?, app_version = ? WHERE id = ?`)
          .bind(ts, (body?.app_version || '').trim() || dev.app_version, dev.id)
          .run();

        const nextProof = await signLicensePayload(
          {
            auth_mode: 'account',
            user_id: user.id,
            account_id: user.email,
            machine_hwid: hwid,
            role: rbac.role,
            permissions: rbac.permissions,
            verified_at: ts,
          },
          env.LICENSE_SIGNING_SECRET,
        );

        const stageAccess = await getUserStagePermissions(
          env.DB,
          user.id,
          rbac.role || '',
          rbac.permissions,
        );
        const access = computeUserAccess(
          rbac.role || '',
          rbac.permissions,
          stageAccess.allowed_stages,
        );
        return jsonResponse({
          ok: true,
          valid: true,
          auth_mode: 'account',
          account_id: user.email,
          customer_name: user.full_name,
          plan: rbac.role || 'account',
          role: rbac.role,
          permissions: rbac.permissions,
          allowed_stages: stageAccess.allowed_stages,
          can_resolve_issue: stageAccess.can_resolve_issue,
          access,
          proof: nextProof,
        });
      }

      if (method === 'POST' && path === '/api/v1/auth/logout') {
        const body = await readJson<{ account_id?: string; machine_hwid?: string }>(request);
        const accountId = (body?.account_id || '').trim().toLowerCase();
        const hwid = (body?.machine_hwid || '').trim();
        if (!accountId || !hwid) {
          return errorResponse('Thiếu account_id hoặc machine_hwid', 400);
        }
        await ensureUserDevicesTable(env.DB);
        const user = await env.DB.prepare(`SELECT id FROM users WHERE lower(email) = ? LIMIT 1`)
          .bind(accountId)
          .first<{ id: number }>();
        if (user) {
          await env.DB.prepare(
            `UPDATE user_devices SET is_active = 0, last_seen_at = ? WHERE user_id = ? AND machine_hwid = ?`,
          )
            .bind(nowIso(), user.id, hwid)
            .run();
          await logAudit(env.DB, 'auth.logout', 'user', String(user.id), { hwid }, ip, user.id);
        }
        return jsonResponse({ ok: true });
      }

      // 4b. Public Web Order Submission (no login wall; optionally attributes logged-in actor)
      if (method === 'POST' && path === '/api/v1/public/orders') {
        await ensureOrdersTables(env.DB);
        await ensureWorkflowTables(env.DB);
        const actor = await verifyOrderActor(request, env);
        if (actor && !actor.canCreateOrders) {
          return errorResponse(
            `Tài khoản đang ở chế độ Chỉ Xem (${actor.roleCode}). Chỉ Quản trị viên (${SUPER_ADMIN_EMAIL}) mới có thể cấp quyền thao tác.`,
            403,
          );
        }
        const body = await readJson<OrderPayloadInput>(request);

        const customerName = (body?.customer_name || '').trim();
        const customerPhone = (body?.customer_phone || '').trim();
        const projectName = (body?.project_name || '').trim() || customerName;
        if (!customerName || !customerPhone) {
          return errorResponse('Thiếu Tên khách hàng hoặc Số điện thoại', 400);
        }
        if (Array.isArray(body?.items) && body.items.length > 100) {
          return errorResponse('Đơn hàng công khai tối đa 100 dòng cửa mỗi lần gửi', 400);
        }
        const meta = extractOrderMeta(body);
        const norm = normalizeOrderItems(body?.items, meta);
        if (norm.error) return errorResponse(norm.error, 400);

        let orderCode = (body?.order_code || '').trim();
        if (orderCode) {
          const dup = await env.DB.prepare(`SELECT id FROM orders WHERE lower(order_code) = lower(?)`)
            .bind(orderCode)
            .first<{ id: number }>();
          if (dup) {
            return errorResponse(`Mã Đơn hàng '${orderCode}' đã tồn tại`, 409);
          }
        } else {
          const ymd = nowIso().slice(0, 10).replace(/-/g, '');
          const rnd = new Uint8Array(4);
          for (let attempt = 0; attempt < 5; attempt++) {
            crypto.getRandomValues(rnd);
            let suffix = '';
            for (let i = 0; i < rnd.length; i++) {
              suffix += KEY_ALPHABET[rnd[i] % KEY_ALPHABET.length];
            }
            const candidate = `CH-${ymd}-${suffix}`;
            const dup = await env.DB.prepare(`SELECT id FROM orders WHERE lower(order_code) = lower(?)`)
              .bind(candidate)
              .first<{ id: number }>();
            if (!dup) {
              orderCode = candidate;
              break;
            }
          }
          if (!orderCode) {
            orderCode = `CH-${ymd}-${Date.now().toString(36).toUpperCase().slice(-4)}`;
          }
        }

        const ts = nowIso();
        const ins = await env.DB.prepare(
          `INSERT INTO orders (
            order_code, project_name, customer_name, customer_phone, customer_address, note,
            order_date, delivery_date, wall_thickness_note, frame_type_note, drawing_note,
            prepared_by, production_by, approved_by,
            frame_thick, tech_gap, floor_gap, hinge_gap, lock_gap,
            total_amount, status, created_by_user_id, created_by_account, created_at, updated_at
          ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'new', ?, ?, ?, ?)`,
        )
          .bind(
            orderCode,
            projectName,
            customerName,
            customerPhone,
            (body?.customer_address || '').trim(),
            (body?.note || '').trim(),
            meta.order_date,
            meta.delivery_date,
            meta.wall_thickness_note,
            meta.frame_type_note,
            meta.drawing_note,
            meta.prepared_by,
            meta.production_by,
            meta.approved_by,
            meta.frame_thick,
            meta.tech_gap,
            meta.floor_gap,
            meta.hinge_gap,
            meta.lock_gap,
            norm.totalAmount,
            actor?.userId ?? null,
            actor?.accountId ?? 'web-guest',
            ts,
            ts,
          )
          .run();
        const newId = Number(ins.meta.last_row_id);

        const itemStmts = prepareInsertOrderItems(env.DB, newId, norm.items);
        if (itemStmts.length > 0) {
          await env.DB.batch(itemStmts);
        }

        const created = await loadOrderWithItems(env.DB, newId);
        await logAudit(
          env.DB,
          'order.public_create',
          'order',
          String(newId),
          { order_code: orderCode, total_amount: norm.totalAmount, item_count: norm.items.length },
          ip,
          actor?.userId ?? null,
        );
        await emitSyncEvent(
          env.DB,
          newId,
          'order.created',
          `Đơn mới ${orderCode} từ Web (${customerName})`,
          actor?.accountId ?? 'web-guest',
        );
        return jsonResponse({ ok: true, order: created }, 201);
      }

      // 4c. Web & Desktop Synced Orders API (/api/v1/orders*)
      if (path === '/api/v1/orders' || path.startsWith('/api/v1/orders/')) {
        const actor = await verifyOrderActor(request, env);
        if (!actor) {
          return errorResponse('Unauthorized: Vui lòng đăng nhập tài khoản hợp lệ', 401);
        }
        await ensureOrdersTables(env.DB);
        await ensureWorkflowTables(env.DB);

        if (method === 'GET' && path === '/api/v1/orders') {
          const q = (url.searchParams.get('q') || '').trim().toLowerCase();
          const stFilter = (url.searchParams.get('status') || '').trim();
          const [ordersRes, itemsRes, latestSeq] = await Promise.all([
            env.DB.prepare(`SELECT * FROM orders ORDER BY id DESC LIMIT 200`).all<OrderRow>(),
            env.DB.prepare(`SELECT * FROM order_items ORDER BY order_id DESC, stt ASC, id ASC`).all<OrderItemRow>(),
            getLatestSyncSeq(env.DB),
          ]);
          const itemMap = new Map<number, OrderItemRow[]>();
          for (const it of itemsRes.results ?? []) {
            const arr = itemMap.get(it.order_id) ?? [];
            arr.push(it);
            itemMap.set(it.order_id, arr);
          }
          const orders = (ordersRes.results ?? [])
            .filter((o) => {
              if (stFilter && o.status !== stFilter) return false;
              if (!q) return true;
              return (
                o.order_code.toLowerCase().includes(q) ||
                o.project_name.toLowerCase().includes(q) ||
                o.customer_name.toLowerCase().includes(q) ||
                o.customer_phone.toLowerCase().includes(q)
              );
            })
            .map((o) => ({ ...o, items: itemMap.get(o.id) ?? [] }));
          return jsonResponse({ ok: true, latest_seq: latestSeq, orders });
        }

        if (method === 'POST' && path === '/api/v1/orders') {
          if (!actor.canCreateOrders) {
            return errorResponse(
              `Tài khoản đang ở chế độ Chỉ Xem (${actor.roleCode}). Chỉ Quản trị viên (${SUPER_ADMIN_EMAIL}) mới có thể cấp quyền tạo đơn hàng.`,
              403,
            );
          }
          const body = await readJson<OrderPayloadInput>(request);

          const orderCode = (body?.order_code || '').trim();
          const customerName = (body?.customer_name || '').trim();
          const projectName = (body?.project_name || '').trim() || customerName;
          if (!orderCode || !customerName) {
            return errorResponse('Thiếu Mã Đơn hàng hoặc Tên Khách hàng', 400);
          }
          const meta = extractOrderMeta(body);
          const norm = normalizeOrderItems(body?.items, meta);
          if (norm.error) return errorResponse(norm.error, 400);

          const dup = await env.DB.prepare(`SELECT id FROM orders WHERE lower(order_code) = lower(?)`)
            .bind(orderCode)
            .first<{ id: number }>();
          if (dup) {
            return errorResponse(`Mã Đơn hàng '${orderCode}' đã tồn tại`, 409);
          }

          const ts = nowIso();
          const ins = await env.DB.prepare(
            `INSERT INTO orders (
              order_code, project_name, customer_name, customer_phone, customer_address, note,
              order_date, delivery_date, wall_thickness_note, frame_type_note, drawing_note,
              prepared_by, production_by, approved_by,
              frame_thick, tech_gap, floor_gap, hinge_gap, lock_gap,
              total_amount, status, created_by_user_id, created_by_account, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'new', ?, ?, ?, ?)`,
          )
            .bind(
              orderCode,
              projectName,
              customerName,
              (body?.customer_phone || '').trim(),
              (body?.customer_address || '').trim(),
              (body?.note || '').trim(),
              meta.order_date,
              meta.delivery_date,
              meta.wall_thickness_note,
              meta.frame_type_note,
              meta.drawing_note,
              meta.prepared_by,
              meta.production_by,
              meta.approved_by,
              meta.frame_thick,
              meta.tech_gap,
              meta.floor_gap,
              meta.hinge_gap,
              meta.lock_gap,
              norm.totalAmount,
              actor.userId,
              actor.accountId,
              ts,
              ts,
            )
            .run();
          const newId = Number(ins.meta.last_row_id);

          const itemStmts = prepareInsertOrderItems(env.DB, newId, norm.items);
          if (itemStmts.length > 0) {
            await env.DB.batch(itemStmts);
          }

          const created = await loadOrderWithItems(env.DB, newId);
          await logAudit(
            env.DB,
            'order.create',
            'order',
            String(newId),
            { order_code: orderCode, total_amount: norm.totalAmount, item_count: norm.items.length },
            ip,
            actor.userId,
          );
          await emitSyncEvent(
            env.DB,
            newId,
            'order.created',
            `Tạo mới đơn ${orderCode} (${customerName})`,
            actor.accountId,
          );
          return jsonResponse({ ok: true, order: created }, 201);
        }

        const ordStatusMatch = path.match(/^\/api\/v1\/orders\/(\d+)\/status$/);
        if (ordStatusMatch && method === 'PATCH') {
          if (!actor.canManageOrders) {
            return errorResponse(
              'Tài khoản chưa được cấp quyền đổi trạng thái đơn hàng (liên hệ Quản trị viên).',
              403,
            );
          }
          const id = Number(ordStatusMatch[1]);
          const body = await readJson<{ status?: string }>(request);
          const status = body?.status || '';
          if (!['new', 'in_production', 'completed', 'cancelled'].includes(status)) {
            return errorResponse('Trạng thái đơn hàng không hợp lệ', 400);
          }
          const ordRow = await env.DB.prepare(`SELECT order_code FROM orders WHERE id = ?`)
            .bind(id)
            .first<{ order_code: string }>();
          const ordCode = ordRow?.order_code || `#${id}`;
          await env.DB.prepare(`UPDATE orders SET status = ?, updated_at = ? WHERE id = ?`)
            .bind(status, nowIso(), id)
            .run();
          await logAudit(env.DB, 'order.status', 'order', String(id), { status }, ip, actor.userId);
          await emitSyncEvent(
            env.DB,
            id,
            'order.status',
            `Đơn ${ordCode}: đổi trạng thái -> ${status}`,
            actor.accountId,
          );
          return jsonResponse({ ok: true });
        }

        const ordIdMatch = path.match(/^\/api\/v1\/orders\/(\d+)$/);
        if (ordIdMatch) {
          const id = Number(ordIdMatch[1]);
          if (method === 'GET') {
            const ord = await loadOrderWithItems(env.DB, id);
            if (!ord) return errorResponse('Không tìm thấy đơn hàng', 404);
            return jsonResponse({ ok: true, order: ord });
          }
          if (method === 'PUT') {
            const existing = await env.DB.prepare(`SELECT * FROM orders WHERE id = ?`).bind(id).first<OrderRow>();
            if (!existing) return errorResponse('Không tìm thấy đơn hàng', 404);

            const isOwnNewOrder =
              actor.canCreateOrders &&
              actor.userId !== null &&
              existing.created_by_user_id === actor.userId &&
              existing.status === 'new';
            if (!actor.canManageOrders && !(actor.canCreateOrders && actor.roleCode === 'technician') && !isOwnNewOrder) {
              return errorResponse(
                `Tài khoản đang ở chế độ Chỉ Xem hoặc chưa được cấp quyền sửa đơn. Liên hệ Admin (${SUPER_ADMIN_EMAIL}) để cấp quyền.`,
                403,
              );
            }

            const body = await readJson<OrderPayloadInput>(request);

            const orderCode = (body?.order_code || existing.order_code).trim();
            const customerName = (body?.customer_name || '').trim();
            const projectName = (body?.project_name || '').trim() || customerName;
            if (!orderCode || !customerName) {
              return errorResponse('Thiếu Mã Đơn hàng hoặc Tên Khách hàng', 400);
            }
            const meta = extractOrderMeta(body);
            const norm = normalizeOrderItems(body?.items, meta);
            if (norm.error) return errorResponse(norm.error, 400);

            const dup = await env.DB.prepare(`SELECT id FROM orders WHERE lower(order_code) = lower(?) AND id != ?`)
              .bind(orderCode, id)
              .first<{ id: number }>();
            if (dup) return errorResponse(`Mã Đơn hàng '${orderCode}' đã tồn tại`, 409);

            const nextStatus =
              body?.status && ['new', 'in_production', 'completed', 'cancelled'].includes(body.status)
                ? body.status
                : existing.status;

            const stmts: D1PreparedStatement[] = [
              env.DB.prepare(
                `UPDATE orders
                 SET order_code = ?, project_name = ?, customer_name = ?, customer_phone = ?, customer_address = ?, note = ?,
                     order_date = ?, delivery_date = ?, wall_thickness_note = ?, frame_type_note = ?, drawing_note = ?,
                     prepared_by = ?, production_by = ?, approved_by = ?,
                     frame_thick = ?, tech_gap = ?, floor_gap = ?, hinge_gap = ?, lock_gap = ?,
                     total_amount = ?, status = ?, updated_at = ?
                 WHERE id = ?`,
              ).bind(
                orderCode,
                projectName,
                customerName,
                (body?.customer_phone || '').trim(),
                (body?.customer_address || '').trim(),
                (body?.note || '').trim(),
                meta.order_date,
                meta.delivery_date,
                meta.wall_thickness_note,
                meta.frame_type_note,
                meta.drawing_note,
                meta.prepared_by,
                meta.production_by,
                meta.approved_by,
                meta.frame_thick,
                meta.tech_gap,
                meta.floor_gap,
                meta.hinge_gap,
                meta.lock_gap,
                norm.totalAmount,
                nextStatus,
                nowIso(),
                id,
              ),
              env.DB.prepare(`DELETE FROM order_items WHERE order_id = ?`).bind(id),
              ...prepareInsertOrderItems(env.DB, id, norm.items),
            ];
            await env.DB.batch(stmts);
            const updated = await loadOrderWithItems(env.DB, id);
            await logAudit(
              env.DB,
              'order.update',
              'order',
              String(id),
              { order_code: orderCode, total_amount: norm.totalAmount, item_count: norm.items.length },
              ip,
              actor.userId,
            );
            await emitSyncEvent(
              env.DB,
              id,
              'order.updated',
              `Cập nhật thông tin đơn ${orderCode} (${customerName})`,
              actor.accountId,
            );
            return jsonResponse({ ok: true, order: updated });
          }
          if (method === 'DELETE') {
            if (!actor.canManageOrders) {
              return errorResponse(
                'Tài khoản chưa được cấp quyền xóa đơn hàng (liên hệ Quản trị viên).',
                403,
              );
            }
            const ordRow = await env.DB.prepare(`SELECT order_code FROM orders WHERE id = ?`)
              .bind(id)
              .first<{ order_code: string }>();
            const ordCode = ordRow?.order_code || `#${id}`;
            await env.DB.prepare(`DELETE FROM orders WHERE id = ?`).bind(id).run();
            await logAudit(env.DB, 'order.delete', 'order', String(id), {}, ip, actor.userId);
            await emitSyncEvent(
              env.DB,
              id,
              'order.deleted',
              `Đã xóa đơn ${ordCode}`,
              actor.accountId,
            );
            return jsonResponse({ ok: true });
          }
        }
        return errorResponse('Orders route not found', 404);
      }

      // 5. Admin Routes (Account super_admin / admin.access OR X-Admin-Key)
      if (path.startsWith('/api/v1/admin/')) {
        await ensureWorkflowTables(env.DB);
        await ensureDefaultAdminUser(env.DB);
        const adminActor = await resolveAdminActor(request, env);
        if (!adminActor) {
          return errorResponse(
            'Unauthorized: cần tài khoản Quản trị (super_admin / production_manager) hoặc X-Admin-Key hợp lệ',
            401,
          );
        }

        if (method === 'GET' && path === '/api/v1/admin/me') {
          return jsonResponse({ ok: true, admin: adminActor });
        }

        // Licenses
        if (method === 'GET' && path === '/api/v1/admin/licenses') {
          const licsRes = await env.DB.prepare(`SELECT * FROM licenses ORDER BY id DESC`).all<LicenseRow>();
          const devsRes = await env.DB.prepare(`SELECT * FROM license_devices ORDER BY id DESC`).all<DeviceRow>();
          const devMap = new Map<number, DeviceRow[]>();
          for (const d of devsRes.results ?? []) {
            const arr = devMap.get(d.license_id) ?? [];
            arr.push(d);
            devMap.set(d.license_id, arr);
          }
          const licenses = (licsRes.results ?? []).map((l) => ({
            ...l,
            devices: devMap.get(l.id) ?? [],
          }));
          return jsonResponse({ ok: true, licenses });
        }

        if (method === 'POST' && path === '/api/v1/admin/licenses') {
          const body = await readJson<{
            customer_name?: string;
            customer_phone?: string;
            plan?: string;
            max_devices?: number;
            expires_days?: number | null;
            expires_at?: string | null;
            user_id?: number | null;
            note?: string;
          }>(request);
          const plan = ['trial', 'standard', 'pro', 'enterprise'].includes(body?.plan || '')
            ? String(body?.plan)
            : 'standard';
          const maxDevices = Math.max(1, Math.min(100, Number(body?.max_devices || 1)));
          let expiresAt: string | null = body?.expires_at ?? null;
          if (!expiresAt && body?.expires_days && Number(body.expires_days) > 0) {
            expiresAt = new Date(Date.now() + Number(body.expires_days) * 86_400_000)
              .toISOString()
              .replace(/\.\d{3}Z$/, 'Z');
          }
          const key = generateLicenseKey();
          const ts = nowIso();
          const res = await env.DB.prepare(
            `INSERT INTO licenses (license_key, plan, status, user_id, customer_name, customer_phone, max_devices, expires_at, note, issued_at, updated_at)
             VALUES (?, ?, 'active', ?, ?, ?, ?, ?, ?, ?, ?)`,
          )
            .bind(
              key,
              plan,
              body?.user_id ?? null,
              (body?.customer_name || '').trim(),
              (body?.customer_phone || '').trim(),
              maxDevices,
              expiresAt,
              (body?.note || '').trim(),
              ts,
              ts,
            )
            .run();
          const newId = Number(res.meta.last_row_id);
          const created = await env.DB.prepare(`SELECT * FROM licenses WHERE id = ?`)
            .bind(newId)
            .first<LicenseRow>();
          await logAudit(env.DB, 'license.issue', 'license', String(newId), { key, plan, maxDevices }, ip);
          return jsonResponse({ ok: true, license: created }, 201);
        }

        const licIdMatch = path.match(/^\/api\/v1\/admin\/licenses\/(\d+)$/);
        if (licIdMatch && method === 'PATCH') {
          const id = Number(licIdMatch[1]);
          const existing = await env.DB.prepare(`SELECT * FROM licenses WHERE id = ?`)
            .bind(id)
            .first<LicenseRow>();
          if (!existing) return errorResponse('License not found', 404);

          const body = await readJson<{
            status?: string;
            plan?: string;
            max_devices?: number;
            expires_at?: string | null;
            note?: string;
            customer_name?: string;
            customer_phone?: string;
            user_id?: number | null;
          }>(request);

          const nextStatus =
            body?.status && ['active', 'suspended', 'revoked', 'expired'].includes(body.status)
              ? body.status
              : existing.status;
          const nextPlan =
            body?.plan && ['trial', 'standard', 'pro', 'enterprise'].includes(body.plan)
              ? body.plan
              : existing.plan;
          const nextMax =
            body?.max_devices !== undefined
              ? Math.max(1, Math.min(100, Number(body.max_devices)))
              : existing.max_devices;
          const nextExp = body?.expires_at !== undefined ? body.expires_at : existing.expires_at;
          const nextUser = body?.user_id !== undefined ? body.user_id : existing.user_id;
          const nextCust = body?.customer_name !== undefined ? body.customer_name.trim() : existing.customer_name;
          const nextPhone = body?.customer_phone !== undefined ? body.customer_phone.trim() : existing.customer_phone;
          const nextNote = body?.note !== undefined ? body.note.trim() : existing.note;

          await env.DB.prepare(
            `UPDATE licenses
             SET status = ?, plan = ?, max_devices = ?, expires_at = ?, user_id = ?, customer_name = ?, customer_phone = ?, note = ?, updated_at = ?
             WHERE id = ?`,
          )
            .bind(nextStatus, nextPlan, nextMax, nextExp, nextUser, nextCust, nextPhone, nextNote, nowIso(), id)
            .run();
          await logAudit(env.DB, 'license.update', 'license', String(id), { status: nextStatus, plan: nextPlan, max_devices: nextMax }, ip);
          return jsonResponse({ ok: true });
        }

        if (licIdMatch && method === 'DELETE') {
          const id = Number(licIdMatch[1]);
          await env.DB.prepare(`DELETE FROM licenses WHERE id = ?`).bind(id).run();
          await logAudit(env.DB, 'license.delete', 'license', String(id), {}, ip);
          return jsonResponse({ ok: true });
        }

        const unbindMatch = path.match(/^\/api\/v1\/admin\/licenses\/(\d+)\/devices\/(\d+)$/);
        if (unbindMatch && method === 'DELETE') {
          const licId = Number(unbindMatch[1]);
          const devId = Number(unbindMatch[2]);
          await env.DB.prepare(`DELETE FROM license_devices WHERE id = ? AND license_id = ?`)
            .bind(devId, licId)
            .run();
          await logAudit(env.DB, 'device.unbind', 'license', String(licId), { device_id: devId }, ip);
          return jsonResponse({ ok: true });
        }

        // Roles & Permissions (RBAC)
        if (method === 'GET' && path === '/api/v1/admin/roles') {
          const rolesRes = await env.DB.prepare(`SELECT * FROM roles ORDER BY id`).all<{
            id: number;
            code: string;
            name: string;
            description: string;
          }>();
          const permsRes = await env.DB.prepare(`SELECT * FROM permissions ORDER BY id`).all<{
            id: number;
            code: string;
            description: string;
          }>();
          const rpRes = await env.DB.prepare(
            `SELECT rp.role_id, p.code FROM role_permissions rp
             JOIN permissions p ON p.id = rp.permission_id`,
          ).all<{ role_id: number; code: string }>();

          const rpMap = new Map<number, string[]>();
          for (const row of rpRes.results ?? []) {
            const arr = rpMap.get(row.role_id) ?? [];
            arr.push(row.code);
            rpMap.set(row.role_id, arr);
          }
          const roles = (rolesRes.results ?? []).map((r) => ({
            ...r,
            permissions: rpMap.get(r.id) ?? [],
          }));
          return jsonResponse({ ok: true, roles, permissions: permsRes.results ?? [] });
        }

        const rolePermMatch = path.match(/^\/api\/v1\/admin\/roles\/(\d+)\/permissions$/);
        if (rolePermMatch && method === 'PUT') {
          const roleId = Number(rolePermMatch[1]);
          const targetRole = await env.DB.prepare(`SELECT code FROM roles WHERE id = ?`)
            .bind(roleId)
            .first<{ code: string }>();
          if (!targetRole) return errorResponse('Không tìm thấy vai trò', 404);
          if (!adminActor.isSuperAdmin && targetRole.code === 'super_admin') {
            return errorResponse('Chỉ Super Admin mới được chỉnh sửa quyền của vai trò Super Admin', 403);
          }
          const body = await readJson<{ permissions?: string[] }>(request);
          const wanted = Array.isArray(body?.permissions) ? body.permissions : [];

          const allPerms = await env.DB.prepare(`SELECT id, code FROM permissions`).all<{
            id: number;
            code: string;
          }>();
          const codeToId = new Map((allPerms.results ?? []).map((p) => [p.code, p.id]));

          const stmts: D1PreparedStatement[] = [
            env.DB.prepare(`DELETE FROM role_permissions WHERE role_id = ?`).bind(roleId),
          ];
          for (const code of wanted) {
            const pid = codeToId.get(code);
            if (pid) {
              stmts.push(
                env.DB.prepare(`INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (?, ?)`).bind(
                  roleId,
                  pid,
                ),
              );
            }
          }
          await env.DB.batch(stmts);
          await logAudit(env.DB, 'role.permissions.update', 'role', String(roleId), { permissions: wanted }, ip);
          return jsonResponse({ ok: true });
        }

        // Users
        if (method === 'GET' && path === '/api/v1/admin/users') {
          const usersRes = await env.DB.prepare(
            `SELECT u.id, u.email, u.full_name, u.phone, u.role_id, r.code AS role_code, r.name AS role_name,
                    u.status, COALESCE(u.email_verified, 1) AS email_verified, COALESCE(u.email_verified_at, '') AS email_verified_at,
                    u.created_at, u.updated_at
             FROM users u JOIN roles r ON r.id = u.role_id
             ORDER BY u.id DESC`,
          ).all();
          return jsonResponse({ ok: true, users: usersRes.results ?? [] });
        }

        if (method === 'POST' && path === '/api/v1/admin/users') {
          const body = await readJson<{
            account_id?: string;
            email?: string;
            full_name?: string;
            phone?: string;
            password?: string;
            role_id?: number;
          }>(request);
          const email = (body?.account_id || body?.email || '').trim().toLowerCase();
          const fullName = (body?.full_name || '').trim();
          const password = body?.password || '';
          const roleId = Number(body?.role_id || 4);
          const roleRow = await env.DB.prepare(`SELECT code FROM roles WHERE id = ?`)
            .bind(roleId)
            .first<{ code: string }>();
          if (!roleRow) return errorResponse('Vai trò không tồn tại', 400);
          if (!adminActor.isSuperAdmin && roleRow.code === 'super_admin') {
            return errorResponse('Chỉ Super Admin mới được tạo tài khoản vai trò Super Admin', 403);
          }
          if (email.length < 3 || /\s/.test(email) || !fullName || password.length < 4) {
            return errorResponse('Cần ID/Email (>=3 ký tự, không dấu cách), họ tên và mật khẩu >= 4 ký tự', 400);
          }
          const dup = await env.DB.prepare(`SELECT id FROM users WHERE lower(email) = ?`)
            .bind(email)
            .first<{ id: number }>();
          if (dup) {
            return errorResponse('Tài khoản ID/Email đã tồn tại', 409);
          }

          const passHash = await hashPassword(password);
          const ts = nowIso();
          const res = await env.DB.prepare(
            `INSERT INTO users (email, full_name, phone, password_hash, role_id, status, email_verified, email_verified_at, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, 'active', 1, ?, ?, ?)`,
          )
            .bind(email, fullName, (body?.phone || '').trim(), passHash, roleId, ts, ts, ts)
            .run();
          const newId = Number(res.meta.last_row_id);
          await logAudit(env.DB, 'user.create', 'user', String(newId), { email, roleId }, ip, adminActor.userId);
          return jsonResponse({ ok: true, id: newId }, 201);
        }

        const verifyUserEmailMatch = path.match(/^\/api\/v1\/admin\/users\/(\d+)\/verify-email$/);
        if (verifyUserEmailMatch && method === 'POST') {
          const id = Number(verifyUserEmailMatch[1]);
          const ts = nowIso();
          await env.DB.prepare(
            `UPDATE users SET email_verified = 1, email_verified_at = ?, updated_at = ? WHERE id = ?`,
          )
            .bind(ts, ts, id)
            .run();
          await logAudit(env.DB, 'user.verify_email_admin', 'user', String(id), {}, ip, adminActor.userId);
          return jsonResponse({ ok: true });
        }

        const userIdMatch = path.match(/^\/api\/v1\/admin\/users\/(\d+)$/);
        if (userIdMatch && method === 'PATCH') {
          const id = Number(userIdMatch[1]);
          const existing = await env.DB.prepare(
            `SELECT u.id, u.role_id, u.status, u.password_hash, r.code AS role_code
             FROM users u JOIN roles r ON r.id = u.role_id WHERE u.id = ?`,
          )
            .bind(id)
            .first<{ id: number; role_id: number; status: string; password_hash: string; role_code: string }>();
          if (!existing) return errorResponse('User not found', 404);
          if (!adminActor.isSuperAdmin && existing.role_code === 'super_admin') {
            return errorResponse('Chỉ Super Admin mới được chỉnh sửa tài khoản Super Admin', 403);
          }

          const body = await readJson<{ role_id?: number; status?: string; password?: string }>(request);
          const nextRole = body?.role_id ? Number(body.role_id) : existing.role_id;
          if (body?.role_id && !adminActor.isSuperAdmin) {
            const targetRole = await env.DB.prepare(`SELECT code FROM roles WHERE id = ?`)
              .bind(nextRole)
              .first<{ code: string }>();
            if (targetRole?.code === 'super_admin') {
              return errorResponse('Chỉ Super Admin mới được gán vai trò Super Admin', 403);
            }
          }
          const nextStatus =
            body?.status && ['active', 'suspended', 'disabled'].includes(body.status)
              ? body.status
              : existing.status;
          let nextPassHash = existing.password_hash;
          let passUpdated = false;
          if (body?.password !== undefined && body.password !== '') {
            if (body.password.length < 4) {
              return errorResponse('Mật khẩu mới phải có ít nhất 4 ký tự', 400);
            }
            nextPassHash = await hashPassword(body.password);
            passUpdated = true;
          }

          await env.DB.prepare(`UPDATE users SET role_id = ?, status = ?, password_hash = ?, updated_at = ? WHERE id = ?`)
            .bind(nextRole, nextStatus, nextPassHash, nowIso(), id)
            .run();
          await logAudit(env.DB, 'user.update', 'user', String(id), { role_id: nextRole, status: nextStatus, pass_reset: passUpdated }, ip);
          return jsonResponse({ ok: true });
        }

        if (userIdMatch && method === 'DELETE') {
          const id = Number(userIdMatch[1]);
          const existing = await env.DB.prepare(
            `SELECT u.id, r.code AS role_code FROM users u JOIN roles r ON r.id = u.role_id WHERE u.id = ?`,
          )
            .bind(id)
            .first<{ id: number; role_code: string }>();
          if (!existing) return errorResponse('User not found', 404);
          if (!adminActor.isSuperAdmin && existing.role_code === 'super_admin') {
            return errorResponse('Chỉ Super Admin mới được xóa tài khoản Super Admin', 403);
          }
          await env.DB.prepare(`DELETE FROM users WHERE id = ?`).bind(id).run();
          await logAudit(env.DB, 'user.delete', 'user', String(id), {}, ip, adminActor.userId);
          return jsonResponse({ ok: true });
        }

        // Auto Update Releases
        if (method === 'GET' && path === '/api/v1/admin/releases') {
          const rels = await env.DB.prepare(`SELECT * FROM app_releases ORDER BY id DESC`).all<ReleaseRow>();
          return jsonResponse({ ok: true, releases: rels.results ?? [] });
        }

        if (method === 'POST' && path === '/api/v1/admin/releases') {
          const body = await readJson<{
            version?: string;
            channel?: string;
            exe_r2_key?: string;
            setup_r2_key?: string;
            sha256?: string;
            file_size?: number;
            release_notes?: string;
            is_mandatory?: boolean;
            is_published?: boolean;
          }>(request);

          const version = (body?.version || '').trim();
          const channel = body?.channel === 'beta' ? 'beta' : 'stable';
          const exeKey = (body?.exe_r2_key || '').trim();
          const sha256 = (body?.sha256 || '').trim().toLowerCase();
          if (!version || !exeKey || !sha256) {
            return errorResponse('Thiếu version, exe_r2_key hoặc sha256', 400);
          }

          const ts = nowIso();
          const isPub = body?.is_published === false ? 0 : 1;
          const isMand = body?.is_mandatory ? 1 : 0;

          await env.DB.prepare(
            `INSERT INTO app_releases (version, channel, exe_r2_key, setup_r2_key, sha256, file_size, release_notes, is_mandatory, is_published, published_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(version, channel) DO UPDATE SET
               exe_r2_key = excluded.exe_r2_key,
               setup_r2_key = excluded.setup_r2_key,
               sha256 = excluded.sha256,
               file_size = excluded.file_size,
               release_notes = excluded.release_notes,
               is_mandatory = excluded.is_mandatory,
               is_published = excluded.is_published,
               published_at = excluded.published_at`,
          )
            .bind(
              version,
              channel,
              exeKey,
              (body?.setup_r2_key || '').trim(),
              sha256,
              Number(body?.file_size || 0),
              (body?.release_notes || '').trim(),
              isMand,
              isPub,
              isPub ? ts : null,
            )
            .run();

          await logAudit(env.DB, 'release.upsert', 'release', `${version}:${channel}`, { exeKey, isPub }, ip);
          return jsonResponse({ ok: true, version, channel }, 201);
        }

        const relIdMatch = path.match(/^\/api\/v1\/admin\/releases\/(\d+)$/);
        if (relIdMatch && method === 'PATCH') {
          const id = Number(relIdMatch[1]);
          const existing = await env.DB.prepare(`SELECT * FROM app_releases WHERE id = ?`)
            .bind(id)
            .first<ReleaseRow>();
          if (!existing) return errorResponse('Release not found', 404);

          const body = await readJson<{
            is_published?: boolean;
            is_mandatory?: boolean;
            release_notes?: string;
          }>(request);
          const nextPub = body?.is_published !== undefined ? (body.is_published ? 1 : 0) : existing.is_published;
          const nextMand = body?.is_mandatory !== undefined ? (body.is_mandatory ? 1 : 0) : existing.is_mandatory;
          const nextNotes = body?.release_notes !== undefined ? body.release_notes.trim() : existing.release_notes;

          await env.DB.prepare(
            `UPDATE app_releases SET is_published = ?, is_mandatory = ?, release_notes = ?, published_at = COALESCE(published_at, ?) WHERE id = ?`,
          )
            .bind(nextPub, nextMand, nextNotes, nowIso(), id)
            .run();
          await logAudit(env.DB, 'release.update', 'release', String(id), { is_published: nextPub, is_mandatory: nextMand }, ip);
          return jsonResponse({ ok: true });
        }

        // Audit logs
        if (method === 'GET' && path === '/api/v1/admin/audit') {
          const limit = Math.max(1, Math.min(200, Number(url.searchParams.get('limit') || 50)));
          const logs = await env.DB.prepare(`SELECT * FROM audit_logs ORDER BY id DESC LIMIT ?`)
            .bind(limit)
            .all();
          return jsonResponse({ ok: true, logs: logs.results ?? [] });
        }

        return errorResponse('Admin route not found', 404);
      }

      return errorResponse('Route not found', 404);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      return errorResponse(msg, 500);
    }
  },
};
