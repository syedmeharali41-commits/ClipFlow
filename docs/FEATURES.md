# ClipFlow 3 feature list

Implemented in the Tauri/Rust rebuild. See [QA evidence](05-qa.md) for tested scope and remaining acceptance limits.

## Capture

- [x] Event-driven Windows clipboard monitoring; text, HTML/RTF, PNG/DIB images and file lists.
- [x] Local text/link/code/image/files classification and useful automatic titles.
- [x] SHA-256 deduplication; recopy updates history while preserving user organization.
- [x] Actual source application name/icon/window title and image dimensions.
- [x] Pause/resume, ignored applications, regex exclusions, size limits and sensitive-content heuristics.
- [x] Explicit opt-in link title/favicon lookup; disabled by default.

## Workspace

- [x] Graphite + Mint, Warm Light and system theme; persistent density/font preferences.
- [x] Three-column Library and separate compact quick-paste window.
- [x] SQLite FTS5, highlighted matches, type/date/source/collection filters and sorting.
- [x] Virtualized, paged history with date grouping; verified against10,001 records.
- [x] Pinning, editable snippets and named placeholder forms.
- [x] Collection create/rename/delete, moving clips and actual Windows drag/drop.
- [x] Full text, sanitized rich text, syntax-highlighted code, zoomable images, links and file previews.
- [x] Rename/edit, multi-select, merge, delete and undo.
- [x] Keyboard navigation, search shortcut, focus rings, loading/empty/error states and reduced motion.

## Paste and desktop

- [x] Configurable global Alt+V with registration errors surfaced.
- [x] Global Alt+1…9 direct recent-clip paste; filtered results while the popup is open. Enter paste, Ctrl+Enter copy, Escape close.
- [x] Previous-window HWND/PID focus restoration and real SendInput paste.
- [x] Original format, plain text and paste followed by Enter.
- [x] One shared sequential queue across windows; atomic head validation and successful-paste consumption.
- [x] Tray menu, pause control, single instance, autostart, start minimized and close-to-tray.
- [x] Remembered window state, native titlebar controls and theme synchronization.

## Data and privacy

- [x] Count/age retention protecting pins/snippets; storage breakdown and cleanup.
- [x] JSON and ZIP backups including image assets; guarded transactional restore.
- [x] Backed-up migration of the supplied old SQLite schema; known JSON aliases.
- [x] Optional real SQLCipher database encryption and OS credential-store key.
- [x] Local processing, no telemetry, sanitized offline previews and explicit network opt-ins.
- [x] Configurable signed-updater check/install/restart; requires distributor endpoint and public key.
- [x] Windows NSIS/MSI packaging with bundled frontend and no Node/Electron runtime.

## Acceptance limits

- Unknown original Electron binary/localStorage formats cannot be certified without representative inputs; unsupported inputs are preserved and rejected.
- Windows native operations are implemented and exercised. macOS/Linux native parity is not claimed; compile CI is configured and must run on those hosts.
- Encryption covers the active database. Images and retained/exported backups remain outside that scope.
- Release signing/updater infrastructure is supplied by the distributor. No update server/key was provided in this workspace.
- Performance is measured in the QA report; broad search P95 is slightly above50ms, and RAM/start targets require their own whole-process measurements.
