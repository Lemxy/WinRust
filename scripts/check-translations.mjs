import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { calls, sources } from './lib/rust-texts.mjs';

export function placeholders(text) {
  return [...text.replaceAll('{{', '').replaceAll('}}', '').matchAll(/\{([^{}]*)\}/g)]
    .map(m => m[1]).sort();
}

export function audit(source) {
  const errors = [];
  for (const c of calls(source)) {
    const vi = c.args.find(a => a[0]?.text === 'vi' && a[1]?.text === ':');
    if (!vi) { errors.push(`${c.line}: ${c.name}! thiếu nhánh vi:`); continue; }
    if (vi.length === 3 && vi[2].string && !vi[2].value.trim() && c.args[1]?.[0]?.value?.trim()) {
      errors.push(`${c.line}: bản dịch tiếng Việt trống`);
    }
    if (c.name === 'tf' && c.args[1]?.length === 1 && c.args[1][0].string && vi.length === 3 && vi[2].string) {
      if (JSON.stringify(placeholders(c.args[1][0].value)) !== JSON.stringify(placeholders(vi[2].value))) {
        errors.push(`${c.line}: tham số định dạng tiếng Việt không khớp tiếng Anh`);
      }
    }
  }
  return errors;
}

export function check(root) {
  const errors = []; let count = 0;
  for (const file of sources(root)) {
    // The shared macro implementation deliberately tests legacy calls without vi:.
    if (file === 'common/src/lib.rs') continue;
    const source = fs.readFileSync(path.join(root, file), 'utf8');
    count += calls(source).length;
    errors.push(...audit(source).map(e => `${file}:${e}`));
  }
  for (const file of ['src/ui.rs', 'plugins/topbar/src/settings.rs', 'plugins/rust-settings/src/main.rs']) {
    if (!fs.readFileSync(path.join(root, file), 'utf8').includes('Lang::ALL')) errors.push(`${file}: bộ chọn phải dùng Lang::ALL`);
  }
  return { errors, count };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = path.resolve(fileURLToPath(new URL('..', import.meta.url)));
  const { errors, count } = check(root);
  if (errors.length) { console.error(errors.join('\n')); process.exitCode = 1; }
  else console.log(`Đạt: ${count} chuỗi có tiếng Việt; các bộ chọn dùng đủ sáu ngôn ngữ.`);
}
