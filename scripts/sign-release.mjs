import fs from 'node:fs';
import path from 'node:path';
import { signedManifest } from './lib/release.mjs';

const dir = path.resolve(process.argv[2] ?? 'release');
const toml = fs.readFileSync('Cargo.toml', 'utf8');
const tag = 'v' + /^version = "([^"]+)"/m.exec(toml)[1];
const bytes = fs.readFileSync(path.join(dir, 'WinRust.exe'));
const { data, signature } = signedManifest(tag, bytes, process.env.WINRUST_SIGNING_KEY_HEX?.trim(), fs.readFileSync('update-key-vn.pub', 'utf8'));
fs.writeFileSync(path.join(dir, 'manifest.txt'), data);
fs.writeFileSync(path.join(dir, 'manifest.sig'), signature);
console.log(`Signed ${tag}; verified Ed25519 signature and public key.`);
