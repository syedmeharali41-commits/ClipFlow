import { spawnSync } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '..');
const result = spawnSync(
  process.execPath,
  [
    path.join(root, 'node_modules/@tauri-apps/cli/tauri.js'),
    'icon',
    'assets/brand/clipflow-icon.png',
    '--output',
    'src-tauri/icons',
  ],
  { cwd: root, stdio: 'inherit', windowsHide: true },
);
if (result.error) throw result.error;
if (result.status !== 0) process.exit(result.status || 1);
await fs.mkdir(path.join(root, 'src/assets'), { recursive: true });
await fs.mkdir(path.join(root, 'public'), { recursive: true });
await fs.copyFile(
  path.join(root, 'src-tauri/icons/128x128.png'),
  path.join(root, 'src/assets/clipflow-logo.png'),
);
await fs.copyFile(
  path.join(root, 'src-tauri/icons/32x32.png'),
  path.join(root, 'public/favicon.png'),
);
