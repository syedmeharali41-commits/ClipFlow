# Functional audit — 4 November 2026

ClipFlow's running application uses Tauri IPC, SQLite and Windows services. The development demo module, sample history, simulated storage and query-string demo switch have been removed. Adding `?demo=1` cannot enable an alternate backend. A browser without Tauri has no clipboard history or native capabilities; it reports that the desktop app is required. Native errors propagate instead of falling back to simulated success.

## Visible library controls

| Control                                     | Actual implementation                                                    | Verification                                                                                                          |
| ------------------------------------------- | ------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------- |
| All clips, Pinned, Snippets, collections    | SQLite `list_clips`, counts and collection records                       | Real native UI workflow                                                                                               |
| Search and type filters                     | SQLite FTS5 and parameterized kind/view/collection filters               | Real FTS search and Images filtering                                                                                  |
| New collection and assignment               | Native `create_collection` / `move_clips`                                | UI creation and persisted assignment                                                                                  |
| Edit, rename, pin                           | Native `save_clip` / `toggle_pin`                                        | UI actions checked against the saved database record                                                                  |
| Reusable snippets and fields                | SQLite snippets and expansion before native clipboard writes             | Exact expanded text read back from Win32 clipboard                                                                    |
| Image preview and zoom                      | Original locally captured image through Tauri's asset protocol           | Real image clipboard capture and modal preview                                                                        |
| Copy and quick paste                        | Native format writer, foreground validation and SendInput                | Exact text read from Windows clipboard and inserted into a separate native editor                                     |
| Bulk select and merge                       | Native transaction creates a merged clip while keeping originals         | Actual UI selection, merge and database result                                                                        |
| Delete and Undo                             | SQLite soft deletion and restoration                                     | Actual record becomes unavailable, then is restored                                                                   |
| Theme and sequential-paste setting          | Validated native settings persisted in SQLite                            | Survive a WebView reload                                                                                              |
| Storage and cleanup                         | Actual database/image sizes, retention, SQLite vacuum and orphan cleanup | Native storage path/counts and UI cleanup                                                                             |
| Save image, export/import, open folder/link | Native file dialogs, filesystem, archive validation and shell handlers   | Handler audit; OS file dialogs were not automated in this run. Archive round-trip/security coverage is in Rust tests. |
| Capture and ignored-app/pattern rules       | Native clipboard listener and persisted validated rules                  | Native image capture and pause used by this run; additional format/rule evidence is in earlier QA reports             |
| Hotkeys and paste modes                     | Native global registration, real clipboard formats and paste injection   | Earlier numbered/format QA reports plus actual single-click paste in this run                                         |

## Honest availability

- Encryption reads native SQLCipher availability and state. Unsupported builds disable the button. The current debug executable was rebuilt with `--features encryption`; encryption is still an explicit user action. No database was encrypted by this audit.
- Update checking requires a saved, real HTTPS release endpoint and signing public key. Until configured, its button says “Updates not configured” and is disabled. There is no simulated update response or invented release server.
- About reads the installed version from Tauri. A missing native version reports “Version unavailable” instead of showing a hardcoded version.
- Edit and settings textareas have stable accessible names, including when they already contain text.

## Evidence and repeatability

`docs/qa-results/windows-operational-library.json` records nine passing groups from the real native app. The run used a separate database beneath `.artifacts/operational-library/data`, two actual WebViews and `tests/native_formats_target.py` as a separate Win32 clipboard/editor process. It restored the clipboard formats it saved, stopped the QA app/helper and returned to the user's ordinary app data. QA records are never loaded into the user's history.

Run `npm run test:native:library` only after launching an isolated debug app and helper:

1. Start Vite on `127.0.0.1:5173` and quit other ClipFlow instances.
2. Set `CLIPFLOW_DATA_DIR` to a **fresh** directory below `.artifacts/operational-library/data/`, a separate `WEBVIEW2_USER_DATA_FOLDER`, and `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9229`; launch the debug executable. These environment overrides are for QA only.
3. Initialize `.artifacts/operational-library/command.json` with a new `noop` token, then launch `python tests/native_formats_target.py .artifacts/operational-library`.
4. Run the command. It refuses other storage paths and nonempty histories. Results and screenshots go under `.artifacts/operational-library`.
5. Send the helper a new `quit` token, stop the isolated app, remove the three QA environment variables and restart ClipFlow with ordinary data.

`npm test` covers the IPC boundary and request behavior. `npm run test:ui` verifies browser URLs cannot seed history or advertise unavailable encryption/update services. Test-only data and mocked unit dependencies stay outside the runtime backend.
