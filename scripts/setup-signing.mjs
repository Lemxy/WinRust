import fs from 'node:fs';
import path from 'node:path';
import { randomBytes } from 'node:crypto';
import { privateKey, publicHex } from './lib/release.mjs';

const keyPath = path.resolve(process.argv[2] ?? '.tools/secrets/update-signing.key');
const publicPath = path.resolve('update-key-vn.pub');
if (fs.existsSync(keyPath)) throw Error('Private key already exists; back it up and do not replace the key installed copies trust');
if (fs.existsSync(publicPath)) throw Error('Public key already exists; refusing to rotate it silently');
const seed = randomBytes(32).toString('hex');
fs.mkdirSync(path.dirname(keyPath), { recursive: true });
fs.writeFileSync(keyPath, seed + '\n', { flag: 'wx', mode: 0o600 });
fs.writeFileSync(publicPath, publicHex(privateKey(seed)) + '\n', { flag: 'wx' });
console.log(`Created public key: ${publicPath}\nPrivate key: ${keyPath}\nBack up the private key offline; upload its contents as WINRUST_SIGNING_KEY_HEX in GitHub Actions Secrets.`);
