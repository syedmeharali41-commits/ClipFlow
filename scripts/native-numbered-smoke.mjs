import { requireQaStorage } from './lib/qa-storage.mjs';
// Real Alt+number OS events into an isolated Tauri app and a separate native editor.
import { chromium } from '@playwright/test';
import fs from 'node:fs/promises';
import path from 'node:path';
import assert from 'node:assert/strict';
const base = path.resolve(
  process.env.CLIPFLOW_NUMBERED_QA_DIR || '.artifacts/direct-shortcut-smoke',
);
assert.ok(
  base.startsWith(path.resolve('.artifacts') + path.sep),
  'QA path must stay inside .artifacts',
);
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function target(action, extra = {}) {
  const token = crypto.randomUUID();
  await fs.writeFile(
    path.join(base, 'target-command.json'),
    JSON.stringify({ token, action, ...extra }),
  );
  for (let i = 0; i < 60; i++) {
    try {
      const state = JSON.parse(await fs.readFile(path.join(base, 'target-state.json')));
      if (state.token === token) return state;
    } catch {}
    await sleep(50);
  }
  throw new Error(`Native target timeout: ${action}`);
}
async function waitForText(text) {
  for (let i = 0; i < 60; i++) {
    try {
      const state = JSON.parse(await fs.readFile(path.join(base, 'target-state.json')));
      if (state.text === text) return state;
    } catch {}
    await sleep(50);
  }
  throw new Error(`Native editor did not receive exactly ${JSON.stringify(text)}`);
}
let browser;
for (let i = 0; i < 60; i++) {
  try {
    browser = await chromium.connectOverCDP('http://127.0.0.1:9229');
    break;
  } catch {
    await sleep(100);
  }
}
assert.ok(browser, 'Native debug endpoint unavailable');
let page, quick;
for (let i = 0; i < 100; i++) {
  const pages = browser.contexts().flatMap((c) => c.pages());
  page = pages.find((p) => /^https?:/.test(p.url()) && !p.url().includes('window=quickpaste'));
  quick = pages.find((p) => p.url().includes('window=quickpaste'));
  if (page && quick) break;
  await sleep(100);
}
assert.ok(page && quick);
await page.waitForFunction(
  () => !!window.__TAURI_INTERNALS__ && !!document.querySelector('.app-shell'),
);
const invoke = (op, payload = {}) =>
  page.evaluate(
    ({ op, payload }) => window.__TAURI_INTERNALS__.invoke('execute_command', { op, payload }),
    { op, payload },
  );
const results = [];
try {
  await requireQaStorage(invoke, base);
  const storage = await invoke('storage_info');
  assert.ok(
    JSON.stringify(storage).toLowerCase().includes(path.basename(base).toLowerCase()),
    'Refusing to use a non-isolated database',
  );
  assert.equal((await invoke('get_state')).counts.all, 0, 'Expected a fresh isolated QA history');
  assert.deepEqual((await invoke('get_state')).direct_shortcuts, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
  await invoke('pause_capture', { paused: false });
  const marker = crypto.randomUUID();
  const firstText = `DirectFirst_${marker}`;
  const secondText = `DirectSecond_${marker}`;
  const first = await invoke('create_clip', { title: firstText, content_text: firstText });
  const second = await invoke('create_clip', { title: secondText, content_text: secondText });
  await invoke('set_queue', { ids: [first.id] });
  await invoke('hide_quickpaste');
  for (const [number, text] of [
    [1, secondText],
    [2, firstText],
  ]) {
    await target('clear');
    assert.equal((await target('focus')).foreground_matches, true);
    await target('direct_hotkey', {
      number,
      hold_alt_ms: number === 1 ? Number(process.env.CLIPFLOW_QA_HOLD_ALT_MS || 0) : 0,
    });
    const state = await waitForText(text);
    assert.equal(
      state.quickpaste_visible,
      false,
      'Successful global direct paste opened the popup',
    );
    if (number === 1 && Number(process.env.CLIPFLOW_QA_HOLD_ALT_MS || 0) > 0) {
      assert.ok(
        Number.isInteger(state.held_sequence_before) &&
          Number.isInteger(state.held_sequence_during),
        'Missing modifier-hold measurements from target helper',
      );
      assert.equal(
        state.held_sequence_before,
        state.held_sequence_during,
        'Clipboard was changed before Alt was released',
      );
      results.push(
        'PASS: holding Alt beyond one second left the clipboard untouched and completed after release',
      );
    }
    assert.deepEqual(
      (await invoke('get_queue')).ids,
      [first.id],
      'Numbered direct paste consumed the sequential queue',
    );
    results.push(
      `PASS: actual Alt+${number} pasted exact recent clip with popup closed and queue preserved`,
    );
  }
  // The first clip is now most recently used. Search the popup for the other clip.
  await target('clear');
  assert.equal((await target('focus')).foreground_matches, true);
  await invoke('show_quickpaste');
  await quick.getByRole('searchbox').fill(secondText);
  await quick.waitForFunction((text) => {
    const rows = [...document.querySelectorAll('[role="option"]')];
    return (
      rows.length === 1 &&
      rows[0].textContent.includes(text) &&
      document.querySelector('[data-clip-list]').getAttribute('aria-busy') === 'false'
    );
  }, secondText);
  await target('direct_hotkey', {
    number: 1,
    hold_alt_ms: Number(process.env.CLIPFLOW_QA_HOLD_ALT_MS || 0),
  });
  await waitForText(secondText);
  results.push('PASS: popup Alt+1 used its filtered first result and inserted exactly once');

  await invoke('create_clip', {
    title: 'Template QA',
    content_text: 'Hi {{full name}}',
    is_snippet: true,
  });
  await target('clear');
  assert.equal((await target('focus')).foreground_matches, true);
  await target('direct_hotkey', { number: 1 });
  await quick.getByLabel('full name', { exact: true }).waitFor({ state: 'visible' });
  assert.equal((await target('read')).text, '', 'Unexpanded template was pasted');
  await quick.getByRole('button', { name: 'Close dialog' }).click();
  await invoke('hide_quickpaste');
  results.push(
    'PASS: a numbered snippet with fields opened its form without pasting raw placeholders',
  );

  await target('clear');
  assert.equal((await target('focus')).foreground_matches, true);
  const before = await target('read');
  await target('direct_hotkey', { number: 9 });
  await quick.getByText(/No clipboard item at position 9/).waitFor({ state: 'visible' });
  const after = await target('read');
  assert.equal(after.text, '');
  assert.equal(
    after.clipboard_sequence,
    before.clipboard_sequence,
    'Missing slot changed the clipboard',
  );
  results.push(
    'PASS: unavailable Alt+9 reported an error without writing clipboard or pasting another clip',
  );
  await fs.writeFile(
    path.join(base, 'results.json'),
    JSON.stringify(
      {
        source:
          'Actual debug Tauri app, real Win32 hotkeys and separate native editor; synthetic isolated QA data only',
        results,
      },
      null,
      2,
    ),
  );
  console.log(results.join('\n'));
} finally {
  await browser.close();
}
