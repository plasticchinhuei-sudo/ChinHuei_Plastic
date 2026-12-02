import assert from 'node:assert/strict';
import { generateKeyPairSync, randomBytes } from 'node:crypto';
import { buildPushPayload } from '@block65/webcrypto-web-push';
import { generateVapidKeys } from './gen-vapid.mjs';

const vapid = {
  subject: 'mailto:admin@example.com',
  ...generateVapidKeys(),
};

const clientEc = generateKeyPairSync('ec', { namedCurve: 'P-256' });
const clientJwk = clientEc.publicKey.export({ format: 'jwk' });
const clientPub = Buffer.concat([
  Buffer.from([0x04]),
  Buffer.from(clientJwk.x, 'base64url'),
  Buffer.from(clientJwk.y, 'base64url'),
]);

const subscription = {
  endpoint: 'https://web.push.apple.com/mock-endpoint-check',
  expirationTime: null,
  keys: {
    p256dh: clientPub.toString('base64url'),
    auth: randomBytes(16).toString('base64url'),
  },
};

const message = {
  data: JSON.stringify({
    title: 'Self Check',
    body: 'Kiem tra ma hoa AES-128-GCM va chu ky VAPID',
    url: '/',
  }),
  options: {
    ttl: 86400,
    urgency: 'high',
  },
};

const built = await buildPushPayload(message, subscription, vapid);
const headers = Object.fromEntries(
  Object.entries(built.headers).map(([k, v]) => [k.toLowerCase(), String(v)])
);

assert.ok(
  headers.authorization?.startsWith('WebPush ') || headers.authorization?.startsWith('vapid '),
  'Missing WebPush/vapid authorization header'
);
assert.ok(
  headers['content-encoding'] === 'aesgcm' || headers['content-encoding'] === 'aes128gcm',
  'Expected aesgcm or aes128gcm content-encoding'
);
assert.equal(headers.ttl, '86400', 'Expected ttl header 86400');
assert.ok(built.body && built.body.byteLength > 0, 'Expected non-empty encrypted payload body');

console.log(
  `PASS: buildPushPayload verified (encoding=${headers['content-encoding']}, ttl=${headers.ttl}, bytes=${built.body.byteLength})`
);
