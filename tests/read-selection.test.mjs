import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const script = readFileSync(new URL('../src-tauri/scripts/read-selection.js', import.meta.url), 'utf8');
const run = (document) => vm.runInNewContext(script, { document });
const doc = (text, extra = {}) => ({
  getSelection: () => ({ toString: () => text }),
  activeElement: null,
  querySelectorAll: () => [],
  ...extra,
});

test('reads the selected text as is', () => {
  assert.equal(run(doc('一行目\n  "二行目" `$&`')), '一行目\n  "二行目" `$&`');
});
test('returns empty text when nothing is selected', () => {
  assert.equal(run(doc('')), '');
  assert.equal(run(doc(' \n')), '');
  assert.equal(run(doc('', { getSelection: () => null })), '');
});
test('reads a textarea selection but never a one-line input', () => {
  const field = { value: 'abcdef', selectionStart: 1, selectionEnd: 4 };
  assert.equal(run(doc('', { activeElement: { ...field, tagName: 'TEXTAREA' } })), 'bcd');
  assert.equal(run(doc('', { activeElement: { ...field, tagName: 'INPUT', type: 'password' } })), '');
});
test('reads a readable frame and skips a blocked one', () => {
  const blocked = { get contentDocument() { throw new Error('blocked'); } };
  const frames = [blocked, { contentDocument: null }, { contentDocument: doc('枠の中') }];
  assert.equal(run(doc('', { querySelectorAll: () => frames })), '枠の中');
});
