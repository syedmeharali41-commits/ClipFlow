# ClipFlow

<img src="assets/brand/clipflow-icon.png" alt="ClipFlow logo" width="96" height="96" />

[![Checks](https://github.com/buildwithmehar/ClipFlow/actions/workflows/ci.yml/badge.svg)](https://github.com/buildwithmehar/ClipFlow/actions/workflows/ci.yml)

A private Windows clipboard and snippets workspace built with Tauri 2, Rust, React and SQLite. It keeps text, images, links and reusable snippets in a searchable local library, with a compact keyboard-driven quick-paste window.

![ClipFlow library on Windows](docs/screenshots/native-current-library.png)

_Actual Windows app, rendered with isolated QA clipboard records._

## Download for Windows

[Download ClipFlow 3.0.0 setup (.exe, x64)](https://github.com/buildwithmehar/ClipFlow/releases/download/v3.0.0/ClipFlow_3.0.0_x64-setup.exe) · [Release notes and SHA-256 checksum](https://github.com/buildwithmehar/ClipFlow/releases/tag/v3.0.0)

Run the setup wizard to install ClipFlow for your Windows account. The packaged app includes SQLCipher support; database encryption is enabled separately in Privacy settings. The installer is unsigned. Updates are currently installed manually from Releases.

Uninstall through Windows Settings → Apps. History is kept unless you select **Delete the application data** in the uninstaller. See [storage and uninstall details](docs/07-data-storage.md).

## Run

Install Node.js >=22.12, stable Rust MSVC, Visual Studio C++ build tools, a Windows SDK, and WebView2. Node is a build dependency; the packaged application has no Electron or Node runtime.

```powershell
npm ci
npm run tauri dev -- -- --show
```

Alt+V opens quick paste. The application starts in the tray by default; click the tray icon for Library. `--show` overrides start-minimized. Closing Library hides to the tray unless changed in General settings. Quit is in the tray menu.

On this development machine, local Rust/SDK/Perl tools live under ignored `.tools`. Load their session-local environment before building:

```powershell
. .\scripts\dev-env.ps1
npm run tauri dev -- -- --show
```

If an old npm fails resolving peers, use `npx --yes npm@12.2.1 ci`. If npm12 reports a blocked esbuild installation script, run `node node_modules/esbuild/install.js`.

## Build

```powershell
npm run build
npm run tauri build -- --bundles nsis,msi
```

Installers go to `src-tauri/target/release/bundle/`. Production embeds the frontend; no development server is needed.

For optional SQLCipher support (native build also needs Perl and OpenSSL prerequisites):

```powershell
npm run tauri build -- --features encryption --bundles nsis,msi
```

Privacy settings show actual encryption availability/state. The feature encrypts the active SQLite database and keeps its key in the OS credential store. Images, preserved original migration/import files and JSON/ZIP exports remain outside this scope. Keep backups private and retain the key while encrypted databases/backups need it.

Build with this feature when distributing installers that support encryption. Encryption itself remains an explicit user setting. Installer binaries belong in GitHub Releases or CI artifacts, not in the source tree.

## Features

- Event-based Windows text, HTML/RTF, image and file-list capture; URL/code classification, SHA-256 dedupe and real source metadata.
- FTS5 search, type/date/source/collection filters, date groups, sorting and virtual lists.
- Collections, reusable snippets with named placeholders, edit/rename, bulk select, merge, pin, delete/undo.
- Quick paste to the previous app; copy-only, original/plain formats and paste followed by Enter.
- Shared sequential paste queue, configurable shortcut, pause, ignored apps/regex, item-size and sensitive-content rules.
- Count/age retention, storage breakdown/cleanup, protected pinned clips/snippets.
- JSON/ZIP backups with images, guarded legacy import and backed-up migration of the known SQLite schema.
- Real autostart, single instance, tray, remembered windows, theme, density and font preferences.
- Optional link title/favicon lookup and manually requested signed updates. No telemetry. Link lookup defaults off; updates require a distributor's trusted HTTPS endpoint and signing public key.

## Shortcuts

| Keys       | Behavior                                                                                                       |
| ---------- | -------------------------------------------------------------------------------------------------------------- |
| Alt+V      | Global quick paste; configurable.                                                                              |
| Ctrl+K     | Search.                                                                                                        |
| Up/Down    | List selection.                                                                                                |
| Enter      | Paste selected clip or next queued clip.                                                                       |
| Ctrl+Enter | Copy selected clip.                                                                                            |
| Alt+1…9    | Paste the 1st…9th recent clip directly into the active app. When quick paste is open, use its current results. |
| P / Delete | Pin/delete while list is focused.                                                                              |
| Escape     | Close dialog/menu, clear selection/search, then hide quick paste.                                              |

Digits typed in search do not paste. Editor key behavior is preserved.

## Storage and migration

Windows data: `%LOCALAPPDATA%\ClipFlow`. The database, images, backups, readable history, settings and WebView cache now share this root. SQLite stays at `data\clipboard.db`, preserving existing history. Settings → Storage & backups provides the folder layout, Open folder, Export readable history and Windows uninstall settings. See [Data storage and uninstall behavior](docs/07-data-storage.md).

The supplied checkout already used Tauri. Disconnected Electron hooks were removed; original Electron main/preload and representative persisted data were absent. The importer supports documented JSON envelopes/aliases and the known SQLite schema. It rejects unknown formats while preserving originals; it cannot certify unknown Electron binary/localStorage encodings.

Imports retain this installation's updater trust, hotkey, autostart, paused state and explicit network opt-in. Portable appearance/storage/capture preferences can be restored.

## Checks

```powershell
npm run format:check
npm run test:qa-safety
npm test
npm run build
npx playwright install chromium
npm run test:ui
cargo test --manifest-path src-tauri/Cargo.toml --lib
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml --lib --features encryption
cargo test --manifest-path src-tauri/Cargo.toml --lib benchmark_50k_fts_search -- --ignored --nocapture
```

Set `CHROME_PATH` to installed Chrome to use it instead of downloading Chromium.

`npm run dev` opens an empty browser shell with native-unavailable feedback. All app data and actions require the real Tauri backend. There is no demo mode, seeded clipboard history, simulated storage, or success fallback, including when `?demo=1` is supplied. UI integration checks run against an isolated native app; test data stays under `.artifacts`.

## Documentation

- [Migration audit](docs/00-migration-audit.md)
- [Implementation contract](docs/01-implementation-plan.md)
- [Persistence and encryption](docs/02-persistence.md)
- [Native capture/paste](docs/03-native.md)
- [Architecture](docs/04-architecture.md)
- [QA evidence](docs/05-qa.md)
- [Complete feature list](docs/FEATURES.md)
- [Functional audit and real native workflow verification](docs/06-functional-audit.md)
- [Data folder, readable history, speed and uninstall](docs/07-data-storage.md)
- [UI screenshots](docs/screenshots/)

Windows implements native capture/paste. Other platforms have compile gates and explicit unsupported-operation errors; use the CI matrix to verify builds rather than assuming native parity.

## Contributing and security

See [CONTRIBUTING.md](CONTRIBUTING.md) for development checks and isolated native QA. Report vulnerabilities using the process in [SECURITY.md](SECURITY.md); never post personal clipboard data in public issues.

## License

ClipFlow's original source is licensed under the [MIT License](LICENSE), copyright 2026 Mehar Ali. Third-party dependencies and bundled components retain their own licenses and notices.
