import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';
import { isWithin, requireQaStorage } from '../scripts/lib/qa-storage.mjs';

test('QA containment rejects sibling-prefix and parent traversal paths', () => {
  const root = path.resolve('.artifacts/native-test');
  assert.equal(isWithin(root, path.join(root, 'data')), true);
  assert.equal(isWithin(root, `${root}-personal`), false);
  assert.equal(isWithin(root, path.join(root, '..', 'personal')), false);
});

test('native guard reads the actual storage path before permitting test mutations', async () => {
  await fs.mkdir('.artifacts', { recursive: true });
  const base = await fs.mkdtemp(path.resolve('.artifacts/guard-'));
  const data = path.join(base, 'data');
  await fs.mkdir(data);
  try {
    const allowed = await requireQaStorage(async () => ({ storage_path: data }), base);
    assert.equal(allowed.storage_path, data);
    await assert.rejects(
      requireQaStorage(async () => ({ storage_path: process.cwd() }), base),
      /Refusing/,
    );
    await assert.rejects(
      requireQaStorage(async () => ({}), base),
      /missing/,
    );
    await assert.rejects(
      requireQaStorage(async () => ({ storage_path: data }), '.artifacts'),
      /child/,
    );
  } finally {
    // base is the exact directory returned by mkdtemp beneath the checked workspace root.
    assert.ok(isWithin(path.resolve('.artifacts'), base));
    await fs.rm(base, { recursive: true });
  }
});
