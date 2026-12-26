import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const script = readFileSync(new URL('../src-tauri/scripts/diagnose-chatgpt.js', import.meta.url), 'utf8');
function diagnose(editor, button) {
  const scope = { querySelector: (selector) => selector.includes('send-button') ? button : null };
  const document = {
    querySelector: (selector) => selector.includes('ProseMirror') ? editor : selector === 'main' ? scope : null,
  };
  return JSON.parse(JSON.stringify(vm.runInNewContext(script, { document })));
}
test('detects an enabled send button without interacting with the page', () => {
  const editor = { closest: () => null };
  const button = { disabled: false, getAttribute: () => null };
  assert.deepEqual(diagnose(editor, button), {
    editorFound: true, editorEmpty: true, sendButtonFound: true, sendButtonEnabled: true,
  });
});
test('reports missing and disabled controls', () => {
  assert.deepEqual(diagnose(null, null), {
    editorFound: false, editorEmpty: false, sendButtonFound: false, sendButtonEnabled: false,
  });
  assert.equal(diagnose({ closest: () => null }, { disabled: false, getAttribute: () => 'true' }).sendButtonEnabled, false);
});
