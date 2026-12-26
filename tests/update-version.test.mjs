import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import test from 'node:test';

const source = readFileSync(new URL('../src/renderer/src/hooks/useCheckForUpdates.ts', import.meta.url), 'utf8');
const code = stripTypeScriptTypes(source).replace(/import .*from 'react';/, 'const useCallback = (f) => f;');
const mod = await import(`data:text/javascript,${encodeURIComponent(code)}`);
const check = async (tag_name, ok = true) => {
  let requested;
  globalThis.fetch = async (url) => {
    requested = url;
    return { ok, json: async () => ({ tag_name, html_url: 'x', body: '', assets: [] }) };
  };
  const result = await mod.useCheckForUpdates()('2.0.4');
  assert.match(requested, /repos\/rareutsu-cui\/AI-Browser\/releases\/latest$/);
  return result?.latestVersion ?? null;
};
const r = mod.LINUX_REVISION;

test('ignores the same or older revision', async () => {
  assert.equal(r, '3.1.3');
  assert.equal(await check('v2.0.4-linux.3.1-003'), null);
  assert.equal(await check('v2.0.4-linux.3.1-002'), null);
  assert.equal(await check('v2.0.4-linux.3.1-001'), null);
  assert.equal(await check('v2.0.4-linux.3.1'), null);
  assert.equal(await check('v2.0.4-linux.3'), null);
  assert.equal(await check('v2.0.4-linux.2'), null);
  assert.equal(await check('v2.0.4'), null);
});
test('reports a newer revision or version', async () => {
  assert.equal(await check('v2.0.4-linux.3.1-004'), '2.0.4-linux.3.1-004');
  assert.equal(await check('v2.0.4-linux.3.2'), '2.0.4-linux.3.2');
  assert.equal(mod.compareVersions(mod.versionFromTag('v2.0.4-linux.3.1-012'), mod.versionFromTag('v2.0.4-linux.3.1-002')), 1);
  assert.equal(await check('v2.0.4-linux.4'), '2.0.4-linux.4');
  assert.equal(await check('v2.0.10-linux.1'), '2.0.10-linux.1');
});
test('ignores unreadable tags and failed requests', async () => {
  assert.equal(await check('nightly-copy-diag'), null);
  assert.equal(await check('v9.9.9', false), null);
});
