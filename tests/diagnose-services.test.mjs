import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

function run(service, document) {
  const script = readFileSync(new URL(`../src-tauri/scripts/diagnose-${service}.js`, import.meta.url), 'utf8');
  return JSON.parse(JSON.stringify(vm.runInNewContext(script, { document })));
}
test('Claude detects its editor and send button', () => {
  const button = { disabled: false, getAttribute: () => null };
  const document = {
    querySelectorAll: () => [{}],
    querySelector: (s) => s.includes('chat-input-send') ? button : null,
  };
  assert.deepEqual(run('claude', document), { editorFound: true, editorEmpty: true, sendButtonFound: true, sendButtonEnabled: true });
});
test('Muse reports disabled send button', () => {
  const button = { disabled: true, getAttribute: () => null };
  const scope = { querySelector: (s) => s.includes('chat_send_message') ? button : null };
  const document = { querySelector: (s) => s.includes('textarea') ? { closest: () => scope } : null };
  assert.deepEqual(run('muse', document), { editorFound: true, editorEmpty: true, sendButtonFound: true, sendButtonEnabled: false });
});
test('reports missing controls', () => {
  const document = { querySelector: () => null, querySelectorAll: () => [] };
  for (const service of ['claude', 'muse']) {
    assert.deepEqual(run(service, document), { editorFound: false, editorEmpty: false, sendButtonFound: false, sendButtonEnabled: false });
  }
});
