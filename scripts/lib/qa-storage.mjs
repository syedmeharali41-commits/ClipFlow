import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';

export function isWithin(root, candidate) {
  const relative = path.relative(root, candidate);
  return (
    relative === '' ||
    (!relative.startsWith(`..${path.sep}`) && relative !== '..' && !path.isAbsolute(relative))
  );
}

/** Refuse mutations unless the actual native database is inside this test's QA directory. */
export async function requireQaStorage(invoke, expectedDirectory) {
  const artifacts = await fs.realpath(path.resolve('.artifacts'));
  const expected = await fs.realpath(path.resolve(expectedDirectory));
  assert.ok(
    expected !== artifacts && isWithin(artifacts, expected),
    'QA directory must be a child of .artifacts',
  );
  const storage = await invoke('storage_info');
  assert.equal(typeof storage.storage_path, 'string', 'Native storage path is missing');
  const actual = await fs.realpath(storage.storage_path);
  assert.ok(
    isWithin(expected, actual),
    'Refusing to mutate a database outside the expected QA directory',
  );
  return storage;
}
