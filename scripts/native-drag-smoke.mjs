import path from 'node:path';
import { requireQaStorage } from './lib/qa-storage.mjs';
// Real mouse-driven HTML5 drag in the Windows Tauri WebView, isolated QA app.
import { chromium } from '@playwright/test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
const browser = await chromium.connectOverCDP('http://127.0.0.1:9229');
const page = browser
  .contexts()
  .flatMap((c) => c.pages())
  .find((p) => !p.url().includes('window=quickpaste'));
const invoke = (op, payload = {}) =>
  page.evaluate(
    ({ op, payload }) => window.__TAURI_INTERNALS__.invoke('execute_command', { op, payload }),
    { op, payload },
  );
try {
  await page.waitForFunction(() => !!window.__TAURI_INTERNALS__);
  await requireQaStorage(invoke, path.resolve('.artifacts/native-smoke'));
  const marker = `NativeDragQA${Date.now()}`;
  const collection = await invoke('create_collection', { name: marker });
  const clip = await invoke('create_clip', { title: marker, content_text: marker });
  await invoke('open_library');
  await page.reload();
  await page.getByRole('searchbox', { name: 'Search clipboard' }).fill(marker);
  const row = page.locator('.clip-row').filter({ hasText: marker });
  await row.waitFor();
  const destination = page.locator('.collection-row').filter({ hasText: marker });
  await row.dragTo(destination);
  await page.waitForFunction(
    async ({ id, collection_id }) => {
      const clip = await window.__TAURI_INTERNALS__.invoke('execute_command', {
        op: 'get_clip',
        payload: { id },
      });
      return clip.collection_id === collection_id;
    },
    { id: clip.id, collection_id: collection.id },
  );
  assert.equal((await invoke('get_clip', { id: clip.id })).collection_id, collection.id);
  const result = {
    status: 'PASS',
    action: 'Real mouse dragTo from clip row into collection in Windows WebView2',
    clip_id: clip.id,
    collection_id: collection.id,
  };
  await fs.writeFile('.artifacts/native-smoke/drag-results.json', JSON.stringify(result, null, 2));
  console.log(result);
} finally {
  await browser.close();
}
