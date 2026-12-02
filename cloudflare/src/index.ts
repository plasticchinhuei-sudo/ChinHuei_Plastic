import { ADMIN_HTML } from './admin_ui';

export interface Env {
  DB: D1Database;
  UPDATES_BUCKET: R2Bucket;
  APP_NAME: string;
  BRAND_OWNER: string;
  ADMIN_API_KEY: string;
  LICENSE_SIGNING_SECRET: string;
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
  'Access-Control-Allow-Headers': 'Content-Type, X-Admin-Key',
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
      // 1. Admin Web Portal
      if (method === 'GET' && (path === '/' || path === '/admin')) {
        return new Response(ADMIN_HTML, {
          status: 200,
          headers: { 'Content-Type': 'text/html; charset=utf-8' },
        });
      }

      // 2. Health check
      if (method === 'GET' && path === '/api/v1/health') {
        await env.DB.prepare('SELECT 1 AS ok').first();
        await env.UPDATES_BUCKET.list({ limit: 1 });
        return jsonResponse({
          ok: true,
          app: env.APP_NAME,
          brand: env.BRAND_OWNER,
          db: 'ok',
          r2: 'ok',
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
          return errorResponse('Artifact missing in R2 storage', 404);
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

      // 5. Admin Routes (require X-Admin-Key)
      if (path.startsWith('/api/v1/admin/')) {
        if (!(await verifyAdmin(request, env))) {
          return errorResponse('Unauthorized: sai hoặc thiếu X-Admin-Key', 401);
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
            `SELECT u.id, u.email, u.full_name, u.phone, u.role_id, r.code AS role_code, r.name AS role_name, u.status, u.created_at, u.updated_at
             FROM users u JOIN roles r ON r.id = u.role_id
             ORDER BY u.id DESC`,
          ).all();
          return jsonResponse({ ok: true, users: usersRes.results ?? [] });
        }

        if (method === 'POST' && path === '/api/v1/admin/users') {
          const body = await readJson<{
            email?: string;
            full_name?: string;
            phone?: string;
            password?: string;
            role_id?: number;
          }>(request);
          const email = (body?.email || '').trim().toLowerCase();
          const fullName = (body?.full_name || '').trim();
          const password = body?.password || '';
          const roleId = Number(body?.role_id || 3);
          if (!email || !fullName || password.length < 6) {
            return errorResponse('Cần email, họ tên và mật khẩu >= 6 ký tự', 400);
          }

          const passHash = await hashPassword(password);
          const ts = nowIso();
          const res = await env.DB.prepare(
            `INSERT INTO users (email, full_name, phone, password_hash, role_id, status, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, 'active', ?, ?)`,
          )
            .bind(email, fullName, (body?.phone || '').trim(), passHash, roleId, ts, ts)
            .run();
          const newId = Number(res.meta.last_row_id);
          await logAudit(env.DB, 'user.create', 'user', String(newId), { email, roleId }, ip);
          return jsonResponse({ ok: true, id: newId }, 201);
        }

        const userIdMatch = path.match(/^\/api\/v1\/admin\/users\/(\d+)$/);
        if (userIdMatch && method === 'PATCH') {
          const id = Number(userIdMatch[1]);
          const existing = await env.DB.prepare(`SELECT id, role_id, status FROM users WHERE id = ?`)
            .bind(id)
            .first<{ id: number; role_id: number; status: string }>();
          if (!existing) return errorResponse('User not found', 404);

          const body = await readJson<{ role_id?: number; status?: string }>(request);
          const nextRole = body?.role_id ? Number(body.role_id) : existing.role_id;
          const nextStatus =
            body?.status && ['active', 'suspended', 'disabled'].includes(body.status)
              ? body.status
              : existing.status;

          await env.DB.prepare(`UPDATE users SET role_id = ?, status = ?, updated_at = ? WHERE id = ?`)
            .bind(nextRole, nextStatus, nowIso(), id)
            .run();
          await logAudit(env.DB, 'user.update', 'user', String(id), { role_id: nextRole, status: nextStatus }, ip);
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
