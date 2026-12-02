import { generateKeyPairSync } from 'node:crypto';

function toBase64Url(buf) {
  return buf
    .toString('base64')
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/g, '');
}

export function generateVapidKeys() {
  const { publicKey, privateKey } = generateKeyPairSync('ec', {
    namedCurve: 'P-256',
  });

  const pubJwk = publicKey.export({ format: 'jwk' });
  const privJwk = privateKey.export({ format: 'jwk' });

  const x = Buffer.from(pubJwk.x, 'base64url');
  const y = Buffer.from(pubJwk.y, 'base64url');
  const d = Buffer.from(privJwk.d, 'base64url');

  // Uncompressed P-256 point: 0x04 || X (32B) || Y (32B) = 65 bytes
  const rawPublic = Buffer.concat([Buffer.from([0x04]), x, y]);

  return {
    publicKey: toBase64Url(rawPublic),
    privateKey: toBase64Url(d),
  };
}

if (process.argv[1] && import.meta.url === `file:///${process.argv[1].replace(/\\/g, '/')}`) {
  const keys = generateVapidKeys();
  console.log('=== VAPID KEYS (ECDSA P-256) ===');
  console.log(`VAPID_PUBLIC_KEY=${keys.publicKey}`);
  console.log(`VAPID_PRIVATE_KEY=${keys.privateKey}`);
  console.log('');
  console.log('Lenh nap Secret len Cloudflare Worker:');
  console.log('  npx wrangler secret put VAPID_PUBLIC_KEY');
  console.log('  npx wrangler secret put VAPID_PRIVATE_KEY');
  console.log('  npx wrangler secret put API_SECRET');
}
