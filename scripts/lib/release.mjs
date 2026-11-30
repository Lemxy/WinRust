import { createHash, createPrivateKey, createPublicKey, sign, verify } from 'node:crypto';

export const repository = 'iamtayky/WinRust-VN';
export function version(text) {
  if (!/^v?\d+\.\d+\.\d+$/.test(text)) throw Error(`Invalid numeric version: ${text}`);
  return text.replace(/^v/, '').split('.').map(Number);
}
export function compare(a, b) {
  const av = version(a), bv = version(b);
  for (let i = 0; i < 3; i++) if (av[i] !== bv[i]) return Math.sign(av[i] - bv[i]);
  return 0;
}
export function nextVersion(...versions) {
  const highest = versions.filter(Boolean).sort(compare).at(-1) ?? '0.0.0';
  const v = version(highest); v[2]++;
  return v.join('.');
}
export function privateKey(hex) {
  if (!/^[0-9a-f]{64}$/i.test(hex ?? '')) throw Error('Signing secret must contain a 32-byte seed as 64 hex characters');
  return createPrivateKey({ key: Buffer.concat([Buffer.from('302e020100300506032b657004220420', 'hex'), Buffer.from(hex, 'hex')]), format: 'der', type: 'pkcs8' });
}
export function publicHex(key) {
  return createPublicKey(key).export({ format: 'der', type: 'spki' }).subarray(-32).toString('hex');
}
export function manifest(tag, bytes) {
  version(tag);
  if (!tag.startsWith('v')) throw Error('Release tag must start with v');
  return Buffer.from(`winrust-manifest 1\nversion ${tag}\n${createHash('sha256').update(bytes).digest('hex')} WinRust.exe\n`, 'utf8');
}
export function signedManifest(tag, bytes, seed, expectedPublic) {
  const key = privateKey(seed);
  if (publicHex(key) !== expectedPublic.trim().toLowerCase()) throw Error('Signing secret does not match update-key-vn.pub; refusing release');
  const data = manifest(tag, bytes), signature = sign(null, data, key);
  if (!verify(null, data, createPublicKey(key), signature)) throw Error('Signature verification failed');
  return { data, signature: signature.toString('hex') + '\n' };
}
