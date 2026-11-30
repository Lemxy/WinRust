import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { git, isAncestor, mergeUpstream } from './lib/maintenance.mjs';
import { nextVersion, repository } from './lib/release.mjs';

if (process.env.GITHUB_REPOSITORY !== repository) throw Error('Sync is restricted to the VN fork');
const gh = (...args) => execFileSync('gh', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] }).trim();
const output = (k, v) => fs.appendFileSync(process.env.GITHUB_OUTPUT, `${k}=${v}\n`);
git(['config', 'user.name', 'github-actions[bot]']);
git(['config', 'user.email', '41898282+github-actions[bot]@users.noreply.github.com']);
const base = git(['rev-parse', 'HEAD']);
git(['fetch', 'https://github.com/Lemxy/WinRust.git', 'main']);
const upstream = git(['rev-parse', 'FETCH_HEAD']);
if (isAncestor(upstream, base)) { output('changed', 'false'); console.log('No new upstream commits.'); process.exit(0); }
const branch = `sync/upstream-${upstream.slice(0, 12)}`;
const existingRef = git(['ls-remote', '--heads', 'origin', branch]);
if (existingRef) {
  git(['fetch', 'origin', branch]);
  git(['checkout', '-b', branch, 'FETCH_HEAD']);
} else git(['checkout', '-b', branch]);
let conflicts = mergeUpstream(base);
if (!conflicts.length) conflicts = mergeUpstream(upstream);
const marker = '.github/upstream-sync.json';
if (!conflicts.length) {
  const current = /^version = "([^"]+)"/m.exec(fs.readFileSync('Cargo.toml', 'utf8'))[1];
  const releases = JSON.parse(gh('api', `repos/${repository}/releases?per_page=100`));
  const latest = releases.filter(r => !r.draft && !r.prerelease).map(r => r.tag_name);
  // An existing candidate that failed CI keeps its version until upstream advances.
  const prior = fs.existsSync(marker) ? JSON.parse(fs.readFileSync(marker, 'utf8')) : {};
  if (prior.upstream !== upstream || prior.status !== 'merged') {
    const next = nextVersion(current, ...latest);
    fs.writeFileSync('Cargo.toml', fs.readFileSync('Cargo.toml', 'utf8').replace(/^(version = ")[^"]+"/m, `$1${next}"`));
    fs.writeFileSync('Cargo.lock', fs.readFileSync('Cargo.lock', 'utf8').replace(/(\[\[package\]\]\r?\nname = "plugin-launcher"\r?\nversion = ")[^"]+"/, `$1${next}"`));
  }
}
fs.writeFileSync(marker, JSON.stringify({ upstream, status: conflicts.length ? 'conflicts' : 'merged', conflicts }, null, 2) + '\n');
git(['add', '--all']);
if (git(['diff', '--cached', '--name-only'])) git(['commit', '-m', `Sync upstream ${upstream.slice(0, 12)} for VN`]);
git(['push', 'origin', `HEAD:refs/heads/${branch}`]);
const body = conflicts.length
  ? `Upstream ${upstream} could not be merged automatically. VN code is preserved. Resolve the merge conflicts in this branch and rerun the sync workflow.\n\n${conflicts.map(f => '- ' + f).join('\n')}\n\nNo release will be published until the upstream commit is merged and every check passes.`
  : `Integrates upstream ${upstream}. The sync workflow directly runs the Windows build, tests, Vietnamese coverage and VN update checks, then merges this exact revision and publishes a signed VN release if all checks pass.`;
const bodyFile = path.join(os.tmpdir(), `winrust-sync-${process.pid}.md`);
fs.writeFileSync(bodyFile, body);
let prs = JSON.parse(gh('pr', 'list', '--repo', repository, '--head', branch, '--state', 'open', '--json', 'number'));
if (!prs.length) {
  gh('pr', 'create', '--repo', repository, '--base', 'main', '--head', branch, '--title', `Sync upstream ${upstream.slice(0, 12)} for VN`, '--body-file', bodyFile);
  prs = JSON.parse(gh('pr', 'list', '--repo', repository, '--head', branch, '--state', 'open', '--json', 'number'));
}
fs.unlinkSync(bodyFile);
if (!prs.length) throw Error('Cannot find the sync pull request');
output('base', base); output('head', git(['rev-parse', 'HEAD'])); output('pr', prs[0].number);
output('changed', conflicts.length ? 'false' : 'true');
if (conflicts.length) throw Error(`PR #${prs[0].number} requires conflict resolution: ${conflicts.join(', ')}`);
