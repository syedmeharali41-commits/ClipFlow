# Native runtime

`execute_command(op,payload)` is the only application IPC gateway. Repository operations pass through to `Database::execute`; OS settings, clipboard, window control, dialogs and update operations stay in the Rust runtime. No Electron or Node runtime is involved.

## Windows capture

A dedicated message-only Win32 window registers `AddClipboardFormatListener` and receives `WM_CLIPBOARDUPDATE`; there is no clipboard polling timer. The listener opens the clipboard with bounded retries and closes it with an RAII guard on every return path. `GlobalSize` bounds every global-memory read before `GlobalLock` data is copied. Unicode text requires a terminator inside the allocation. CF_HDROP has validated offsets and terminators; legacy ANSI lists use `DragQueryFileW`. PNG, CF_DIBV5 and CF_DIB images are decoded with allocation/dimension limits. The combined text/rich-format size is capped by the capture setting.

HTML capture keeps its document formatting context and selection fragment; original-format copy rebuilds the Windows CF_HTML byte offsets (including multibyte UTF-8). RTF bytes round-trip through a reversible single-byte representation. File lists are copied back as CF_HDROP, and images publish both PNG and DIB. Thumbnails fit within 256 × 256 and are persisted with the clip as PNG data URLs. PNG originals live under the managed `images` directory, named by SHA-256. If repository capture rejects a newly written image, the newly created asset is removed.

Paused capture, the source executable/display name exclusion list and regex exclusions are checked before managed assets are written. The repository additionally checks sensitive content, exclusions, deduplication and retention before insertion. Default password-manager executable exclusions match even when a file's display name differs from its executable name. Source metadata uses the actual clipboard-owner process path, Windows FileDescription (executable-name fallback), window title and extracted application icon; inaccessible processes remain explicitly unknown. GDI bitmaps, extracted icons, process handles, clipboard handles and memory locks have paired releases.

Self-copy is suppressed using both clipboard sequence number and the clipboard owner's process ID. Accepted capture emits `data-changed`; ignored updates emit no data event. Errors are traced and exposed as `capture-error` events.

## Paste and copy

Opening the library or popup remembers the external foreground window and its process ID; opening another ClipFlow surface does not replace it. Paste verifies the remembered handle/process, prepares and writes all required clipboard formats, hides ClipFlow windows, restores and verifies foreground focus, waits for shortcut modifiers to be released, rechecks focus and calls `SendInput` for Ctrl+V. Write/focus failures prevent input injection. Enter mode sends Enter after the paste shortcut only if the same target still has focus. Copy-only does not inject input.

A successful result says that the paste shortcut was sent. It cannot prove that another application inserted the content. Windows foreground rules and integrity boundaries may refuse focus or input into an elevated app; these return an error instead of reporting success. No `keybd_event`, forced input-queue attachment or synthetic insertion confirmation is used.

## Desktop shell and settings

The real tray icon exposes Open library, Quick paste, Pause/Resume capture, Settings and Quit. Main-window close follows `close_to_tray`; popup blur and close hide the popup. The window-state plugin persists geometry/maximization while excluding visibility, so `start_minimized` is respected. `--show` opens the library explicitly; autostart invokes `--autostart`. The single-instance plugin redirects later launches to the existing library. The configurable shortcut is registered with the OS: invalid/conflicting shortcuts return errors and retain the previous registration. Settings persistence failure rolls back native shortcut/autostart changes.

Autostart uses the plugin's actual platform registration and reports the current OS state in `get_state`. Pause is persisted, shared with the listener, reflected in the tray menu and emits `capture-state`. A startup shortcut conflict leaves the tray usable and exposes a `native_error` in state. Library/settings navigation emits `settings-open`; popup show emits `quickpaste-opened` with `target_app: {name,title,icon,available}`. `get_target` returns the same object.

Native import/export/save-image use Rust file dialogs. URL opening accepts only HTTP/HTTPS, requires a host, rejects embedded credentials and NULs, and opens via the OS without shell command interpolation. Folder opening canonicalizes an existing directory first. Export/import call the repository archive implementation.

Network is off by default. With `link_metadata` explicitly enabled, captured links can fetch page titles on a separate worker, and `fetch_link_metadata{id}` performs an explicit refresh. The client has a five-second timeout, at most three redirects and a 256 KB HTML response cap. A changed or removed clip is not overwritten with stale results. The UI shows sanitized rich content; page scripts are never executed by this lookup.

`check_update` requires a configured HTTPS endpoint and public signing key. Without them it returns a clear unconfigured error. `install_update` is a separate explicit operation that rechecks, downloads, verifies/installs with the updater plugin and restarts. No endpoint, public key, release or successful update is fabricated. `set_encryption` delegates to the repository's actual optional encryption capability; an unavailable build must return a capability error.

## Platform and verification boundaries

Windows is the implemented capture/copy/paste target. Other platforms gate out Win32 source and return unsupported errors for native copy/paste; clipboard capture exposes its unsupported status. The portable repository, dialogs, window shell, settings, metadata lookup and updater remain independent of Win32.

A debug build honors `CLIPFLOW_DATA_DIR` for isolated smoke tests. Release builds always use the established managed data location; on Windows this is `%LOCALAPPDATA%/ClipFlow`, preserving migration access to the known legacy database. The runtime grants the asset protocol access to its actual managed directory, including a debug override.

Native pure-logic tests cover bounded Unicode and CF_HDROP reads, malformed DIB limits, multibyte CF_HTML offsets and full rich-format context, write/focus failures preventing injection, URL scheme rejection and page-title extraction. The 2026-11-02 integrated default-feature `cargo test --lib` run passed all nine native tests; one repository test initially failed and was reported to its owner. The first attempted native red runs were blocked by missing Windows SDK libraries; after the local SDK setup, the rich-format regression was reproduced failing and then passed after the fix. Check the final QA document for the final complete suite, clippy, build and real desktop smoke results. Unit tests do not establish reliable paste delivery into every external application, updater delivery without a real signed endpoint, or other-platform native behavior.

## Review corrections

Clipboard capture now returns a single immutable snapshot: clipboard owner/process metadata, content and sequence number are collected while the same clipboard-open guard is held. Source exclusions evaluate that snapshot, never an owner observed before reading the content. Pause and self-copy policy are evaluated again after the read and before managed assets are written. A regression reproduces an allowed editor being replaced by an excluded password manager and verifies that the password-manager snapshot is rejected.

Original-format copy no longer requires CF_UNICODETEXT. HTML-only, RTF-only and file-list imports publish every available original format independently. Unicode fallbacks are derived from HTML visible text, RTF text/control words and file paths; plain mode publishes only that fallback. Original RTF bytes and HTML formatting context remain available even when rich text needs a fallback.

Copy and paste share a runtime mutex across both windows. Windows may synthesize text/bitmap formats during `CloseClipboard`, advancing the sequence after `SetClipboardData`. After closing the write guard, the runtime reopens the clipboard, verifies that the listener still owns it and that every explicitly written format retains the expected bytes, then samples the final sequence under that read guard. It refuses another owner, replaced bytes or an unavailable verification guard. Immediately before Ctrl+V, the runtime aborts if the verified final sequence changed. Enter mode also checks the sequence before Enter. A regression verifies that an overwrite during focus restoration never calls input injection.

Sequential queues live in the native runtime, shared by library and popup. `set_queue{ids}` validates live clip IDs; `get_queue` and `queue-changed` use `{ids:[...]}`, while `get_state.queue` is the array. Queued paste carries `expected_queue_head` as a positive numeric clip ID. Under the shared paste lock, the runtime verifies that both the current queue head and requested clip still match before changing the clipboard. A successful queued paste advances that head; direct paste, copy and failure leave the queue intact. Two rapid requests for the same old head cannot both proceed. Soft-deleted clips fail the pre-write repository lookup. If usage recording fails after a successful OS action, the runtime logs the accounting error instead of falsely claiming that no shortcut was sent.

With metadata enabled, favicon lookup follows a validated `rel=icon` URL (respecting a declared base URL and the final page URL) or the origin's `/favicon.ico`. The same timeout and redirect limits apply. Icon responses are limited to 128 KB, decoded with a 1 MB allocation cap and 256px dimension limits, then reduced to a 32px PNG data URL in the separate `link_icon` field. An absent or malformed favicon does not block the page-title update. Application `source_icon` remains separate.

After these corrections, the integrated encryption-enabled Rust suite passed 49 tests, with the separately executed 50k benchmark intentionally ignored in the ordinary suite. Strict Windows clippy passed. Native integration covers rich text, PNG pixels, Unicode file lists, shared queue and encryption conversion. See final QA for final release results and boundaries.

The native smoke probe observed sequence 169 before writing, 170 after emptying, 171 after setting data and 174 after closing. A reproduced failing regression accepts the verified post-close sequence without accepting another clipboard owner or replaced format content. The rebuilt executable passed the actual external-editor paste roundtrip.

All clipboard reads and writes also share a process I/O gate. The listener uses a nonblocking attempt; contention schedules a one-shot 10ms retry timer, cancelled before retry or a newer update. It never blocks the listener during a writer's synchronous Windows ownership message. The write guard stays inside the gate through post-close verification, and clipboard guards cannot be moved across threads. This fixed a capture-enabled rich/image/file copy race reproduced by real Windows QA; the final six-case run kept capture enabled throughout.

The Library sets `dragDropEnabled:false` so WebView2 permits the frontend's HTML5 collection drops. A real mouse-driven native WebView drag was verified against the persisted collection ID. [Tauri's Windows requirement](https://v2.tauri.app/reference/config/#dragdropenabled).

Release QA exposed a second contention path: the listener opened the clipboard to discover that a self-generated update should be ignored, potentially blocking the target's paste read. The listener now skips a known nonzero self sequence before taking the I/O gate and checks again under that gate before opening. External and unknown/zero sequences still take the full immutable owner/content snapshot. This removes self-read contention without adding paste delays or weakening target/sequence checks.

## Global numbered paste

Windows registers Alt+1 through Alt+9 independently of the configurable popup shortcut. With the popup closed, each key chooses that position from live recent history and pastes into the foreground HWND/PID captured at the key press. A single worker handles requests in order, outside the UI thread. The paste uses the same format, modifier, clipboard-sequence and focus checks as ordinary paste. Numbered direct paste does not consume the sequential queue.

With the popup focused, the native shortcut forwards its number to that window, so filtered results and visible Alt-number badges stay consistent. Registered global keys bypass the local DOM key handler to prevent duplicate paste. Snippets with placeholders open their field form; raw placeholders are never sent directly. A missing numbered item reports an error without falling back to another item or changing the clipboard.

Registration conflicts identify the affected key while other successfully registered keys remain available. Alt+1–9 cannot be assigned to the popup shortcut on Windows. The app must be running, including in the tray.

Real Windows verification: `scripts/native-numbered-smoke.mjs` plus `tests/native_target.py` on an isolated debug profile. Five cases passed: closed-popup Alt+1 and Alt+2, filtered popup Alt+1 with exactly one insertion, placeholder-form routing, and unavailable Alt+9 preserving the clipboard/editor. Recorded results: [global hotkey evidence](qa-results/windows-numbered-shortcuts.json).

## Modifier-release regression

The original inject path waited only one second for Alt/Ctrl/Shift/Windows keys and did so after writing the clipboard and hiding the popup. A real 1.5-second Alt hold reproduced the reported error and no insertion.

Paste now waits for key release before clipboard writes or focus changes, with a cancellable 30-second maximum. Focus changes and Escape cancel the request. A second check before SendInput also validates the written clipboard sequence, so another copy cannot be injected accidentally. Cancellation does not reopen the popup. Keys are never forcibly released.

Verification: 55 encryption-enabled Rust tests passed, strict clippy passed, and six real Windows cases passed. Both direct Alt+1 and popup Alt+1 succeeded with a 1.5-second Alt hold. The fixture also verified that the clipboard sequence stayed unchanged while Alt was held. [Native evidence](qa-results/windows-modifier-release.json).
