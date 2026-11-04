# ClipFlow rebuild implementation plan

> For agentic workers: use subagent-driven-development; shared interface below is binding. The user requests autonomous execution and commits per phase.

**Goal:** implement the attached master prompt with both reference themes and real local-native functionality.
**Architecture:** React app selects Library/QuickPaste by window label; Zustand state calls a Tauri `execute_command(op, payload)` gateway. Shared SQLite repository handles persistent mutations and search. Rust runtime handles native capture, paste, tray and window lifecycle.
**Spec:** user-provided `Pasted text.txt`, copied to `docs/MASTER-SPEC.md`; visual references in `docs/design/`.

## Global constraints

- Tauri v2 / Rust, no Electron runtime. No fake production data, no inert action buttons, no telemetry.
- Preserve known old SQLite content and image files. Honest limitations for unknown legacy formats, configured updater and optional encryption.
- Local-only by default; opt-in metadata and updater are explicit user actions.
- Alt+V global, Alt+1..9 quick paste, Ctrl+K search as requested by the latest master prompt (supersedes earlier concept brief).

## Shared interface

Tauri: `execute_command(op: String, payload: Option<serde_json::Value>) -> Result<Value,String>`.
Database: `Database::open(base: PathBuf) -> Result<Self,String>`, `Database::execute(&self, op: &str, payload: Value) -> Result<Value,String>`; runtime owns `Arc<Database>`.
`Clip` JSON: `id,kind,title,content_text,content_html,content_rtf,image_path,thumbnail,files,hash,source_app,source_icon,source_title,width,height,size_bytes,pinned,is_snippet,collection_id,use_count,created_at,last_used_at`. Missing optional values are null. Timestamps RFC3339. Collection: `id,name,icon,color,sort`.
Native watcher calls `db.capture(value)` with `kind,title,content_text,content_html,content_rtf,files,image_path,thumbnail,width,height,size_bytes,source_app,source_icon,source_title`; repository computes hash, enforces settings/dedup/retention. Returns Option<Clip>.
DB `get_state` -> `{settings,counts,collections}`. `counts` has `all,pinned,snippets,text,image,link,code,files`. Runtime adds `target_app`, `capture_paused`.
DB `list_clips` -> `{items,total}`; payload `{query,kind,view,collection_id,source_app,from,to,sort,limit,offset}`. view all/pinned/snippets/trash, kind all/text/image/link/code/files, sort newest/oldest/most_used. `get_clip{id}` returns Clip.
DB mutations: `toggle_pin{id}`, `save_clip{id,title,content_text,is_snippet,collection_id}`, `create_clip{title,content_text,is_snippet,collection_id}`, `delete_clips{ids}`, `undo_delete{ids}`, `clear_history{include_pinned?}`, `merge_clips{ids,separator}`, `create_collection{name}`, `rename_collection{id,name}`, `delete_collection{id}`, `move_clips{ids,collection_id}`, `save_settings{settings}`, `storage_info`, `cleanup`.
Settings keys: theme(system/dark/light), density(comfortable/compact), font_size(14), hotkey(Alt+V), auto_start(false), start_minimized(true), close_to_tray(true), paused(false), max_items(10000), retention_days(0), max_item_mb(20), ignored_apps(array), ignore_patterns(array), skip_sensitive(true), link_metadata(false), sequential_paste(false), updater_endpoint(empty), updater_pubkey(empty).
Runtime ops: `paste_clip{id,mode:original/plain/enter,text?:expandedSnippet}`, `copy_clip{id,text?}`, `get_target`, `open_library`, `show_quickpaste`, `hide_quickpaste`, `pause_capture{paused}`, `open_link{url}`, `open_folder{path?}`, `save_image{id}`, `export_data`, `import_data`, `check_update`, `set_encryption{enabled}`. Dialog-based native import/export; result `{message,...}`; updater/encryption unavailable states must error truthfully if not configured/supported.
Native events `data-changed` (refetch), `capture-state` (paused), `quickpaste-opened` (target_app) and `settings-open` (navigate settings).

## Tasks and checks

### Task 1: migration audit and foundation

- [x] Inspect every active/legacy feature and known storage format; record audit and limitations.
- [x] Initialize baseline git history; resolve toolchains and verify registry versions.
- [x] Set frontend dependencies, Rust dependencies and two-window permissions/config.

### Task 2: persistent repository and import/export

Files: `src-tauri/src/db/`, `src-tauri/src/model.rs`, `src-tauri/src/classifier.rs`, `src-tauri/src/transfer.rs`.

- [x] Write failing tests for classification, content dedup, migration, FTS query escaping, collection deletion, undo and backup traversal.
- [x] Implement shared interfaces, versioned schema, FTS5 with triggers, settings, CRUD, snippets/collections, retention and statistics.
- [x] Implement loss-preserving known-schema migration and JSON/ZIP import/export with original input preserved.
- [x] Run Rust unit tests and clippy; commit persistence phase after integration.

### Task 3: native clipboard, paste and shell

Files: `src-tauri/src/clipboard/`, `paste/`, `windows/`, `settings/`, `state.rs`, `lib.rs`.

- [x] Test rich clipboard roundtrip, bounded reads, dedup suppression, target focus/error behavior and size/exclusion validation.
- [x] Event-driven Win32 capture, text/HTML/RTF/image/files formats, real app metadata, SendInput paste, tray, shortcut updates, autostart, single instance, window state, explicit updater.
- [x] Review other-platform cfg boundaries; run Windows native compile/test and phase commit. macOS/Linux compile remains a CI runner check.

### Task 4: both themes and complete frontend

Files: `src/` only; root owns package/config files.

- [x] Tests for filter/query behavior, selection stability, keyboard digits/modifiers and template expansion.
- [x] Implement exact reference hierarchy, tokens, virtual lists, full preview/edit, collections, settings/privacy, queue and native dialogs.
- [x] Use real empty state in browser production preview; demo fixtures only via explicit dev/test mode.
- [x] Build and render both themes; phase commit.

### Task 5: integration and acceptance

- [x] Reconcile shared API and run frontend tests/build, Rust tests/clippy and installer.
- [x] Exercise a real native capture/copy/paste roundtrip, settings persistence, collection move, import/export and undo.
- [x] Capture both themes + quick popup and record measured performance/remaining blockers.
- [x] Update README, architecture/migration/QA docs with exact completed and unverified capabilities; final phase commits.

## Review focus

1. Stale async query response or incoming capture must not change selected clip identity during paste.
2. Failure writing clipboard or restoring focus must prevent input injection.
3. Invalid regex/FTS syntax/import archives must not lose existing user data.
4. Retention/cleanup must protect pinned/snippets and preserve live image references.
5. Native settings errors must be surfaced and not leave UI claiming a different saved state.

## Interface scan

| Tasks   | Interface / ruling                                                                                   |
| ------- | ---------------------------------------------------------------------------------------------------- |
| 2 ↔ 3   | Shared Database/Clip capture interface above; native owns OS settings and window/paste side effects. |
| 2 ↔ 4   | JSON gateway op names and shape fixed above; frontend normalizes nullable strings and boolean flags. |
| 3 ↔ 4   | Event names and runtime op payloads fixed above; native error returned to visible toast.             |
| 1 ↔ all | Root owns manifests/config; agents must communicate any dependency requirement.                      |
| 2, 3, 4 | All self-contained tasks can develop concurrently after this contract; root integrates and reviews.  |
