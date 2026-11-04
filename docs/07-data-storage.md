# One data folder

Windows: `%LOCALAPPDATA%\ClipFlow`.

The existing database path stays unchanged. The new layout also puts WebView data, window settings, cache and future diagnostics under this same root. Existing clipboard records are not moved into a new database. A previous window-layout file is copied once, preserving its original.

```text
ClipFlow/
  README.txt                   User-facing folder guide
  data/clipboard.db            Live history, collections, snippets and preferences
  data/clipboard.db-wal        SQLite's active write journal, when present
  data/clipboard.db-shm        SQLite's shared index, when present
  images/                      Managed original images
  history/index.html           On-demand readable history snapshot
  backups/                     Default location for JSON/ZIP and saved-image exports
  imports/                     Preserved original imports
  settings/window-state.json   Window position and size
  caches/webview/               WebView2 profile/cache
  logs/                        Reserved diagnostic folder
```

Open **Settings → Storage & backups → Open folder** to see the location. **How your data is arranged** lists the real subfolders. Storage use includes the database, images, readable exports, saved backups and runtime files.

## Readable history

**Export readable history** creates or refreshes `history/index.html` and opens it locally. It contains all currently saved clips, grouped by captured date with source app, collection, pinned/snippet status, full text, file paths and original managed-image previews. Text search and content-type filtering work offline. Original copied files stay at their existing locations; ClipFlow stores their paths.

This HTML is an **unencrypted snapshot**, including when database encryption is enabled. It updates when requested, so ordinary clipboard capture does not repeatedly rewrite the entire history. Deleted records are excluded. For a complete restorable backup, use the JSON/ZIP export; the ZIP includes images. The history page references images in the same data folder.

Exports use an atomic temporary-file replacement; failure preserves the previous snapshot. Text and metadata are HTML-escaped. Untrusted copied HTML is displayed as source rather than executed. Images must resolve inside the app's managed `images` folder. There are no remote assets or requests.

## Storage speed

The live store remains SQLite with WAL, FTS5 indexes, pagination, prepared statements and a small reusable connection pool. Every connection now uses the same `synchronous=NORMAL` write policy.

Pin, collection and usage-count changes no longer rewrite the full-text index. Only changed titles, text or source-app names update FTS. A real-SQLite isolated metadata-update probe improved from a median **18.52 ms to 2.24 ms** for a batch of 200 updates across 1,000 approximately 4 KB records. This in-memory SQL probe excludes disk, Rust and IPC overhead; it is not an overall app speed multiplier. Evidence: `qa-results/storage-metadata-performance.json`.

Readable exports use a WAL read snapshot on a background worker and stream records to disk. Live capture can continue during the export. Storage-size scans tolerate files disappearing during cache maintenance.

## Uninstall and recovery

**Open uninstall settings** opens Windows Installed apps. Installed copies of ClipFlow register there through the setup executable.

- Normal NSIS uninstall keeps data unless the user selects the installer's **Delete the application data** checkbox.
- With that checkbox selected, the uninstaller also removes the fixed `%LOCALAPPDATA%\ClipFlow` root, including its history and backups. The standard installer cleanup handles older identifier-based profile folders.
- Silent uninstall and updates preserve data. The hook explicitly checks both the checkbox and update mode.
- MSI uninstall preserves per-user data. This update is distributed as an NSIS setup executable.
- The OS credential-store entry for encryption is retained so preserved encrypted backups can still be unlocked. It contains a database key, not clipboard history.
- Exported files that a user explicitly saves elsewhere stay at those chosen locations.

The uninstall hook was compiled into the setup package and its guards reviewed. We did not uninstall the user's live installation or delete their history to test it.

## Verification

- Rust tests cover safe folder initialization, escaped readable exports, exclusion of deleted records, repeat exports, managed-image boundaries, FTS changes and WAL policy.
- `qa-results/windows-organized-storage.json` records the actual native UI/SQLite/Win32 clipboard run, including the folder layout and offline history search/filter/image rendering.
- `qa-results/storage-history-preservation.json` confirms all 28 pre-existing record IDs remained present after restarting with the new layout.
- Old profiles are left intact during migration. Future writes use the unified root; optional data removal during uninstall clears the legacy profile locations too.

The final packaged executable was also launched with a fresh process-local data root and no development server. `qa-results/windows-storage-release.json` confirms its embedded frontend, empty isolated history, SQLCipher availability, unified directories and actual HTML export. The updated NSIS setup is `release/ClipFlow_3.0.0_x64-setup.exe` (SHA-256 `50FA701BCF9D06EB25DBECE2FE67568042CF07C98DB8BAAE9310D8A8708A35A6`).
