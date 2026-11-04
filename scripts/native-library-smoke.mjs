import { requireQaStorage } from './lib/qa-storage.mjs';
// Real WebViews, IPC, SQLite and Win32 clipboard in an isolated QA installation.
import { chromium, expect } from '@playwright/test';
import fs from 'node:fs/promises';
import path from 'node:path';
import crypto from 'node:crypto';
import { pathToFileURL } from 'node:url';
import assert from 'node:assert/strict';

const base = path.resolve('.artifacts/operational-library');
const results = [];
let browser;
for (let attempt = 0; attempt < 100; attempt++) {
  try {
    browser = await chromium.connectOverCDP('http://127.0.0.1:9229');
    break;
  } catch (error) {
    if (attempt === 99) throw error;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
}
let pages;
for (let attempt = 0; attempt < 100; attempt++) {
  pages = browser.contexts().flatMap((context) => context.pages());
  if (
    pages.some((view) => view.url().includes('window=quickpaste')) &&
    pages.some((view) => /^http/.test(view.url()) && !view.url().includes('window=quickpaste'))
  )
    break;
  await new Promise((resolve) => setTimeout(resolve, 100));
}
const page = pages.find((view) => !view.url().includes('window=quickpaste'));
const quick = pages.find((view) => view.url().includes('window=quickpaste'));
assert.ok(page && quick, 'Both native WebViews are required');
const invoke = (op, payload = {}) =>
  page.evaluate(
    ({ op, payload }) => window.__TAURI_INTERNALS__.invoke('execute_command', { op, payload }),
    { op, payload },
  );
const history = () => invoke('list_clips', { limit: 100 });
const pass = (text) => {
  results.push(text);
  console.log(`PASS: ${text}`);
};
async function target(action, extra = {}) {
  const token = crypto.randomUUID();
  await fs.writeFile(path.join(base, 'command.json'), JSON.stringify({ token, action, ...extra }));
  for (let attempt = 0; attempt < 100; attempt++) {
    try {
      const value = JSON.parse(await fs.readFile(path.join(base, 'state.json'), 'utf8'));
      if (value.token === token) {
        assert.equal(value.error, undefined, value.error);
        return value;
      }
    } catch (error) {
      if (error.code !== 'ENOENT' && !(error instanceof SyntaxError)) throw error;
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  throw Error(`Native QA target timed out: ${action}`);
}
const row = (id) => page.locator(`#clip-${id}`);
let originalClipboard;
const nav = (name) => page.locator('.sidebar').getByRole('button', { name });
async function createSnippet(title, content) {
  await nav(/^Snippets/).click();
  await page.getByRole('button', { name: 'Create snippet', exact: true }).click();
  await page.getByLabel('Title', { exact: true }).fill(title);
  await page.getByLabel('Content', { exact: true }).fill(content);
  await page.getByRole('dialog').getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  const saved = (await history()).items.find((item) => item.title === title);
  assert.ok(saved?.id, 'UI submission did not persist a clip');
  return saved;
}

try {
  await page.waitForFunction(() => !!window.__TAURI_INTERNALS__);
  const storage = await requireQaStorage(invoke, path.join(base, 'data'));
  assert.ok(
    path.resolve(storage.storage_path).startsWith(path.join(base, 'data') + path.sep),
    'Refusing to alter a non-QA database',
  );
  assert.equal((await history()).total, 0, 'Use a fresh isolated QA database');
  originalClipboard = await target('read');
  await invoke('pause_capture', { paused: true });
  await invoke('open_library');

  await nav('New collection').click();
  await page.getByLabel('Collection name', { exact: true }).fill('Operational collection');
  await page.getByRole('dialog').getByRole('button', { name: 'Save', exact: true }).click();
  await expect(nav('Operational collection')).toBeVisible();
  const collection = (await invoke('get_state')).collections.find(
    (item) => item.name === 'Operational collection',
  );
  assert.ok(collection?.id);
  pass('Collection created through the UI and persisted by native SQLite');

  const clip = await createSnippet('Operational reply', 'Operational search token first reply');
  await row(clip.id).click();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await page
    .getByLabel('Content', { exact: true })
    .fill('Operational edited reply\nSecond line retained');
  await page.getByRole('dialog').getByRole('button', { name: 'Save', exact: true }).click();
  await expect
    .poll(async () => (await invoke('get_clip', { id: clip.id })).content_text)
    .toBe('Operational edited reply\nSecond line retained');
  await page.getByRole('button', { name: 'Pin', exact: true }).click();
  await expect.poll(async () => (await invoke('get_clip', { id: clip.id })).pinned).toBe(true);
  await page.getByLabel('Clip collection', { exact: true }).selectOption(String(collection.id));
  await expect
    .poll(async () => (await invoke('get_clip', { id: clip.id })).collection_id)
    .toBe(collection.id);
  await nav(/^Pinned/).click();
  await expect(row(clip.id)).toBeVisible();
  pass('Snippet creation, content editing, pinning, Pinned view and collection assignment persist');

  await nav('Operational collection').click();
  await expect(row(clip.id)).toBeVisible();
  await page.getByRole('searchbox').fill('edited');
  await expect(row(clip.id)).toBeVisible();
  await expect.poll(async () => (await invoke('list_clips', { query: 'edited' })).total).toBe(1);
  await page.getByRole('searchbox').fill('absenttoken');
  await expect(page.getByRole('listbox').getByRole('option')).toHaveCount(0);
  await page.getByRole('searchbox').fill('');
  await expect(row(clip.id)).toBeVisible();
  await page.locator('.preview-more summary').click();
  await page.getByRole('button', { name: 'Rename', exact: true }).click();
  await page.getByLabel('Title', { exact: true }).fill('Operational renamed reply');
  await page.getByRole('dialog').getByRole('button', { name: 'Save', exact: true }).click();
  await expect
    .poll(async () => (await invoke('get_clip', { id: clip.id })).title)
    .toBe('Operational renamed reply');
  await page.getByRole('button', { name: 'Copy', exact: true }).click();
  await expect(page.getByRole('status').filter({ hasText: 'Copied to clipboard' })).toBeVisible();
  assert.equal(
    Buffer.from((await target('read')).text, 'base64')
      .toString('utf16le')
      .replace(/\0+$/, ''),
    'Operational edited reply\nSecond line retained',
  );
  pass(
    'FTS search, collection filtering, rename and Copy use real stored content and Windows clipboard',
  );

  await page.locator('.preview-more summary').click();
  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect.poll(async () => (await history()).total).toBe(0);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect.poll(async () => (await history()).total).toBe(1);
  pass('Delete and Undo update and restore the actual database record');

  const template = await createSnippet(
    'Operational template',
    'Hello {{client}}, operational template ready.',
  );
  await row(template.id).click();
  await page.getByRole('button', { name: 'Copy', exact: true }).click();
  await page.getByRole('dialog').getByLabel('client', { exact: true }).fill('Reviewer');
  await page.getByRole('button', { name: 'Copy snippet', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  assert.equal(
    Buffer.from((await target('read')).text, 'base64')
      .toString('utf16le')
      .replace(/\0+$/, ''),
    'Hello Reviewer, operational template ready.',
  );
  pass('Template fields expand before a real clipboard write');

  await invoke('pause_capture', { paused: false });
  await target('fixture_image', { seed: crypto.randomInt(65536) });
  await expect.poll(async () => (await invoke('list_clips', { kind: 'image' })).total).toBe(1);
  await invoke('pause_capture', { paused: true });
  await nav(/^All clips/).click();
  await page.getByRole('button', { name: 'Images', exact: true }).click();
  await expect(page.getByRole('listbox').getByRole('option')).toHaveCount(1);
  await page.getByRole('button', { name: 'Zoom image', exact: true }).click();
  await expect(page.getByRole('dialog').locator('img')).toBeVisible();
  await page.getByRole('button', { name: 'Close dialog', exact: true }).click();
  pass('Image clipboard capture, Images filter and original-image zoom work in the native WebView');

  await page.getByRole('button', { name: 'All', exact: true }).click();
  await row(clip.id).hover();
  await page.getByLabel('Select Operational renamed reply', { exact: true }).check();
  await row(template.id).hover();
  await page.getByLabel('Select Operational template', { exact: true }).check();
  await page.getByRole('button', { name: 'Merge selected clips', exact: true }).click();
  await page.getByRole('button', { name: 'Merge clips', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  assert.ok(
    (await history()).items.some((item) =>
      item.content_text?.includes('Second line retained\n\nHello {{client}}'),
    ),
  );
  pass('Bulk selection and merge create a real new clip while keeping originals');

  await nav('Settings').click();
  await page.getByRole('switch', { name: 'Sequential paste', exact: true }).click();
  await page.getByRole('button', { name: 'Save changes', exact: true }).click();
  await expect.poll(async () => (await invoke('get_state')).settings.sequential_paste).toBe(true);
  await page.getByRole('button', { name: 'Appearance', exact: true }).click();
  await page.getByRole('button', { name: 'Light', exact: true }).click();
  await page.getByRole('button', { name: 'Save changes', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await nav('Settings').click();
  await page.getByRole('button', { name: 'Privacy', exact: true }).click();
  const encryption = (await invoke('get_state')).encryption;
  if (!encryption.available)
    await expect(
      page.getByRole('button', { name: 'Enable encryption', exact: true }),
    ).toBeDisabled();
  await page.getByRole('button', { name: 'About & updates', exact: true }).click();
  await expect(
    page.getByRole('button', { name: 'Updates not configured', exact: true }),
  ).toBeDisabled();
  await expect(page.getByText('Version 3.0.0', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Storage & backups', exact: true }).click();
  await expect(page.locator('.storage-path')).toHaveText(storage.storage_path);
  const actualStorage = await invoke('storage_info');
  assert.ok(actualStorage.total_size_bytes > 0 && actualStorage.total_clips >= 4);
  await page.getByRole('button', { name: 'Clean up now', exact: true }).click();
  await expect(
    page.getByRole('status').filter({ hasText: 'Storage cleanup complete' }),
  ).toBeVisible();
  pass(
    'Settings persist across WebView reload; version, storage, cleanup and capability states come from native services',
  );

  for (const location of Object.values(actualStorage.folders)) {
    assert.ok(path.resolve(location).startsWith(path.resolve(storage.storage_path) + path.sep));
    assert.ok((await fs.stat(location)).isDirectory());
  }
  assert.ok(
    (await fs.stat(path.join(actualStorage.folders.cache, 'webview', 'EBWebView'))).isDirectory(),
  );
  const readable = await invoke('export_readable_history', { open: false });
  assert.equal(readable.exported, actualStorage.total_clips);
  assert.equal(
    path.resolve(readable.path),
    path.join(path.resolve(storage.storage_path), 'history', 'index.html'),
  );
  const reportBrowser = await chromium.launch({
    executablePath:
      process.env.CHROME_PATH || 'C:/Program Files/Google/Chrome/Application/chrome.exe',
    headless: true,
  });
  try {
    const reportPage = await reportBrowser.newPage({ viewport: { width: 1000, height: 800 } });
    await reportPage.goto(pathToFileURL(readable.path).href);
    await expect(reportPage.locator('.clip')).toHaveCount(readable.exported);
    await reportPage
      .getByRole('searchbox', { name: 'Search history', exact: true })
      .fill('Operational renamed reply');
    await expect(reportPage.locator('.clip:visible')).toHaveCount(1);
    await reportPage.getByRole('searchbox').fill('');
    await reportPage.getByLabel('Content type', { exact: true }).selectOption('image');
    await expect(reportPage.locator('.clip:visible')).toHaveCount(1);
    await expect
      .poll(() =>
        reportPage
          .locator('.clip:visible img')
          .evaluate((image) => image.complete && image.naturalWidth > 0),
      )
      .toBe(true);
    await reportPage.getByLabel('Content type', { exact: true }).selectOption('all');
    await expect(reportPage.locator('.clip:visible')).toHaveCount(readable.exported);
    await reportPage.screenshot({ path: path.join(base, 'readable-history.png') });
  } finally {
    await reportBrowser.close();
  }
  pass(
    'One data root contains settings, cache, images and backups; the real exported history is date-arranged, searchable and shows original images offline',
  );

  await invoke('save_settings', { settings: { theme: 'dark', sequential_paste: false } });
  await invoke('open_library');
  await page.getByRole('button', { name: 'Back to library', exact: true }).click();
  await page.getByRole('button', { name: 'All', exact: true }).click();
  await target('clear');
  assert.equal((await target('focus')).foreground_matches, true);
  await target('hotkey');
  await expect(quick.getByRole('searchbox')).toBeVisible();
  await quick.getByRole('searchbox').fill('Operational renamed reply');
  await expect(quick.getByRole('listbox').getByRole('option')).toHaveCount(1);
  await quick.getByRole('listbox').getByRole('option').click();
  await expect
    .poll(async () => (await target('read')).editor_text)
    .toBe('Operational edited reply\nSecond line retained');
  assert.equal(
    await quick.getByText('Paste shortcut sent to target application', { exact: true }).count(),
    0,
  );
  pass(
    'Single-click quick paste inserts the exact saved clip into a separate native editor without a success popup',
  );

  await invoke('open_library');
  await page.screenshot({ path: path.join(base, 'native-library.png') });
  await fs.writeFile(
    path.join(base, 'results.json'),
    JSON.stringify(
      {
        source: 'Real Tauri IPC, SQLite and Win32 clipboard; isolated .artifacts data only',
        timestamp: new Date().toISOString(),
        results,
      },
      null,
      2,
    ),
  );
} catch (error) {
  await page.screenshot({ path: path.join(base, 'failure.png') }).catch(() => {});
  await fs.writeFile(
    path.join(base, 'failure.json'),
    JSON.stringify({ results, error: String(error) }, null, 2),
  );
  throw error;
} finally {
  if (originalClipboard) {
    const values = [];
    for (const [name, format] of Object.entries({
      text: 13,
      files_raw: 15,
      ...originalClipboard.formats,
    })) {
      if (originalClipboard[name]) values.push([format, originalClipboard[name]]);
    }
    await target('publish', { values });
  }
  await browser.close();
}
