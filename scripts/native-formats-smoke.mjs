import { requireQaStorage } from './lib/qa-storage.mjs';
// Tests an actual isolated Tauri process, Win32 clipboard and two real WebViews.
import { chromium } from '@playwright/test';
import fs from 'node:fs/promises';
import path from 'node:path';
import assert from 'node:assert/strict';
import crypto from 'node:crypto';

const base = path.resolve('.artifacts/native-formats');
await fs.mkdir(base, { recursive: true });
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
async function target(action, extra = {}) {
  const token = crypto.randomUUID();
  await fs.writeFile(path.join(base, 'command.json'), JSON.stringify({ token, action, ...extra }));
  for (let i = 0; i < 80; i++) {
    try {
      const state = JSON.parse(await fs.readFile(path.join(base, 'state.json'), 'utf8'));
      if (state.token === token) {
        assert.equal(state.error, undefined, state.error);
        return state;
      }
    } catch (error) {
      if (error.code !== 'ENOENT' && !(error instanceof SyntaxError)) throw error;
    }
    await sleep(100);
  }
  throw new Error(`Target timeout: ${action}`);
}
const browser = await chromium.connectOverCDP('http://127.0.0.1:9229');
const pages = browser.contexts().flatMap((context) => context.pages());
const page = pages.find((p) => !p.url().includes('window=quickpaste'));
const quick = pages.find((p) => p.url().includes('window=quickpaste'));
assert.ok(page && quick, 'Both actual native WebViews required');
const on =
  (view) =>
  (op, payload = {}) =>
    view.evaluate(
      ({ op, payload }) => window.__TAURI_INTERNALS__.invoke('execute_command', { op, payload }),
      { op, payload },
    );
const invoke = on(page),
  quickInvoke = on(quick);
const diagnosticPause = process.env.CLIPFLOW_QA_PAUSE_COPY === '1';
async function copy(viewInvoke, op, payload) {
  if (diagnosticPause) await invoke('pause_capture', { paused: true });
  try {
    return await viewInvoke(op, payload);
  } finally {
    if (diagnosticPause) await invoke('pause_capture', { paused: false });
  }
}
const results = [],
  clipIds = [];
await requireQaStorage(invoke, path.resolve('.artifacts/native-smoke/data'));
const initial = await invoke('get_state');
const initialQueue = await invoke('get_queue');
const marker = `NativeFormatsQA-${crypto.randomUUID()}`;
let failure;
const b64 = (value) => Buffer.from(value).toString('base64');
const unicode = (value) => Buffer.from(value + '\0', 'utf16le');
async function publish(values) {
  return target('publish', { values: values.map(([fmt, value]) => [fmt, b64(value)]) });
}
async function captured(predicate, query = '') {
  for (let i = 0; i < 80; i++) {
    const value = await invoke('list_clips', { query, limit: 100 });
    const found = value.items.find(predicate);
    if (found) {
      clipIds.push(found.id);
      return found;
    }
    await sleep(100);
  }
  throw new Error(`Capture timeout: ${query}`);
}
const check = async (name, fn) => {
  const started = Date.now();
  try {
    const evidence = await fn();
    results.push({ name, status: 'PASS', elapsed_ms: Date.now() - started, evidence });
  } catch (error) {
    results.push({ name, status: 'FAIL', error: String(error.stack || error) });
    failure ||= error;
  }
};
try {
  await invoke('hide_quickpaste');
  await invoke('pause_capture', { paused: false });
  const { formats } = await target('read');
  const richText = `${marker} rich café`;
  let rich;
  await check('Win32 text + CF_HTML + RTF capture and original-format copy', async () => {
    const fragment = `<b>${richText}</b>`;
    const html = `<html><head><style>b{color:red}</style></head><body><!--StartFragment-->${fragment}<!--EndFragment--></body></html>`;
    const template =
      'Version:1.0\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n';
    const start = Buffer.byteLength(template);
    const fragmentStart = start + Buffer.byteLength(html.slice(0, html.indexOf(fragment)));
    const header = template
      .replace(/StartHTML:\d+/, `StartHTML:${String(start).padStart(10, '0')}`)
      .replace(
        /EndHTML:\d+/,
        `EndHTML:${String(start + Buffer.byteLength(html)).padStart(10, '0')}`,
      )
      .replace(/StartFragment:\d+/, `StartFragment:${String(fragmentStart).padStart(10, '0')}`)
      .replace(
        /EndFragment:\d+/,
        `EndFragment:${String(fragmentStart + Buffer.byteLength(fragment)).padStart(10, '0')}`,
      );
    const rtf = Buffer.from(`{\\rtf1\\ansi ${marker} \\b rich\\b0 caf\\'e9}`, 'latin1');
    await publish([
      [13, unicode(richText)],
      [formats['HTML Format'], Buffer.from(header + html + '\0')],
      [formats['Rich Text Format'], Buffer.concat([rtf, Buffer.from([0])])],
    ]);
    rich = await captured((c) => c.content_text === richText, marker);
    assert.ok(rich.content_html.includes('<style>b{color:red}</style>'));
    assert.equal(rich.content_rtf, rtf.toString('latin1'));
    await copy(invoke, 'copy_clip', { id: rich.id });
    const actual = await target('read');
    assert.equal(
      Buffer.from(actual.text, 'base64').toString('utf16le').replace(/\0+$/, ''),
      richText,
    );
    assert.deepEqual(
      Buffer.from(actual['Rich Text Format'], 'base64').subarray(0, rtf.length),
      rtf,
    );
    const copiedHtml = Buffer.from(actual['HTML Format'], 'base64');
    const offsets = Object.fromEntries(
      [
        ...copiedHtml.toString().matchAll(/(StartHTML|EndHTML|StartFragment|EndFragment):(\d+)/g),
      ].map((m) => [m[1], Number(m[2])]),
    );
    assert.equal(
      copiedHtml.subarray(offsets.StartFragment, offsets.EndFragment).toString(),
      fragment,
    );
    assert.ok(
      copiedHtml
        .subarray(offsets.StartHTML, offsets.EndHTML)
        .toString()
        .includes('<style>b{color:red}</style>'),
    );
    return { id: rich.id, multibyte_fragment: fragment, rtf_bytes: rtf.length, offsets };
  });
  await check(
    'Real PNG capture and original copy retain dimensions and all RGBA pixels',
    async () => {
      const before = new Set((await invoke('list_clips', { limit: 100 })).items.map((c) => c.id));
      const fixture = await target('fixture_image', { seed: crypto.randomInt(0x1000000) });
      const image = await captured((c) => c.kind === 'image' && !before.has(c.id));
      assert.equal(image.width, 13);
      assert.equal(image.height, 9);
      assert.ok(image.thumbnail.startsWith('data:image/png;base64,'));
      const expectedData = path.resolve(
        process.env.CLIPFLOW_QA_DATA_DIR || '.artifacts/native-smoke/data',
      );
      assert.ok(
        expectedData.startsWith(path.resolve('.artifacts') + path.sep),
        'QA data must remain under .artifacts',
      );
      assert.ok(path.resolve(image.image_path).startsWith(expectedData + path.sep));
      await copy(invoke, 'copy_clip', { id: image.id });
      const actual = await target('read');
      assert.deepEqual(actual.image, fixture.image);
      return { id: image.id, ...actual.image, managed_path: image.image_path };
    },
  );
  await check('CF_HDROP two local files including Unicode capture and copied paths', async () => {
    const files = [path.join(base, `${marker}.txt`), path.join(base, `${marker}-日本語.txt`)];
    await Promise.all(files.map((file, i) => fs.writeFile(file, `Local fixture ${i}`)));
    const header = Buffer.alloc(20);
    header.writeUInt32LE(20, 0);
    header.writeUInt32LE(1, 16);
    const hdrop = Buffer.concat([header, Buffer.from(files.join('\0') + '\0\0', 'utf16le')]);
    await publish([[15, hdrop]]);
    const clip = await captured((c) => c.kind === 'files' && c.files?.includes(files[1]));
    assert.deepEqual(clip.files, files);
    await copy(invoke, 'copy_clip', { id: clip.id });
    const actual = Buffer.from((await target('read')).files_raw, 'base64');
    assert.equal(actual.readUInt32LE(16), 1);
    const paths = actual
      .subarray(actual.readUInt32LE(0))
      .toString('utf16le')
      .replace(/\0+$/, '')
      .split('\0');
    assert.deepEqual(paths, files);
    return { id: clip.id, paths };
  });
  let code, link;
  await check('Native local-only link and code classification', async () => {
    const url = `https://example.invalid/${marker}`;
    await publish([[13, unicode(url)]]);
    link = await captured((c) => c.content_text === url, marker);
    assert.equal(link.kind, 'link');
    const source = `function ${marker.replaceAll('-', '_')}() {\n  return 42;\n}`;
    await publish([[13, unicode(source)]]);
    code = await captured((c) => c.content_text === source, marker);
    assert.equal(code.kind, 'code');
    return {
      link_id: link.id,
      code_id: code.id,
      metadata_network_enabled: initial.settings.link_metadata,
    };
  });
  await check(
    'Both WebViews share queue; copy/direct paste preserve it; queued paste consumes once; stale head rejects before clipboard write',
    async () => {
      const ids = [Number(rich.id), Number(code.id)];
      await invoke('set_queue', { ids });
      assert.deepEqual((await quickInvoke('get_queue')).ids.map(Number), ids);
      await copy(quickInvoke, 'copy_clip', { id: code.id });
      assert.deepEqual((await invoke('get_queue')).ids.map(Number), ids);
      await target('clear');
      assert.equal((await target('focus')).foreground_matches, true);
      await invoke('show_quickpaste');
      await copy(quickInvoke, 'paste_clip', { id: rich.id, mode: 'plain' });
      assert.deepEqual((await quickInvoke('get_queue')).ids.map(Number), ids);
      await sleep(300);
      assert.equal((await target('read')).editor_text, richText);
      // Clear the editor and reacquire the external foreground before queued paste.
      await target('clear');
      await copy(quickInvoke, 'paste_clip', {
        id: rich.id,
        mode: 'plain',
        expected_queue_head: ids[0],
      });
      await sleep(300);
      const state = JSON.parse(await fs.readFile(path.join(base, 'state.json'), 'utf8'));
      assert.equal(
        state.editor_text,
        richText,
        'queued shortcut must insert exactly once in external editor',
      );
      assert.deepEqual((await invoke('get_queue')).ids.map(Number), [ids[1]]);
      const before = await target('read');
      await assert.rejects(
        quickInvoke('paste_clip', { id: rich.id, mode: 'plain', expected_queue_head: ids[0] }),
        /queue|head|changed/i,
      );
      const after = await target('read');
      assert.equal(after.text, before.text, 'stale queue request changed clipboard text bytes');
      assert.equal(
        after.sequence,
        before.sequence,
        'stale queue request advanced OS clipboard sequence',
      );
      assert.equal(after.editor_text, richText);
      assert.deepEqual((await quickInvoke('get_queue')).ids.map(Number), [ids[1]]);
      return { original_ids: ids, final_ids: [ids[1]], exact_external_text: richText };
    },
  );
  await check(
    'Actual isolated database encryption toggles with stable clip retrieval',
    async () => {
      if (!initial.encryption.available) {
        await assert.rejects(
          invoke('set_encryption', { enabled: true }),
          /feature|SQLCipher|requires/i,
        );
        return { capability: 'unavailable; explicit capability rejection verified' };
      }
      await invoke('pause_capture', { paused: true });
      for (const enabled of [true, false, true, initial.encryption.enabled]) {
        await invoke('set_encryption', { enabled });
        assert.equal((await invoke('get_state')).encryption.enabled, enabled);
        assert.equal((await invoke('get_clip', { id: rich.id })).content_text, richText);
      }
      return {
        available: true,
        toggles: [true, false, true, initial.encryption.enabled],
        restored_enabled: initial.encryption.enabled,
      };
    },
  );
} catch (error) {
  failure = error;
} finally {
  const restore = [];
  for (const [name, operation] of [
    ['queue', () => invoke('set_queue', { ids: initialQueue.ids })],
    [
      'encryption',
      async () => {
        if (initial.encryption.available)
          await invoke('set_encryption', { enabled: initial.encryption.enabled });
      },
    ],
    ['capture_paused', () => invoke('pause_capture', { paused: initial.capture_paused })],
  ]) {
    try {
      await operation();
      restore.push({ name, status: 'PASS' });
    } catch (error) {
      restore.push({ name, status: 'FAIL', error: String(error) });
      failure ||= error;
    }
  }
  await fs.writeFile(
    path.join(base, diagnosticPause ? 'results-paused-copy-diagnostic.json' : 'results.json'),
    JSON.stringify(
      {
        source:
          'Actual Tauri app Win32 clipboard and CDP WebViews; locally generated fixtures only',
        capture_paused_during_copy_diagnostic: diagnosticPause,
        timestamp: new Date().toISOString(),
        results,
        restored: restore,
        fixture_clip_ids: clipIds,
      },
      null,
      2,
    ),
  );
  await browser.close();
}
console.log(JSON.stringify({ results, failure: failure ? String(failure) : null }, null, 2));
if (failure) process.exitCode = 1;
