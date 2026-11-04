# Architecture

## Process boundary

One Tauri process owns SQLite, clipboard monitoring, windows/tray and OS integrations. React operations use `execute_command(op,payload)` in `commands.rs`. SQLite values use bound parameters; dynamic sorting/filter expressions come from allowlists.

`main` is a resizable Library with a taskbar entry. `quickpaste` is pre-created, hidden by default, frameless and always-on-top; it hides on blur/Escape. Native events synchronize both windows against one repository and shared paste queue.

| Module                              | Responsibility                                                                           |
| ----------------------------------- | ---------------------------------------------------------------------------------------- |
| `src/lib/native.ts`, `transport.ts` | Tauri gateway, assets, checked integer/string ID boundary.                               |
| `src/lib/store.ts`                  | Zustand, request-generation guards, stable selected identity, settings and queue sync.   |
| `ClipList.tsx`                      | Virtual/date-grouped rows, filters, sorting and bulk actions.                            |
| `Preview.tsx`, `Dialogs.tsx`        | Sanitized rich preview, lazy highlighting, images/files/links, snippets and editing.     |
| `Settings.tsx`                      | Native preferences, storage, backup, update and encryption capability/status.            |
| `src-tauri/src/db/`                 | Versioned schema, FTS5/triggers, CRUD, policy and SQLCipher conversion.                  |
| `classifier.rs`, `transfer.rs`      | Classification/sensitive checks and bounded transactional JSON/ZIP import/export.        |
| `clipboard/`                        | Win32 event listener, immutable snapshots, bounded format parsing and optional metadata. |
| `paste/`                            | Original formats, target identity/focus, clipboard sequence checks and SendInput.        |
| `settings/`, `windows/`, `state.rs` | Native registration rollback, window/tray lifecycle and shared process state.            |

## Capture and paste

Capture: `WM_CLIPBOARDUPDATE → bounded snapshot of bytes/owner/sequence under one clipboard guard → privacy rules → managed assets → normalized hash/dedup/retention → data-changed`.

Owner and sequence must belong to the same read. Self-copy is suppressed. Optional link lookup runs after clipboard release on a separate worker with network/response/decoded-image limits. It never executes downloaded markup.

Paste: resolve live clip/queue ID, serialize commands, prepare/write/close clipboard, retain its sequence, restore and verify target HWND/PID, wait for invoking modifiers, recheck sequence/focus, then SendInput. Errors before injection prevent input. OS dispatch is reported as a sent shortcut, not proof of insertion in a third-party app.

## Search and selection

External-content FTS5 indexes title, text and source app with transactional triggers. Search syntax is quoted/tokenized, not passed as raw MATCH expressions. Filters combine kind/date/source/collection/view with paging. TanStack Virtual renders visible rows/overscan. Stable IDs and generation counters prevent incoming captures/stale results from redirecting selection. Queue IDs resolve against the repository independently of loaded pages and ordinary selection.

## Data preservation

Backups include manifest plus actual image assets. Imports check format/version, aggregate sizes, paths, links and duplicates before mutation; they preserve original input and avoid replacing installation-specific updater trust/native registrations. Known old SQLite data migrates with a backup; unsupported binary/localStorage formats remain explicitly unsupported.

Optional SQLCipher conversion holds a repository reentrant gate, exports to a sibling database, verifies integrity/count/FTS, journals a recoverable swap and preserves the original. Keys live in the OS credential store. Images and retained/exported backups are explicitly outside active-database encryption scope.

## Network policy and spec rulings

No telemetry. CSP limits WebViews to bundled/local assets, data images and IPC. Rich previews sanitize markup and strip remote media/styles. Explicit HTTP(S) clicks use native validation. Opt-in title/favicon lookup and manually requested signed updates are the only feature network paths.

- The local-only requirement is read together with the spec's explicit link-metadata opt-in: disabled by default, enabled only by the user.
- Latest master-spec `Ctrl+K Search` supersedes the earlier concept brief's shortcut idea.
- Missing original Electron persisted samples prevent claims about unknown formats. Known schema and explicit JSON aliases are implemented; unknown input is preserved/rejected.
- Performance goals need measurements; passing builds do not establish RAM/start/search/hotkey targets.

## Database module boundaries

`db/mod.rs` owns connections and operation dispatch. `capture.rs` handles capture rules and normalization; `query.rs` handles FTS and paging; `maintenance.rs` handles retention and storage inventory; `mapping.rs` converts rows and validates values. Schema migration and SQLCipher rotation remain separate. These modules share the same repository API and transaction behavior.
