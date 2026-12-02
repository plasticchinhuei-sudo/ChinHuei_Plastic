import {
  buildPushPayload,
  type PushMessage,
  type PushSubscription,
  type VapidKeys,
} from '@block65/webcrypto-web-push';

export interface Env {
  DB: D1Database;
  VAPID_PUBLIC_KEY: string;
  VAPID_PRIVATE_KEY: string;
  VAPID_SUBJECT: string;
  API_SECRET: string;
}

interface SubscriptionRow {
  id: number;
  user_id: string;
  device_label: string;
  endpoint: string;
  p256dh: string;
  auth: string;
}

interface SubscribeBody {
  userId?: unknown;
  deviceLabel?: unknown;
  endpoint?: unknown;
  keys?: { p256dh?: unknown; auth?: unknown };
  subscription?: {
    endpoint?: unknown;
    keys?: { p256dh?: unknown; auth?: unknown };
  };
}

interface PushRequestBody {
  userId?: unknown;
  title?: unknown;
  body?: unknown;
  url?: unknown;
  badge?: unknown;
  ttl?: unknown;
}

interface TestSelfBody {
  endpoint?: unknown;
  title?: unknown;
  body?: unknown;
  delaySec?: unknown;
}

const DEFAULT_TTL = 86400;

function corsHeaders(): Record<string, string> {
  return {
    'Access-Control-Allow-Origin': '*',
    'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
    'Access-Control-Allow-Headers': 'Content-Type, Authorization, X-Api-Key',
  };
}

function jsonResponse(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      'Content-Type': 'application/json; charset=utf-8',
      'Cache-Control': 'no-store',
      ...corsHeaders(),
    },
  });
}

function normalizeString(value: unknown, fallback = ''): string {
  return typeof value === 'string' ? value.trim() : fallback;
}

function timingSafeEqual(a: string, b: string): boolean {
  const enc = new TextEncoder();
  const bufA = enc.encode(a);
  const bufB = enc.encode(b);
  if (bufA.length !== bufB.length) return false;
  let diff = 0;
  for (let i = 0; i < bufA.length; i++) {
    diff |= bufA[i] ^ bufB[i];
  }
  return diff === 0;
}

function extractApiSecret(request: Request): string {
  const authHeader = request.headers.get('Authorization') || '';
  if (authHeader.toLowerCase().startsWith('bearer ')) {
    return authHeader.slice(7).trim();
  }
  return (request.headers.get('X-Api-Key') || '').trim();
}

function getVapidKeys(env: Env): VapidKeys | null {
  const publicKey = normalizeString(env.VAPID_PUBLIC_KEY);
  const privateKey = normalizeString(env.VAPID_PRIVATE_KEY);
  const subject = normalizeString(env.VAPID_SUBJECT, 'mailto:admin@example.com');
  if (!publicKey || !privateKey) return null;
  return { subject, publicKey, privateKey };
}

function resolveTtl(rawTtl: unknown): number {
  if (typeof rawTtl === 'number' && Number.isFinite(rawTtl) && rawTtl >= 0) {
    return Math.floor(rawTtl);
  }
  return DEFAULT_TTL;
}

async function sendSinglePush(
  row: Pick<SubscriptionRow, 'endpoint' | 'p256dh' | 'auth'>,
  payloadObj: Record<string, unknown>,
  ttl: number,
  vapid: VapidKeys,
  db: D1Database
): Promise<{ ok: boolean; status: number; removed: boolean; error?: string }> {
  const subscription: PushSubscription = {
    endpoint: row.endpoint,
    expirationTime: null,
    keys: {
      p256dh: row.p256dh,
      auth: row.auth,
    },
  };

  const message: PushMessage = {
    data: JSON.stringify(payloadObj),
    options: {
      ttl,
      urgency: 'high',
    },
  };

  const built = await buildPushPayload(message, subscription, vapid);
  const headers = new Headers(built.headers as unknown as Record<string, string>);
  headers.set('TTL', String(ttl));

  const res = await fetch(subscription.endpoint, {
    method: built.method,
    headers,
    body: built.body as unknown as BodyInit,
  });

  if (res.status === 404 || res.status === 410) {
    await db
      .prepare('DELETE FROM push_subscriptions WHERE endpoint = ?')
      .bind(row.endpoint)
      .run();
    return {
      ok: false,
      status: res.status,
      removed: true,
      error: `Subscription expired (${res.status}) and removed`,
    };
  }

  if (!res.ok) {
    const errText = await res.text().catch(() => '');
    return {
      ok: false,
      status: res.status,
      removed: false,
      error: errText || `Push service HTTP ${res.status}`,
    };
  }

  return { ok: true, status: res.status, removed: false };
}

async function parseJsonBody<T>(request: Request): Promise<T | null> {
  try {
    return (await request.json()) as T;
  } catch {
    return null;
  }
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    if (request.method === 'OPTIONS' && url.pathname.startsWith('/api/')) {
      return new Response(null, { status: 204, headers: corsHeaders() });
    }

    if (request.method === 'GET' && url.pathname === '/api/health') {
      return jsonResponse({
        ok: true,
        service: 'mn-door-pwa-push',
        time: new Date().toISOString(),
      });
    }

    if (request.method === 'GET' && url.pathname === '/api/vapid-key') {
      const publicKey = normalizeString(env.VAPID_PUBLIC_KEY);
      if (!publicKey) {
        return jsonResponse(
          { ok: false, error: 'VAPID_PUBLIC_KEY is not configured' },
          500
        );
      }
      return jsonResponse({ ok: true, publicKey });
    }

    if (request.method === 'POST' && url.pathname === '/api/subscribe') {
      const body = await parseJsonBody<SubscribeBody>(request);
      if (!body) {
        return jsonResponse({ ok: false, error: 'Invalid JSON body' }, 400);
      }

      const sub = body.subscription ?? body;
      const endpoint = normalizeString(sub.endpoint);
      const p256dh = normalizeString(sub.keys?.p256dh);
      const auth = normalizeString(sub.keys?.auth);
      const userId = normalizeString(body.userId, 'default') || 'default';
      const deviceLabel = normalizeString(body.deviceLabel);

      if (!endpoint.startsWith('https://') || !p256dh || !auth) {
        return jsonResponse(
          { ok: false, error: 'Valid https endpoint and keys (p256dh, auth) are required' },
          400
        );
      }

      await env.DB.prepare(
        `INSERT INTO push_subscriptions (user_id, device_label, endpoint, p256dh, auth, updated_at)
         VALUES (?, ?, ?, ?, ?, datetime('now'))
         ON CONFLICT(endpoint) DO UPDATE SET
           user_id = excluded.user_id,
           device_label = excluded.device_label,
           p256dh = excluded.p256dh,
           auth = excluded.auth,
           updated_at = datetime('now')`
      )
        .bind(userId, deviceLabel, endpoint, p256dh, auth)
        .run();

      return jsonResponse({ ok: true, userId });
    }

    if (request.method === 'POST' && url.pathname === '/api/unsubscribe') {
      const body = await parseJsonBody<{ endpoint?: unknown }>(request);
      const endpoint = normalizeString(body?.endpoint);
      if (!endpoint) {
        return jsonResponse({ ok: false, error: 'endpoint is required' }, 400);
      }

      await env.DB.prepare('DELETE FROM push_subscriptions WHERE endpoint = ?')
        .bind(endpoint)
        .run();

      return jsonResponse({ ok: true });
    }

    if (request.method === 'POST' && url.pathname === '/api/push') {
      const configuredSecret = normalizeString(env.API_SECRET);
      if (!configuredSecret) {
        return jsonResponse({ ok: false, error: 'API_SECRET is not configured' }, 500);
      }
      const providedSecret = extractApiSecret(request);
      if (!providedSecret || !timingSafeEqual(providedSecret, configuredSecret)) {
        return jsonResponse({ ok: false, error: 'Unauthorized' }, 401);
      }

      const vapid = getVapidKeys(env);
      if (!vapid) {
        return jsonResponse({ ok: false, error: 'VAPID keys are not configured' }, 500);
      }

      const body = await parseJsonBody<PushRequestBody>(request);
      if (!body) {
        return jsonResponse({ ok: false, error: 'Invalid JSON body' }, 400);
      }

      const title = normalizeString(body.title);
      const msgBody = normalizeString(body.body);
      if (!title || !msgBody) {
        return jsonResponse({ ok: false, error: 'title and body are required' }, 400);
      }

      const targetUserId = normalizeString(body.userId);
      const targetUrl = normalizeString(body.url, '/');
      const ttl = resolveTtl(body.ttl);
      const payloadObj: Record<string, unknown> = {
        title,
        body: msgBody,
        url: targetUrl,
      };
      if (typeof body.badge === 'number' && Number.isFinite(body.badge) && body.badge >= 0) {
        payloadObj.badge = Math.floor(body.badge);
      }

      const query = targetUserId
        ? env.DB.prepare(
            'SELECT id, user_id, device_label, endpoint, p256dh, auth FROM push_subscriptions WHERE user_id = ?'
          ).bind(targetUserId)
        : env.DB.prepare(
            'SELECT id, user_id, device_label, endpoint, p256dh, auth FROM push_subscriptions'
          );

      const { results } = await query.all<SubscriptionRow>();
      const rows = results ?? [];

      let sent = 0;
      let failed = 0;
      let removed = 0;
      const errors: Array<{ endpointPrefix: string; status: number; error: string }> = [];

      for (const row of rows) {
        try {
          const outcome = await sendSinglePush(row, payloadObj, ttl, vapid, env.DB);
          if (outcome.ok) {
            sent += 1;
          } else {
            failed += 1;
            if (outcome.removed) removed += 1;
            errors.push({
              endpointPrefix: row.endpoint.slice(0, 48),
              status: outcome.status,
              error: outcome.error || 'Unknown error',
            });
          }
        } catch (err) {
          failed += 1;
          errors.push({
            endpointPrefix: row.endpoint.slice(0, 48),
            status: 500,
            error: err instanceof Error ? err.message : String(err),
          });
        }
      }

      return jsonResponse({
        ok: true,
        total: rows.length,
        sent,
        failed,
        removed,
        errors,
      });
    }

    if (request.method === 'POST' && url.pathname === '/api/test-self') {
      const vapid = getVapidKeys(env);
      if (!vapid) {
        return jsonResponse({ ok: false, error: 'VAPID keys are not configured' }, 500);
      }

      const body = await parseJsonBody<TestSelfBody>(request);
      const endpoint = normalizeString(body?.endpoint);
      if (!endpoint) {
        return jsonResponse({ ok: false, error: 'endpoint is required' }, 400);
      }

      const row = await env.DB.prepare(
        'SELECT id, user_id, device_label, endpoint, p256dh, auth FROM push_subscriptions WHERE endpoint = ?'
      )
        .bind(endpoint)
        .first<SubscriptionRow>();

      if (!row) {
        return jsonResponse(
          { ok: false, error: 'Subscription not found. Please subscribe first.' },
          404
        );
      }

      const rawDelay = typeof body?.delaySec === 'number' && Number.isFinite(body.delaySec)
        ? body.delaySec
        : 0;
      const delaySec = Math.min(Math.max(Math.floor(rawDelay), 0), 10);
      if (delaySec > 0) {
        await new Promise((resolve) => setTimeout(resolve, delaySec * 1000));
      }

      const title = normalizeString(body?.title, 'MN Door - Thong bao thu nghiem');
      const msgBody = normalizeString(
        body?.body,
        `Push hoat dong binh thuong (${new Date().toLocaleTimeString('vi-VN')})`
      );

      const outcome = await sendSinglePush(
        row,
        { title, body: msgBody, url: '/', badge: 1 },
        DEFAULT_TTL,
        vapid,
        env.DB
      );

      if (!outcome.ok) {
        return jsonResponse(
          {
            ok: false,
            status: outcome.status,
            removed: outcome.removed,
            error: outcome.error,
          },
          outcome.status >= 400 ? outcome.status : 502
        );
      }

      return jsonResponse({ ok: true, status: outcome.status });
    }

    return jsonResponse({ ok: false, error: 'Not found' }, 404);
  },
};
