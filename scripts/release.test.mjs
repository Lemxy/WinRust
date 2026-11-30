import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createPublicKey, verify } from 'node:crypto';
import { compare, nextVersion, privateKey, publicHex, signedManifest } from './lib/release.mjs';

test('release versions are numeric and strictly increase across upstream and VN releases', () => {
  assert.equal(nextVersion('0.7.1', 'v0.7.3'), '0.7.4');
  assert.equal(nextVersion('0.8.0', '0.7.99'), '0.8.1');
  assert.equal(compare('v0.7.10', '0.7.9'), 1);
  assert.throws(() => nextVersion('0.7.1-vn'));
});
test('signed manifest matches Rust updater format and detects tampering', () => {
  const seed = '07'.repeat(32), key = privateKey(seed);
  const { data, signature } = signedManifest('v0.7.2', Buffer.from('installer'), seed, publicHex(key));
  assert.match(data.toString(), /^winrust-manifest 1\nversion v0\.7\.2\n[0-9a-f]{64} WinRust.exe\n$/);
  assert(verify(null, data, createPublicKey(key), Buffer.from(signature.trim(), 'hex')));
  assert(!verify(null, Buffer.concat([data, Buffer.from('x')]), createPublicKey(key), Buffer.from(signature.trim(), 'hex')));
  assert.throws(() => signedManifest('v0.7.2', Buffer.from('x'), seed, '00'.repeat(32)), /does not match/);
  assert.throws(() => privateKey('invalid'));
});
