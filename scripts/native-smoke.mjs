import { requireQaStorage } from './lib/qa-storage.mjs';
// Connect to an actual debug Tauri WebView. Launch isolated app/target first; see QA docs.
import { chromium } from '@playwright/test';
import fs from 'node:fs/promises';
import path from 'node:path';
import assert from 'node:assert/strict';
const base = path.resolve('.artifacts/native-smoke');
await fs.mkdir(base, { recursive: true });
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
let browser;
let connectionError;
for (let attempt = 0; attempt < 60; attempt++) {
  try {
    browser = await chromium.connectOverCDP('http://127.0.0.1:9229');
    break;
  } catch (error) {
    connectionError = error;
    await sleep(250);
  }
}
if (!browser) throw connectionError;
const pages = browser.contexts().flatMap((context) => context.pages());
const page = pages.find((p) => !p.url().includes('window=quickpaste')) || pages[0];
await page.waitForFunction(
  () => /^https?:$/.test(location.protocol) && !!window.__TAURI_INTERNALS__,
);
const invoke = (op, payload = {}) =>
  page.evaluate(
    ({ op, payload }) => window.__TAURI_INTERNALS__.invoke('execute_command', { op, payload }),
    { op, payload },
  );
async function target(action, extra = {}) {
  const token = crypto.randomUUID();
  await fs.writeFile(
    path.join(base, 'target-command.json'),
    JSON.stringify({ token, action, ...extra }),
  );
  for (let i = 0; i < 40; i++) {
    try {
      const state = JSON.parse(await fs.readFile(path.join(base, 'target-state.json')));
      if (state.token === token) return state;
    } catch {}
    await sleep(100);
  }
  throw new Error(`Native target did not acknowledge ${action}`);
}
const results = [];
try {
  await requireQaStorage(invoke, base);
  const initial = await invoke('get_state');
  assert.ok(initial.counts && initial.settings);
  await invoke('hide_quickpaste');
  await invoke('pause_capture', { paused: false });
  const marker = `ClipFlow native capture ${crypto.randomUUID()}`;
  await target('clipboard', { text: marker });
  let clips;
  for (let i = 0; i < 50; i++) {
    clips = await invoke('list_clips', { query: marker, limit: 10 });
    if (clips.items.length) break;
    await sleep(100);
  }
  assert.equal(clips.items[0]?.content_text, marker);
  const clip = clips.items[0];
  results.push('PASS: real event-based native clipboard capture');
  const collection = await invoke('create_collection', { name: 'Native QA collection' });
  await invoke('move_clips', { ids: [clip.id], collection_id: collection.id });
  assert.equal((await invoke('get_clip', { id: clip.id })).collection_id, collection.id);
  await invoke('toggle_pin', { id: clip.id });
  assert.equal((await invoke('get_clip', { id: clip.id })).pinned, true);
  results.push('PASS: persisted collections, move and pin');
  await invoke('delete_clips', { ids: [clip.id] });
  await assert.rejects(invoke('get_clip', { id: clip.id }));
  await invoke('undo_delete', { ids: [clip.id] });
  assert.equal((await invoke('get_clip', { id: clip.id })).content_text, marker);
  results.push('PASS: delete rejects access, undo restores original content');
  await target('clear');
  const focused = await target('focus');
  assert.equal(focused.foreground_matches, true, 'QA target could not acquire foreground focus');
  const hotkey = await target('hotkey');
  assert.ok(hotkey.hotkey_open_ms !== null, 'Alt+V did not show the native quick-paste window');
  results.push(
    `PASS: actual global Alt+V opened quick paste in ${hotkey.hotkey_open_ms.toFixed(2)} ms (warm, OS window visibility)`,
  );
  const targetApp = await invoke('get_target');
  assert.ok(targetApp.available, JSON.stringify(targetApp));
  await invoke('paste_clip', { id: clip.id, mode: 'plain' });
  let inserted;
  for (let i = 0; i < 50; i++) {
    try {
      inserted = JSON.parse(await fs.readFile(path.join(base, 'target-state.json')));
      if (inserted.text.includes(marker)) break;
    } catch {}
    await sleep(100);
  }
  assert.equal(inserted?.text, marker);
  results.push('PASS: actual SendInput paste inserted exact clip into separate native target');
  await invoke('pause_capture', { paused: true });
  const excluded = `Paused marker ${crypto.randomUUID()}`;
  await target('clipboard', { text: excluded });
  await sleep(600);
  assert.equal((await invoke('list_clips', { query: excluded })).total, 0);
  results.push('PASS: pause prevents persistence');
  await invoke('pause_capture', { paused: false });
  await invoke('save_settings', { settings: { theme: 'dark' } });
  await invoke('open_library');
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'dark');
  await page.screenshot({ path: 'docs/screenshots/native-library-dark.png' });
  await invoke('save_settings', { settings: { theme: 'light' } });
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'light');
  await page.screenshot({ path: 'docs/screenshots/native-library-light.png' });
  results.push('PASS: actual native WebView dark/light theme persistence and screenshots');
  await fs.writeFile(
    path.join(base, 'results.json'),
    JSON.stringify({ results, target: targetApp, capturedClipId: clip.id }, null, 2),
  );
  console.log(results.join('\n'));
} finally {
  await browser.close();
}
