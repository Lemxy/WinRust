import fs from 'node:fs';
import path from 'node:path';

// A small Rust lexer: comments, raw strings and nested macro arguments must not
// be mistaken for calls or argument separators by the translation audit.
export function tokens(source) {
  const result = [];
  let i = 0;
  while (i < source.length) {
    const start = i;
    if (/\s/.test(source[i])) { i++; continue; }
    if (source.startsWith('//', i)) { i = source.indexOf('\n', i); if (i < 0) break; continue; }
    if (source.startsWith('/*', i)) {
      let depth = 1; i += 2;
      while (depth && i < source.length) {
        if (source.startsWith('/*', i)) { depth++; i += 2; }
        else if (source.startsWith('*/', i)) { depth--; i += 2; }
        else i++;
      }
      continue;
    }
    const raw = /^(?:b)?r(#{0,255})"/.exec(source.slice(i));
    if (raw) {
      const end = source.indexOf('"' + raw[1], i + raw[0].length);
      if (end < 0) throw new Error('Unclosed Rust raw string');
      i = end + 1 + raw[1].length;
      result.push({ text: source.slice(start, i), start, end: i, string: true,
        value: source.slice(start + raw[0].length, end) });
      continue;
    }
    if (source[i] === '"') {
      i++;
      while (i < source.length) {
        if (source[i] === '\\') { i += 2; continue; }
        if (source[i++] === '"') break;
      }
      const text = source.slice(start, i);
      const value = text.slice(1, -1).replace(/\\(?:\r?\n)\s*/g, '')
        .replace(/\\(u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|[nrt0\\"'])/g, (_, e) =>
          e.startsWith('u{') ? String.fromCodePoint(parseInt(e.slice(2, -1).replaceAll('_', ''), 16)) :
          e.startsWith('x') ? String.fromCharCode(parseInt(e.slice(1), 16)) :
          ({ n: '\n', r: '\r', t: '\t', '0': '\0' }[e] ?? e));
      result.push({ text, start, end: i, string: true, value }); continue;
    }
    const char = /^'(?:\\(?:u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|.)|[^'\\\r\n])'/u.exec(source.slice(i));
    if (char) { i += char[0].length; result.push({ text: char[0], start, end: i }); continue; }
    const word = /^[a-zA-Z_][a-zA-Z_0-9]*/.exec(source.slice(i));
    i += word ? word[0].length : 1;
    result.push({ text: source.slice(start, i), start, end: i });
  }
  return result;
}

export function calls(source, names = ['t', 'tf']) {
  const ts = tokens(source), found = [];
  for (let i = 0; i < ts.length - 2; i++) {
    if (!names.includes(ts[i].text) || ts[i + 1].text !== '!' || ts[i + 2].text !== '(') continue;
    const args = []; let begin = i + 3, depth = 0, j = begin;
    for (; j < ts.length; j++) {
      const t = ts[j].text;
      if (t === ')' && depth === 0) { if (j > begin) args.push(ts.slice(begin, j)); break; }
      if (t === ',' && depth === 0) { args.push(ts.slice(begin, j)); begin = j + 1; }
      else if (['(', '[', '{'].includes(t)) depth++;
      else if ([')', ']', '}'].includes(t)) depth--;
    }
    if (j === ts.length) throw new Error('Unclosed translation macro');
    found.push({ name: ts[i].text, start: ts[i].start, end: ts[j].end, args,
      line: source.slice(0, ts[i].start).split('\n').length });
  }
  return found;
}

export function sources(root) {
  const result = [];
  function walk(dir) {
    for (const entry of fs.readdirSync(path.join(root, dir), { withFileTypes: true })) {
      const relative = path.posix.join(dir, entry.name);
      if (['target', '.git', '.tools', 'chrome-rs'].includes(entry.name)) continue;
      if (entry.isDirectory()) walk(relative);
      else if (entry.name.endsWith('.rs')) result.push(relative);
    }
  }
  for (const dir of ['common', 'src', 'plugins', 'ReShell']) walk(dir);
  return result.sort();
}
