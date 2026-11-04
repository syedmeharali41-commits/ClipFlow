# Contributing

ClipFlow is a Windows-first desktop clipboard manager. Keep changes focused and preserve existing clipboard history, formatting, pinned items and snippets.

## Development

Use Node.js 22.12 or newer, npm 12.2.1, stable Rust MSVC, Visual Studio C++ build tools, a Windows SDK and WebView2.

```powershell
npm ci
npm run tauri dev -- -- --show
```

If npm blocks esbuild's install script, run `node node_modules/esbuild/install.js`. Optional SQLCipher builds use `--features encryption` and require the native crypto prerequisites described in the README.

The frontend is TypeScript/React; native clipboard and persistence live in `src-tauri/src`. Rust database responsibilities are separated into capture, query, mapping, maintenance, schema and encryption modules. Keep native I/O out of React components and use the shared IPC adapter.

## Checks

```powershell
npm run format
npm run check
npm test
npm run test:qa-safety
npm run build
npx playwright install chromium
npm run test:ui
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

Run the Rust checks with `--features encryption` when changing encrypted storage. Interactive native QA needs Python with Tkinter; the formats helper also needs `python -m pip install -r requirements-dev.txt`. Python is only a test dependency, not part of the installed app.

Never run mutation tests against everyday clipboard history. Debug builds support `CLIPFLOW_DATA_DIR`; select a fresh directory under `.artifacts`. Native smoke scripts validate the actual native storage path before changing data. See [functional QA](docs/06-functional-audit.md) for setup.

## Pull requests

Describe the behavior changed and the checks actually run. Add a regression test for changes to clipboard formats, paste targeting, data migration or query ordering. Keep unrelated formatting or refactors in their own commits where practical.

Commit real changes with accurate present-day authorship and messages. Do not rewrite shared history to inflate activity or invent test results.

## Files to keep private

Do not commit clipboard databases, user images, keys, `.env` files, local toolchains, installers, browser profiles or raw logs. Build output and private QA runs belong in ignored directories. Published QA summaries must redact personal filesystem paths and user content while retaining measured values and stated limitations.
