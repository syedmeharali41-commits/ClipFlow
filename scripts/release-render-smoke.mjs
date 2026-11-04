import { chromium } from '@playwright/test';
import fs from 'node:fs/promises';
import assert from 'node:assert/strict';
import path from 'node:path';
const root = process.env.CLIPFLOW_RELEASE_QA_ROOT || path.resolve('.artifacts/release-smoke');
const launch = JSON.parse(
  (await fs.readFile(path.join(root, 'launch.json'), 'utf8')).replace(/^\uFEFF/, ''),
);
let browser;
for (let i = 0; i < 60; i++) {
  try {
    browser = await chromium.connectOverCDP('http://127.0.0.1:9229');
    break;
  } catch {
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
}
assert.ok(browser, 'Release WebView debugging endpoint unavailable');
try {
  const page = browser
    .contexts()
    .flatMap((c) => c.pages())
    .find((p) => !p.url().includes('window=quickpaste'));
  await page.waitForFunction(
    () =>
      !!window.__TAURI_INTERNALS__ &&
      !!document.querySelector('.list-status') &&
      document.querySelector('[data-clip-list]')?.getAttribute('aria-busy') === 'false',
  );
  await page.waitForFunction(() =>
    performance.getEntriesByType('paint').some((entry) => entry.name === 'first-contentful-paint'),
  );
  const result = await page.evaluate(async () => ({
    state: await window.__TAURI_INTERNALS__.invoke('execute_command', {
      op: 'get_state',
      payload: {},
    }),
    origin: location.origin,
    timeOrigin: performance.timeOrigin,
    paint: performance
      .getEntriesByType('paint')
      .map((n) => ({ name: n.name, startTime: n.startTime })),
    timing: performance.getEntriesByType('navigation').map((n) => ({
      domContentLoadedMs: n.domContentLoadedEventEnd,
      loadEventMs: n.loadEventEnd,
    })),
    body: document.body.innerText,
  }));
  assert.equal(
    result.state.counts.all,
    0,
    'Release QA isolation failed: expected an empty new database',
  );
  assert.ok(!result.body.includes('Development fixture'));
  // The clock combines an OS launch timestamp with CDP observation. It includes
  // Node startup/attachment overhead; it is an upper bound, not a cold-start SLA.
  const observedSinceStartMs =
    Date.now() - (await fs.stat(path.join(root, 'launch.json'))).mtimeMs + launch.visibleWindowMs;
  const firstContent = result.paint.find((entry) => entry.name === 'first-contentful-paint');
  const output = {
    status: 'PASS',
    origin: result.origin,
    actualNativeGateway: true,
    emptyIsolatedHistory: true,
    webviewNavigation: result.timing,
    firstContentfulPaintSinceProcessStartMs:
      firstContent && launch.processStartedUnixMs
        ? result.timeOrigin + firstContent.startTime - launch.processStartedUnixMs
        : null,
    observedReadinessUpperBoundMs: observedSinceStartMs,
    caveat:
      'CDP observed readiness includes Node/attachment overhead; paint aligns WebView and process wall clocks; OS caches not flushed',
  };
  await fs.writeFile(path.join(root, 'render-results.json'), JSON.stringify(output, null, 2));
  console.log(output);
} finally {
  await browser.close();
}
