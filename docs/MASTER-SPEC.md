# MASTER PROMPT — ClipFlow: Electron → Rust (Tauri v2) Rebuild + Full UI/UX Redesign

## 0. ROLE & MISSION
You are a senior Rust + desktop UI engineer. The existing ClipFlow clipboard manager is built on Electron.js. Your job:
1. REMOVE Electron completely (electron, electron-builder, main/preload scripts, IPC via ipcRenderer, any node-only native modules).
2. REBUILD the backend in Rust using Tauri v2 (Windows-first, keep macOS/Linux compile-able).
3. IMPLEMENT the UI/UX EXACTLY as the two reference mockups (see Section 3), with BOTH themes switchable.
4. Implement EVERY feature in Section 4 fully and properly. No stubs, no TODOs, no fake data in production paths.

Before coding: audit the old Electron codebase, list every existing feature/setting/data format, and make sure NOTHING is lost in migration. Write the audit to `docs/00-migration-audit.md`.

## 1. TECH STACK
- Shell: Tauri v2 (Rust). Frontend: React + TypeScript + Vite + Tailwind CSS + Framer Motion (subtle only). Zustand for state. TanStack Virtual for long lists.
- Rust crates (verify latest versions): `tauri`, `tauri-plugin-global-shortcut`, `tauri-plugin-autostart`, `tauri-plugin-single-instance`, `tauri-plugin-updater`, `rusqlite` (bundled, FTS5 enabled) or `sqlx` sqlite, `arboard` + `clipboard-master` (or native Win32 `AddClipboardFormatListener` via `windows` crate), `image`, `sha2`, `serde`, `tokio`, `tracing`, `regex`, `url`, `keyring` (optional encryption key).
- Windows-specific via `windows` crate: foreground window/app detection (source app name + icon), simulate paste into previous window (restore focus + send Ctrl+V using SendInput).
- Migration: write a one-time importer that reads old Electron data (JSON/sqlite/localStorage path) into the new SQLite DB.

## 2. ARCHITECTURE
- `src-tauri/src/`: `clipboard/` (watcher, content classifier, dedupe), `db/` (schema, migrations, FTS5 queries), `paste/` (focus restore + SendInput), `windows/` (library window, quick-paste popup, tray), `settings/`, `commands.rs`, `state.rs`.
- Two Tauri windows: `main` (Library workspace, custom titlebar, decorations: false) and `quickpaste` (small frameless always-on-top popup, hidden by default, skip taskbar, shows near cursor / center, hides on blur or Esc).
- System tray: Open library, Quick paste, Pause/Resume capture, Settings, Quit. App starts minimized to tray; closing main window hides to tray (setting).
- All processing local. No network calls except optional updater. Show "Stored on this device" footer text.
- Performance targets: idle RAM < 80 MB, cold start < 1 s, search over 50k clips < 50 ms, quick paste opens < 100 ms after hotkey.

## 3. UI/UX — MATCH THE MOCKUPS PIXEL-CLOSE
Two reference images are provided: "01 / Graphite + Mint" (dark) and "02 / Warm Light". Treat them as the source of truth. Implement as design tokens (CSS variables) so a theme toggle (Dark / Light / System) swaps them.

### 3.1 Design tokens
Dark (Graphite + Mint):
- bg app `#0F1514`-ish near-black graphite with slight green tint; panels `#141B1A`; elevated/cards `#1A2322`; borders 1px `rgba(255,255,255,0.12)`.
- accent mint `#8EE3BC` (selected row tint = mint at ~15% opacity with 3px mint left bar; primary button solid mint with dark text; active filter chip solid mint).
- text primary `#F2F5F4`, secondary `#9AA8A5`, muted `#6B7A77`.
Light (Warm Light):
- bg warm off-white `#F3F1EA`, panels `#F7F5EF`, cards white-ish, borders `rgba(0,0,0,0.10)`.
- accent deep green `#285C43` (primary button, active chip, selected row tint pale green `#DDE7DC` with 3px green left bar).
- text primary `#1B1F1D`, secondary `#5B655F`.
Extract exact colors by sampling the mockup images; the values above are starting estimates, refine them.
- Radius: windows 12px, cards/inputs 8px, chips pill. Font: Inter or Segoe UI Variable; titles semi-bold 600, list item title 15px, meta 12px. Icons: Lucide, 1.5 stroke.

### 3.2 Library workspace (main window, 3 columns, ~1100×780 default, min 900×600)
- Custom titlebar: clipboard logo + "ClipFlow", minimize / maximize / close buttons (functional via Tauri window API, draggable region).
- LEFT SIDEBAR: section "LIBRARY": All clips (count badge), Pinned (count), Snippets (count). Section "COLLECTIONS": user collections (Client replies, Design assets, Code snippets examples) + "+ New collection" (create, rename, delete, drag clips into them). Bottom: "Privacy & storage", "Settings". Active item = filled pill highlight.
- MIDDLE COLUMN "All clips" (title changes per view): header with list-options menu (sort: newest/oldest/most used, density, group by date). Search input ("Search your clipboard"). Filter chips: All, Text, Images, Links, Code (single-select, with counts optional). List grouped by date headers: Today, Yesterday, Earlier. Row = type icon or image thumbnail, bold title, one-line preview, meta line "Source app · relative time" (images: "N images · W × H"). Pinned rows show pin icon on the right. Selected row highlighted. Keyboard: Up/Down, Enter paste, Delete remove, P pin, Ctrl+K focus search. Virtualized.
- RIGHT PREVIEW PANEL: breadcrumb "Text / Preview"; actions Pin, Edit, More (…: rename, move to collection, copy as plain text, delete, open link, save image as, merge). Large title, bordered content box with full content (text rendered, code with syntax highlight + monospace, link with favicon/title and open button, image zoomable). Metadata rows: "Source app" (real app name + icon), "Collection" (dropdown). Bottom actions: "Copy" (secondary) and "Paste to <TargetApp>" (primary) with dropdown arrow (paste as plain text, paste as original format, paste & press Enter).
- FOOTER: "Stored on this device" left; shortcut hints right: `Alt + V` Quick paste, `Ctrl + K` Search.

### 3.3 Quick paste popup (Alt + V)
- Frameless, ~380×540, rounded, always-on-top, appears instantly, focus in search box.
- Header: logo + "ClipFlow", "Capture on" pause/resume toggle (with status dot), button "open library", close (light variant).
- Search "Search clips…" with `Ctrl + K` hint. Chips: All, Text, Images, Pinned. Section "Recent".
- List rows with icon/thumbnail, title, "Source · time", and `Alt 1…Alt 9` quick badges on the first rows (pressing Alt+N pastes that item directly).
- Big primary button "Paste to <active app name>". Footer hints: `Enter` Paste, `Ctrl+Enter` Copy, `Esc` Close; "Open library" link.
- Behavior: Enter = hide popup, restore focus to previously active window, paste. Esc/blur = close.

### 3.4 Interaction/Polish
- Smooth 120–180 ms transitions only; respect reduced-motion. Empty states, loading skeletons, toast on copy. Full keyboard accessibility, focus rings, WCAG AA contrast in both themes.
- Theme toggle in Settings (Dark / Light / System), persisted. Window state remembered.

## 4. FEATURE LIST (ALL REQUIRED)
Capture
1. Real-time clipboard monitoring (event-based, not polling) for text, rich text/HTML, images, file lists, links, code.
2. Auto-classify: Text / Link / Code (language heuristics) / Image / Files. Auto-title generation (first meaningful line / page title for links).
3. Dedupe by SHA-256 (re-copy bumps item to top, increments use count).
4. Source app detection (name + icon) and window title; image dimensions; link metadata fetched only if user enables it.
5. Pause/Resume capture (tray + popup toggle). Ignore list of apps (password managers by default), ignore patterns (regex), max item size, skip sensitive (credit-card/password-looking) with option.
Library
6. Search: instant full-text (FTS5) across content, title, source app; filters by type, date, collection, source app; highlighted matches.
7. Pin/unpin, Snippets (reusable text with optional title and placeholders), Collections (CRUD, drag/drop, colors optional), tags optional.
8. Edit clip content in-app; rename; merge multiple clips; delete, bulk select, undo delete (toast).
9. History retention rules (by count / days), "clear all except pinned", storage usage view in "Privacy & storage" with size breakdown and one-click cleanup.
10. Import/Export (JSON + zip for images), backup/restore, migration from old Electron data.
Paste
11. Global hotkey Alt+V (configurable, conflict detection), quick paste popup, Alt+1…9 direct paste.
12. Paste to previous active app reliably (restore focus + SendInput), paste as plain text, paste original format, paste & Enter. Copy-only mode.
13. Sequential/stack paste mode (optional toggle): paste items one by one in order.
System
14. Tray icon + menu, autostart with Windows, single instance, start minimized, updater.
15. Settings: general, hotkeys, appearance (theme, density, font size), capture rules, privacy (encrypt DB at rest with key stored in OS keychain, optional), storage, about.
16. Everything offline/local; no telemetry.

## 5. DATA MODEL (SQLite)
`clips(id, kind, title, content_text, content_html, image_path, hash, source_app, source_title, width, height, size_bytes, pinned, is_snippet, collection_id, use_count, created_at, last_used_at)`, `clips_fts` (FTS5), `collections(id, name, icon, color, sort)`, `settings(key, value)`, `ignored_apps`. Images stored as files in app data dir with thumbnails (256px) generated in Rust. Versioned migrations.

## 6. EXECUTION PLAN (do in order, commit per phase)
Phase 1 audit old code + docs → Phase 2 Tauri scaffold, remove Electron fully → Phase 3 DB + clipboard watcher + classifier → Phase 4 design tokens + both themes + Library UI → Phase 5 search/filters/collections/preview/edit → Phase 6 quick paste popup + hotkey + paste-to-active-app → Phase 7 tray/autostart/settings/privacy/storage → Phase 8 import/export + Electron data migration → Phase 9 tests, perf pass, installer (NSIS/MSI) → Phase 10 final QA against checklist.

## 7. ACCEPTANCE CHECKLIST
- [ ] No Electron/Node runtime dependency left; app is Tauri + Rust.
- [ ] Both themes visually match the mockups side-by-side (screenshot compare).
- [ ] Every feature in Section 4 works end-to-end; no placeholder buttons.
- [ ] Alt+V popup opens fast, paste lands in the correct previous app.
- [ ] 10k+ clips scroll/search smoothly.
- [ ] Old Electron data imports without loss.
- [ ] `cargo clippy` clean, unit tests for classifier/dedupe/db, installer builds.
Deliver: working source, README (build/run/package), and `docs/` with architecture + migration notes. Ask me ONLY if blocked; otherwise make sensible decisions and document them.