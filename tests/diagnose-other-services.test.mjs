import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const source = readFileSync(new URL('../src-tauri/scripts/diagnose-other-services.js', import.meta.url), 'utf8');
const diagnose = (service, document) =>
  JSON.parse(JSON.stringify(vm.runInNewContext(`(${source})(${JSON.stringify(service)})`, { document })));

for (const service of ['GEMINI', 'GROK', 'KIMI', 'DEEPSEEK', 'PERPLEXITY', 'GENSPARK', 'NANI']) {
  test(`${service}: missing controls are reported without throwing`, () => {
    const document = { querySelector: () => null, querySelectorAll: () => [] };
    assert.deepEqual(diagnose(service, document), {
      editorFound: false, editorEmpty: false, sendButtonFound: false, sendButtonEnabled: false,
    });
  });
}
test('Gemini detects a disabled send button', () => {
  const button = { disabled: true, getAttribute: () => null, classList: { contains: () => false } };
  const document = {
    querySelector: (selector) => selector.includes('contenteditable') ? {} :
      selector.includes('send-button') ? button : null,
  };
  assert.deepEqual(diagnose('GEMINI', document), {
    editorFound: true, editorEmpty: true, sendButtonFound: true, sendButtonEnabled: false,
  });
});
test('Kimi respects its disabled class', () => {
  const button = { getAttribute: () => null, classList: { contains: () => true } };
  const document = { querySelector: (s) => s.includes('chat-input-editor') ? {} : button };
  assert.equal(diagnose('KIMI', document).sendButtonEnabled, false);
});

function grokDocument({ text, buttons, inForm = null }) {
  const form = { querySelector: () => inForm };
  const box = { textContent: text };
  const editor = { closest: (s) => (s === 'form' ? form : box) };
  return {
    querySelector: () => null,
    querySelectorAll: (s) => (s.includes('contenteditable') ? [editor] : (buttons[s.split(',')[0]] ?? [])),
  };
}
test('Grok reports an empty editor instead of inventing a send button', () => {
  assert.deepEqual(diagnose('GROK', grokDocument({ text: '\u200B\n', buttons: {} })), {
    editorFound: true, editorEmpty: true, sendButtonFound: false, sendButtonEnabled: false,
  });
});
