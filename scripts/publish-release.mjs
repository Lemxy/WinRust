import fs from 'node:fs';
import { execFileSync } from 'node:child_process';
import { repository, compare } from './lib/release.mjs';

function gh(...args) { return execFileSync('gh', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] }).trim(); }
if (process.env.GITHUB_REPOSITORY !== repository) throw Error('Publishing is restricted to the VN repository');
const sha = execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
const v = /^version = "([^"]+)"/m.exec(fs.readFileSync('Cargo.toml', 'utf8'))[1], tag = 'v' + v;
const releases = JSON.parse(gh('api', `repos/${repository}/releases?per_page=100`));
for (const r of releases.filter(r => !r.draft && !r.prerelease)) {
  if (compare(r.tag_name, tag) >= 0) throw Error(`Release ${tag} must be newer than ${r.tag_name}`);
}
const existing = releases.find(r => r.tag_name === tag);
if (existing) throw Error(`Draft ${tag} already exists: inspect it before retrying`);
const notes = process.env.RELEASE_NOTES?.trim() || `Bản WinRust-VN ${tag}.\n\nTích hợp thay đổi upstream đã kiểm tra, giữ giao diện tiếng Việt và kênh cập nhật VN.\n\nMã nguồn: ${sha}`;
fs.writeFileSync('release/notes.md', notes + '\n');
// Assets are attached to an invisible draft first. A partial upload never becomes the latest update.
gh('release', 'create', tag, 'release/WinRust.exe', 'release/manifest.txt', 'release/manifest.sig',
  '--repo', repository, '--target', sha, '--title', `WinRust-VN ${tag}`, '--notes-file', 'release/notes.md', '--draft');
gh('release', 'edit', tag, '--repo', repository, '--draft=false', '--latest');
console.log(`Published ${repository} ${tag} from ${sha}`);
