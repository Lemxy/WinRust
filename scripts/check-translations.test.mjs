import assert from 'node:assert/strict';
import { test } from 'node:test';
import { audit, placeholders } from './check-translations.mjs';
import { calls } from './lib/rust-texts.mjs';

test('ignores comments and strings, handles raw strings and nested expressions', () => {
  const source = '// t!("ru", "en")\n/* tf!("a", "b") /* nested */ */\n' +
    'let x = "t!(not a call)"; t!(r#"ru,)"#, "en", vi: "vi");\n' +
    'tf!("{}", "{}", vi: "{}", { let x = (1, 2); x.0 });';
  assert.equal(calls(source).length, 2);
  assert.deepEqual(audit(source), []);
});
test('blocks untranslated or empty strings', () => {
  assert.match(audit('t!("ru", "en");')[0], /thiếu/);
  assert.match(audit('t!("ru", "en", vi: " ");')[0], /trống/);
});
test('checks format names, indexes, specifiers and escaped braces', () => {
  assert.deepEqual(placeholders('{{x}} {n:.1} {}'), ['', 'n:.1']);
  assert.deepEqual(audit('tf!("{n} {}", "{n} {}", vi: "{} {n}", x);'), []);
  assert.match(audit('tf!("{n:.1}", "{n:.1}", vi: "{m:.1}");')[0], /không khớp/);
});
test('accepts table expressions without mistaking inner commas for arguments', () => {
  assert.deepEqual(audit('t!(x.0, x.1, ja: x.2, pt: x.3, zh: x.4, vi: x.5);'), []);
  assert.deepEqual(audit('t!("r", "e", vi: choose(1, 2));'), []);
});
