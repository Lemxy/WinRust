import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

export function git(args, cwd = '.') {
  return execFileSync('git', args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
}
export function isAncestor(ancestor, descendant = 'HEAD', cwd = '.') {
  const r = spawnSync('git', ['merge-base', '--is-ancestor', ancestor, descendant], { cwd });
  if (r.status !== 0 && r.status !== 1) throw Error('Cannot determine Git ancestry');
  return r.status === 0;
}
export function mergeUpstream(ref, cwd = '.') {
  if (git(['status', '--porcelain'], cwd)) throw Error('Sync requires a clean checkout');
  const r = spawnSync('git', ['merge', '--no-edit', ref], { cwd, encoding: 'utf8' });
  if (r.status === 0) return [];
  const conflicts = git(['diff', '--name-only', '--diff-filter=U'], cwd).split('\n').filter(Boolean);
  const mergeHead = git(['rev-parse', '--git-path', 'MERGE_HEAD'], cwd);
  if (fs.existsSync(path.resolve(cwd, mergeHead))) git(['merge', '--abort'], cwd);
  if (!conflicts.length) throw Error(`Git merge failed: ${r.stderr || r.stdout}`);
  return conflicts;
}
