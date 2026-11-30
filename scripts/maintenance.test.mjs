import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { git, isAncestor, mergeUpstream } from './lib/maintenance.mjs';

function fixture(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'winrust-sync-test-'));
  t.after(() => { if (!path.basename(dir).startsWith('winrust-sync-test-')) throw Error('Unsafe cleanup'); fs.rmSync(dir, { recursive: true, force: true }); });
  git(['init', '-b', 'main'], dir);
  git(['config', 'user.name', 'Test'], dir); git(['config', 'user.email', 'test@example.invalid'], dir);
  const commit = (name, value) => { fs.writeFileSync(path.join(dir, name), value); git(['add', '.'], dir); git(['commit', '-m', value], dir); };
  commit('shared.txt', 'base');
  git(['branch', 'upstream'], dir);
  return { dir, commit };
}
test('clean upstream merges preserve VN changes and ancestry', t => {
  const { dir, commit } = fixture(t);
  commit('vi.txt', 'tiếng Việt'); git(['checkout', 'upstream'], dir);
  commit('feature.txt', 'new feature'); git(['checkout', 'main'], dir);
  assert(!isAncestor('upstream', 'HEAD', dir));
  assert.deepEqual(mergeUpstream('upstream', dir), []);
  assert(isAncestor('upstream', 'HEAD', dir));
  assert.equal(fs.readFileSync(path.join(dir, 'vi.txt'), 'utf8'), 'tiếng Việt');
});
test('conflicts abort cleanly without discarding VN files', t => {
  const { dir, commit } = fixture(t);
  commit('shared.txt', 'VN'); const before = git(['rev-parse', 'HEAD'], dir);
  git(['checkout', 'upstream'], dir); commit('shared.txt', 'upstream'); git(['checkout', 'main'], dir);
  assert.deepEqual(mergeUpstream('upstream', dir), ['shared.txt']);
  assert.equal(git(['rev-parse', 'HEAD'], dir), before);
  assert.equal(git(['status', '--porcelain'], dir), '');
  assert.equal(fs.readFileSync(path.join(dir, 'shared.txt'), 'utf8'), 'VN');
});
test('sync refuses a dirty checkout', t => {
  const { dir } = fixture(t); fs.writeFileSync(path.join(dir, 'shared.txt'), 'unsaved');
  assert.throws(() => mergeUpstream('upstream', dir), /clean checkout/);
});
