import fs from 'node:fs';
import assert from 'node:assert/strict';
import { repository, version } from './lib/release.mjs';

const update = fs.readFileSync('src/update/mod.rs', 'utf8');
assert(update.includes(`const BASE: &str = "https://github.com/${repository}/releases";`), 'Updater must remain on the VN channel');
assert(update.includes('include_str!("../../update-key-vn.pub")'), 'Updater must trust the VN key');
assert.match(fs.readFileSync('update-key-vn.pub', 'utf8').trim(), /^[a-f0-9]{64}$/);
assert.notEqual(fs.readFileSync('update-key-vn.pub', 'utf8').trim(), fs.readFileSync('update-key.pub', 'utf8').trim(), 'VN must not reuse the upstream signing key');
version(/^version = "([^"]+)"/m.exec(fs.readFileSync('Cargo.toml', 'utf8'))[1]);
const common = fs.readFileSync('common/src/lib.rs', 'utf8');
assert(common.includes('saved.map(Lang::parse).unwrap_or(Lang::Vi)'), 'Fresh installs must default to Vietnamese');
assert(common.includes('Lang::Vi => "Tiếng Việt"'));
console.log('VN update channel, key, version and default language: OK');
