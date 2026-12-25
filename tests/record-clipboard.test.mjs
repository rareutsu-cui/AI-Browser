import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const script = readFileSync(new URL('../src-tauri/scripts/record-clipboard.js', import.meta.url), 'utf8');

function setup(writeText) {
  const sent = [];
  class Clipboard {}
  Clipboard.prototype.writeText = writeText;
  Clipboard.prototype.write = async () => {};
  class Document {}
  Document.prototype.execCommand = () => false;
  const window = {
    Clipboard,
    addEventListener() {},
    webkit: { messageHandlers: { aibClipboard: { postMessage: (m) => sent.push(m) } } },
  };
  window.top = window;
  const document = Object.assign(new Document(), { hasFocus: () => true, visibilityState: 'visible' });
  vm.runInNewContext(script, {
    window, document, Clipboard, Document, performance, setTimeout,
    navigator: { userActivation: { isActive: true } },
  });
  return { sent, clipboard: new Clipboard(), document };
}

test('成功した結果をそのまま返し、本文を送らない', async () => {
  let received;
  const { sent, clipboard } = setup(async (text) => { received = text; return 'original'; });
  assert.equal(await clipboard.writeText('private text'), 'original');
  assert.equal(received, 'private text');
  assert.equal(sent.length, 1);
  assert.ok(!sent[0].includes('private'));
  assert.equal(JSON.parse(sent[0]).ok, true);
});

test('失敗をサイトへ同じ例外で返し、種類だけを記録する', async () => {
  const error = Object.assign(new Error('private message'), { name: 'NotAllowedError' });
  const { sent, clipboard } = setup(async () => { throw error; });
  await assert.rejects(clipboard.writeText('x'), (e) => e === error);
  const record = JSON.parse(sent[0]);
  assert.equal(record.ok, false);
  assert.equal(record.error, 'NotAllowedError');
  assert.ok(!sent[0].includes('private'));
});

test('重なったコピーを両方に記録する', async () => {
  const { sent, clipboard } = setup(() => new Promise((resolve) => setTimeout(resolve, 5)));
  await Promise.all([clipboard.writeText('a'), clipboard.writeText('b')]);
  assert.deepEqual(sent.map((m) => JSON.parse(m).overlapped), [true, true]);
});

test('execCommand はコピーだけを記録し、戻り値を変えない', () => {
  const { sent, document } = setup(async () => {});
  assert.equal(document.execCommand('bold'), false);
  assert.equal(sent.length, 0);
  assert.equal(document.execCommand('copy'), false);
  assert.equal(JSON.parse(sent[0]).ok, false);
});
