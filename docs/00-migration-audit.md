# ClipFlow migration audit — 2026-11-02

## Actual baseline

The delivered source already uses Tauri 2, React 18, TypeScript, Vite and a Rust/Win32 backend. No Electron package, main process, preload script or original Electron persistence implementation is supplied. Electron hooks/settings/components remain in `src/hooks` and `src/features`, reference an absent `window.electronAPI`, import missing types/dependencies and are disconnected from `App.tsx`. The prompt's claim of an entirely Electron app is inaccurate for this checkout.

## Features to preserve

- Event-based Windows text/image capture with source executable, timestamps and thumbnails.
- SQLite WAL metadata: old table `clips(id, clip_type, preview, full_text, file_path, thumbnail, char_count, word_count, file_size, source_app, pinned, created_at)`.
- Persistent images in `%LOCALAPPDATA%/ClipFlow/images/YYYY-MM/`; database `%LOCALAPPDATA%/ClipFlow/data/clipboard.db`. No existing user data may be deleted during schema migration.
- All/Text/Images/Code/Pinned filters, text search, pin/unpin, copy, paste, delete, clear-unpinned, details/stats, storage and image-folder access.
- Alt+V toggle, Up/Down, Enter, Escape, Ctrl+I, numbered quick paste. Correct ambiguous bare-digit behavior using Alt+1..9.
- Legacy settings intent: autoStart=true, maxItems=10000, autoDeleteDays=0, language=en. Settings save, stats, exportBackup/importBackup/exportShare, clear pinned/unpinned are referenced but original backend/data formats were not included.
- Legacy item UI includes HTML/RTF handling and sanitization references. New capture must retain HTML/RTF and files, rather than assuming old UI support means native support existed.

## Migration contract

1. Upgrade the known SQLite schema in a transaction, preserving IDs, original content, paths, pin state and creation times. Keep a pre-migration backup.
2. Accept explicit user-selected legacy JSON/history envelopes with known aliases (`type/clip_type/kind`, `text/full_text/content`, image paths/data URLs, pinned, timestamps). Preserve original import input and reject unrecognized formats rather than claiming a lossless import.
3. Backup archives must contain both metadata and referenced images; database-only backups are incomplete. Archive extraction must reject path traversal and validate size/version.
4. Original Electron database/localStorage binary schema and production sample are unavailable. A lossless migration claim for unknown formats requires a real source sample; this limitation must remain explicit in final QA.

## Existing defects identified

- Fixed 380×530 always-on-top window; 9–11.5px UI labels and 180px list image previews.
- Native paste discards clipboard-write errors and uses keybd_event; text read constructs an oversized slice without checking GlobalSize.
- Live events ignore active search/type; pin UI does not re-sort; only first 100 results loaded.
- Settings, backup and retention remain Electron-only dead code.
- Native blur handler overrides frontend modal guard.
- Image dedupe compares size/dimensions rather than content.
- Browser mock clips can give misleading production behavior.

## Execution rulings

- User's attached master prompt and two reference images authorize this implementation; no repeat design approval is required.
- Keep React/Vite, replace disconnected source as needed; add Tailwind, Motion, Zustand, virtualization. Native backend is split by responsibility.
- Repository was delivered without `.git`; initialize local history to provide requested phase commits and preserve baseline.
- No real updater endpoint/signing key is supplied. Implement explicit configured updater flow with a truthful unconfigured state; never invent a server or signing key.
- Optional database encryption must actually encrypt or stay unavailable with a clear capability message. Do not label plain SQLite as encrypted.
- Windows is the working target; other platforms must compile via gated native code and report unsupported native operations honestly until implemented.

## Verification scope

Build/test native code and frontend, capture both theme renders, exercise persisted actions and native clipboard/paste where tools permit. Performance numbers require measurements; targets are not test results.
