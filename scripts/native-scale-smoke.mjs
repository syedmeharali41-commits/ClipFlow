import { requireQaStorage } from './lib/qa-storage.mjs';
// Explicit isolated QA database only. Requires a debug app at CDP9229.
import { chromium } from '@playwright/test';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import assert from 'node:assert/strict';

const directory = path.resolve('.artifacts/native-smoke/data');
const browser = await chromium.connectOverCDP('http://127.0.0.1:9229');
const page = browser
  .contexts()
  .flatMap((c) => c.pages())
  .find((p) => !p.url().includes('window=quickpaste'));
assert.ok(page, 'Native Library WebView missing');
const invoke = (op, payload = {}) =>
  page.evaluate(
    ({ op, payload }) => window.__TAURI_INTERNALS__.invoke('execute_command', { op, payload }),
    { op, payload },
  );
await requireQaStorage(invoke, directory);
const initial = await invoke('get_state');
try {
  await invoke('pause_capture', { paused: true });
  const seed = spawnSync(
    'python',
    [
      '-c',
      String.raw`
import sqlite3, sys, hashlib, datetime
from pathlib import Path
base = Path(sys.argv[1]).resolve()
assert '.artifacts' in base.parts and base.name == 'data'
db = base / 'data' / 'clipboard.db'
assert db.is_file()
conn = sqlite3.connect(db)
now = datetime.datetime.now(datetime.timezone.utc).isoformat()
with conn:
    conn.execute("DELETE FROM clips WHERE source_app='ClipFlowScaleQA'")
    for i in range(10001):
        text = f'ScaleFixture{i:05d} clipboard record for real SQLite paging'
        conn.execute('INSERT INTO clips(kind,title,content_text,hash,source_app,size_bytes,created_at,last_used_at) VALUES(?,?,?,?,?,?,?,?)', ('text',text,text,hashlib.sha256(text.encode()).hexdigest(),'ClipFlowScaleQA',len(text),now,now))
conn.close()
print('Seeded 10001 local-only scale fixtures')
`,
      directory,
    ],
    { encoding: 'utf8' },
  );
  assert.equal(seed.status, 0, seed.stderr);
  assert.equal((await invoke('list_clips', { query: 'ScaleFixture', limit: 1 })).total, 10001);
  await invoke('open_library');
  await page.reload();
  // Development-only introspection acknowledges completed paging, rather than
  // mistaking a loading indicator's height for another loaded page.
  await page.evaluate(async () => {
    window.__scaleQA = (await import('/src/lib/store.ts')).useStore;
  });
  const search = page.getByRole('searchbox', { name: 'Search clipboard' });
  await search.fill('ScaleFixture');
  const list = page.getByRole('listbox', { name: 'Clipboard history' });
  await page.waitForFunction(
    () =>
      document.querySelector('[data-clip-list]')?.getAttribute('aria-busy') === 'false' &&
      document.querySelector('[role=option]')?.textContent?.includes('ScaleFixture'),
  );
  let maxRows = 0;
  let loadedHeight = 0;
  const scrollStart = performance.now();
  let pages = 0;
  for (; pages < 105; pages++) {
    const sample = await list.evaluate((element) => {
      element.scrollTop = element.scrollHeight;
      return {
        height: element.scrollHeight,
        rows: element.querySelectorAll('[role=option]').length,
        loaded: window.__scaleQA.getState().clips.length,
        total: window.__scaleQA.getState().total,
      };
    });
    maxRows = Math.max(maxRows, sample.rows);
    if (sample.loaded === sample.total) {
      loadedHeight = sample.height;
      break;
    }
    await page.waitForFunction(
      (previous) => window.__scaleQA.getState().clips.length > previous,
      sample.loaded,
      { timeout: 5000 },
    );
  }
  assert.ok(pages >= 99, `Only ${pages} pages traversed`);
  assert.ok(maxRows < 60, `Virtual DOM unexpectedly large: ${maxRows}`);
  assert.ok(loadedHeight > 600000, `List did not represent 10k rows: ${loadedHeight}`);
  const durations = await page.evaluate(async () => {
    const element = document.querySelector('[data-clip-list]');
    const times = [];
    for (let step = 0; step < 30; step++) {
      const start = performance.now();
      element.scrollTop = (element.scrollHeight * (step % 10)) / 10;
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      times.push(performance.now() - start);
    }
    return times.sort((a, b) => a - b);
  });
  const beforeSearch = performance.now();
  await search.fill('ScaleFixture09999');
  await page.waitForFunction(() => {
    const rows = [...document.querySelectorAll('[role=option]')];
    return (
      rows.length === 1 &&
      rows[0].textContent.includes('ScaleFixture09999') &&
      document.querySelector('[data-clip-list]').getAttribute('aria-busy') === 'false'
    );
  });
  const result = {
    source:
      'Real debug Tauri WebView + isolated SQLite, synthetic records inserted directly for scale',
    records: 10001,
    pagesTraversed: pages,
    maxMountedRows: maxRows,
    representedHeightPx: loadedHeight,
    traversalMs: performance.now() - scrollStart,
    scrollTwoFrameMedianMs: durations[15],
    scrollTwoFrameP95Ms: durations[28],
    uiSearchIncludingDebounceAndCdpMs: performance.now() - beforeSearch,
  };
  await fs.writeFile('.artifacts/native-smoke/scale-results.json', JSON.stringify(result, null, 2));
  console.log(JSON.stringify(result, null, 2));
} finally {
  // Test fixtures stay only inside .artifacts; do not delete user data.
  await invoke('pause_capture', { paused: initial.settings.paused });
  await browser.close();
}
