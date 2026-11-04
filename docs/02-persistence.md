# Persistence and portable backups

`Database::open(base)` keeps the legacy Windows layout: `base/data/clipboard.db`, `base/images/`, plus `base/imports/` for preserved import sources. The native runtime selects the app-data base; tests use unique temporary directories. No production fixture data is inserted.

The repository exposes `execute(op,payload)`, `capture(Value) -> Option<Clip>`, `get_clip(id)`, `mark_used(id)`, and `get_setting(key)`. Public calls serialize through a reentrant mutex so an encryption conversion cannot race capture, queries, asset import, or exports. Up to two idle SQLite connections preserve page/statement caches; nested calls borrow independent leases. SQLite connections enable foreign keys, a ten-second busy timeout, WAL and normal synchronization. Encryption conversion invalidates the pool generation and closes all idle connections before switching files, uses a direct connection for conversion/validation, and prevents an old-generation lease from returning to the fresh pool. Database schema version is 3; upgrading version 2 transactionally adds the nullable `link_icon` column without rewriting clips.

## Existing data

The supplied `clip_type/preview/full_text/file_path` SQLite schema is detected before any destructive schema change. A consistent `VACUUM INTO` snapshot is written to `data/clipboard.pre-v2.db`. Migration then runs in a transaction, retains the complete old table as `clips_legacy_v1`, and copies records into the new model with the same IDs, contents, paths, pins, source names and timestamps. Image files are referenced in place. Missing legacy image files retain their records and original paths. Unrecognized SQLite schemas or newer versions produce an error and leave their tables unchanged.

The source does not include an actual Electron database or binary localStorage schema. Unknown binary formats are not presented as a lossless migration. Explicit JSON imports support arrays and `clips`, `history`, `items`, and nested `data` envelopes; content, source and timestamp aliases include the known old fields and common camelCase equivalents. Original selected JSON/ZIP inputs are copied into `imports/` before parsing. Unsupported legacy settings are reported and remain available in the preserved input. `autoStart`, `maxItems` and `autoDeleteDays` map to their current settings keys.

## Capture and library behavior

Text, HTML, RTF, files, source icon/title/app, image dimensions, thumbnail, collection and snippet flags are persisted. Link favicons use a separate nullable `link_icon`, validated as an offline PNG data URL of at most 512 KB and 512 pixels. Favicons do not replace source-app icons or change content hashes. Text/link/code classification and titles are local. Sensitive capture uses Luhn-checked card sequences, password/private-key markers and a conservative mixed-character token heuristic; it is optional and cannot identify every secret. App exclusions, validated regular expressions, paused capture and actual item sizes are checked before repository insertion. Native capture also bounds clipboard/image reads before allocating files.

Hashes use SHA-256 over length-delimited plain/HTML/RTF payloads and serialized file lists. Decodable images contribute dimensions and their complete RGBA pixels; image equality does not use size or dimensions alone. Recapture finds an active matching hash, increments use count and recency, and preserves the saved title, source metadata, pin, snippet and collection. New thumbnails fit within 256 × 256 pixels. Image decoding is bounded to 128 MB allocation and 32 megapixels.

FTS5 indexes content, title and source app with insert/update/delete triggers. Search quotes each user token as an FTS prefix term rather than interpreting user input as FTS operators. Queries include date, type, source, collection, pinned/snippet/trash views, three sort orders and bounded limit/offset paging. Titles, text and source changes update the index automatically.

Collection deletion detaches its clips through a foreign-key `ON DELETE SET NULL`. Editing content discards obsolete HTML/RTF representations and recomputes its hash. Snippet placeholders are stored verbatim for frontend expansion. Merge creates a new clip in the selected ID order without deleting its sources. Delete/clear are soft deletion, and `undo_delete` restores selected IDs until explicit cleanup. Retention by age/count protects pins and snippets. Cleanup permanently removes unprotected trash, compacts the database, and removes only unreferenced regular image files inside the managed image directory; symlinks are skipped. Preserved imports and migration/conversion backups are never removed by cleanup.

Storage reports include live counts and bytes per kind, image bytes, database bytes, WAL/shared-memory bytes, preserved database bytes, import-source bytes and trash count. Total size includes the data, image and imports directories.

## Import/export

`transfer::export_archive(&Database,&Path)` and `import_archive(&Database,&Path)` return JSON results or a visible error. `.json` exports embed image bytes; `.zip` exports contain `manifest.json` plus content-addressed assets. Both include all current clips (including trash), collections, settings, rich text, files, snippet templates, source metadata, original timestamps, use counts and flags. Missing referenced images cause export to fail rather than silently producing an incomplete backup. Export writes a temporary file before replacing the destination.

Imports validate all records and decoded images before committing a transaction. Imported collection IDs are remapped. Explicit version-2 backups preserve separate same-content records; generic legacy imports skip existing active content hashes. Portable appearance, storage and capture-rule settings are restored. Updater endpoint/signing key, hotkey, autostart, paused state, startup/window behavior and the explicit network metadata opt-in remain configured locally; `excluded_settings` reports those exclusions. This prevents an unsigned backup from replacing the update trust root or making settings disagree with OS registrations. Imported images are validated, re-encoded to PNG, and stored under managed content-addressed names. Failures roll back database writes and remove newly created assets. A generic JSON import can retain a missing external image path while reporting `missing_images`; a ZIP with missing referenced assets is rejected.

Archive members are never extracted to their supplied paths. Absolute, drive, backslash, traversal, symbolic-link and duplicate entries are rejected, including unused members. Limits are 512 MB compressed/uncompressed aggregate, 64 MB per entry/manifest, 50,000 ZIP entries, 100,000 clips and 32 megapixels per decoded image. A source exceeding these limits needs a smaller export. These limits also mean a very large otherwise valid library may need multiple backups.

## Optional encryption

The `encryption` Cargo feature replaces the bundled SQLite engine with SQLCipher and enables keyring 4's platform-native `v1` adapter. It uses Windows Credential Manager, macOS Keychain or the Secret Service on Linux. Keys are generated from OS randomness, persisted and read back before conversion. A retained credential is reused after disabling/re-enabling so earlier encrypted backups remain recoverable. The repository loads the key when an encrypted active database is opened. A build without this feature refuses an encrypted database with an explicit error.

Conversion uses SQLCipher `ATTACH ... KEY` and `sqlcipher_export`, verifies integrity and row count, preserves the schema version, then swaps the database with a recoverable journal and original backup. The startup recovery path restores the original if a crash interrupted the swap. The OS key remains after disabling encryption because the preserved prior database can still require it. The database location is part of its credential identity; moving an encrypted data directory requires moving/recovering its credential as well.

Encryption covers the **active SQLite database**. Image files, preserved plaintext migration/import inputs, the original pre-encryption backup, and exported JSON/ZIP backups are outside that scope. Export results identify backups as unencrypted. `get_state.encryption` and `storage_info.encryption` report actual compiled capability and current state; a plain build never claims encryption is enabled. Secure deletion of historical backups and independent asset encryption are not implemented.

Implementation references: [SQLCipher conversion](https://www.zetetic.net/sqlcipher/encrypting-plaintext-databases/), [SQLCipher API](https://www.zetetic.net/sqlcipher/sqlcipher-api/), [keyring v1](https://docs.rs/keyring/latest/keyring/v1/index.html).

## Verification

Unit tests exercise real temporary SQLite databases and image files: classification/sensitive heuristics, full-format hashing and recopy preservation, migration backup/source retention, unknown-schema rejection, FTS query escaping and updates, paging/sorting/source filters, edits/merge, collection deletion, delete/undo/retention, image-content dedupe, capture exclusions/size caps, JSON/ZIP roundtrip, source preservation, traversal rejection and import rollback. Feature tests verify encrypted headers/plain SQLite failure, searchable conversion/decryption and an OS-keyring reopen. Build and test outcomes are recorded in the final QA document after execution; no performance benchmark is implied by this coverage.

The ignored `benchmark_50k_fts_search` test seeds 50,000 records in one transaction, reopens the database, and measures four query shapes with 30 warm samples each, printing first-query time, p50 and p95. Run it explicitly with `cargo test --lib benchmark_50k_fts_search -- --ignored --nocapture`. It reports its build profile and does not flush the OS file cache, so its first-query number is not a disk-cold-start claim.

## Search query profiling — 2026-11-02

The initial Rust debug benchmark compiled with SQLCipher support measured warm p50/p95 of 37.65/57.16 ms for 20 matches, 96.92/114.52 ms for a 50,000-match text query, 107.67/185.50 ms for a 50,000-match source query, and 46.31/53.13 ms for a 1,111-match prefix. These numbers missed the 50 ms target.

`EXPLAIN QUERY PLAN` showed that both count and page queries walked the live-record recency index even for 20 matches. Unfiltered live search now counts FTS postings directly and subtracts matching trash, preserving exact totals without scanning every live record. Other filtered counts probe matching row IDs. Result sets of at most 4,096 matches use row-ID probes and sort that small set; broader searches retain the ordered index for paging. Conditional aggregation computes all sidebar counts in one covering-index scan instead of eight independent scans. Recency, oldest and use-count orderings have matching indexes. No result/count cache can go stale after mutations.

A separate Python SQLite SQL-only profile used the same 50,000-record fixture, one persistent connection and 15 samples per query, with the OS file cache warm. It measured the old/new query SQL before any Rust remeasurement:

| Query       | Matches | Old p50 ms | New p50 ms | New p95 ms |
| ----------- | ------: | ---------: | ---------: | ---------: |
| Rare text   |      20 |     24.213 |      0.370 |      1.221 |
| Common text |  50,000 |     55.793 |     22.195 |     27.590 |
| Source name |  50,000 |     54.950 |     21.782 |     26.543 |
| Prefix      |   1,111 |     15.298 |      2.873 |      5.070 |

This SQL-only profile demonstrates the query-plan improvement; it is not the final Rust/native latency measurement. Final Rust benchmark results belong in the QA report after rebuilding. A 5,001-record regression compares independent expected IDs, totals and order across broad/selective/source queries, live/trash/pinned/snippet views, type/source/collection/date filters, all sort modes and offset paging. Feature tests also exercise repeated encrypted/plain conversion, retained-key reuse and rejection of expired connection leases.
