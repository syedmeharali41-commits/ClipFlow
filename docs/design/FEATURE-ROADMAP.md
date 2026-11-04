# ClipFlow — feature ideas aur priority roadmap

Date: 2 November 2026  
Status: Rebuild se pehle ka archived design proposal. Naye build ki implemented list [FEATURES.md](../FEATURES.md) aur verification [QA report](../05-qa.md) mein hai.
Audience assumption: Windows par kaam karne wale designers, developers aur freelancers.

## Meri recommendation

ClipFlow ko ek fast **clipboard + reusable snippets workspace** banayein. Roz ke paste ke liye chhota `Alt+V` panel ho; organization ke liye alag library window. Is se app ka basic kaam tez rahega aur features barhne par popup crowded nahi hoga.

Sab se pehle reliable paste, readable UI aur keyboard behavior. Us ke baad collections, snippets, text transforms aur better search. OCR aur paste queue agla step hain. AI/cloud ko optional late-stage work rakhein.

Visual concepts aur screen details: [UI/UX direction](UI-UX-DIRECTION.md).

## Abhi project mein kya hai

Yeh inventory source inspection par based hai; native app ko run karke verify nahi kiya gaya.

| Capability          | Source mein current status                                                                                                                |
| ------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| Clipboard history   | Rust listener text aur images capture karta hai; SQLite metadata aur disk par images save hoti hain.                                      |
| Code classification | Text heuristics se code detect hota hai; proper language detection nahi.                                                                  |
| Search              | Backend preview/full text par `LIKE` search karta hai.                                                                                    |
| Filters             | All, Text, Images, Code, Pinned.                                                                                                          |
| Actions             | Paste, copy, pin/unpin, delete, details, storage info, clear unpinned.                                                                    |
| Keyboard            | Alt+V, arrows, Enter, Escape, Ctrl+I; numeric quick paste focus-dependent hai.                                                            |
| Source app          | Process filename record hota hai; browser tab ya website identity nahi.                                                                   |
| Settings/backup     | Purane `window.electronAPI` components milte hain, lekin active Tauri App se connected nahi. Inhein shipped Tauri features nahi samajhna. |
| Browser preview     | Do sample clips hain; native commands browser mode mein mostly no-op hain.                                                                |

## Pehle solve karne wale issues

| Masla                                            | Code evidence                                                                                 | Product impact                                                                     |
| ------------------------------------------------ | --------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| UI bohat compressed                              | `App.css`: 9–11.5px metadata/tabs, 28px search, tiny action icons; window 380×530 fixed.      | Readability aur click accuracy kam hoti hai.                                       |
| Images list ko dominate karti hain               | `.card-image-wrapper` ki fixed height 180px.                                                  | Ek image ke baad recent text dhoondhne ke liye zyada scroll.                       |
| Quick-paste hint misleading                      | Search auto-focus hota hai; bare 1–9 search focus mein type hote hain, paste nahi.            | User shortcut samajh nahi pata.                                                    |
| Active filters ke against new rows aa sakti hain | `App.tsx` clipboard event ko current search/tab check kiye baghair prepend karta hai.         | Search results aur tab contents inconsistent ho sakte hain.                        |
| Pin order temporarily inconsistent               | UI pin boolean change karti hai; backend pinned-first sort karta hai.                         | “Pinned to top” ke baad item foran top par nahi aa sakta.                          |
| History ka sirf pehla batch                      | Native default limit 100 hai; frontend mein next page nahi.                                   | Database mein saved purani clips browse karna incomplete hai.                      |
| Paste error hide ho sakti hai                    | `lib.rs` ka `paste_clip` clipboard-write result discard karta hai.                            | Stale clipboard paste hone ka risk; success feedback par trust kam.                |
| Settings aur native shell disconnected           | Old Electron calls active Tauri commands ka hissa nahi.                                       | Backup/retention settings ko sirf UI bana kar functional nahi kaha ja sakta.       |
| Auto-hide modal policy se conflict               | Rust focus-loss handler window hide karta hai; frontend modal guard isay override nahi karta. | Editing/settings/recovery ke liye mode-specific focus policy chahiye.              |
| Image duplicate check weak                       | DB latest image ka size + dimensions compare karta hai.                                       | Different images same size/dimensions par galti se duplicate samjhi ja sakti hain. |

Code references: [active App](../../src/App.tsx), [styles](../../src/App.css), [native window config](../../src-tauri/tauri.conf.json), [native commands](../../src-tauri/src/lib.rs), [database](../../src-tauri/src/db.rs), [legacy settings](../../src/features/settings/SettingsPanel.tsx).

## 32 feature aur improvement ideas

Priority: **P0** = foundation, **P1** = useful next release, **P2** = power features, **P3** = optional expansion.  
Effort: S/M/L relative scope hai, time estimate nahi. Existing/fix aur new features alag mark hain.

### P0 — daily use ko trustworthy banayein

| ID   | Feature                          | User ko faida / expected behavior                                                                                                                                 | Type                     | Effort |
| ---- | -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------ | ------ |
| CF01 | Reliable capture, copy aur paste | Clipboard write fail ho to paste trigger na ho; retry/copy fallback mile. Last target ki validity check ho. Capture bounded reads aur valid image sizes use kare. | Existing upgrade         | M      |
| CF02 | Clear keyboard interaction       | Search mein digits type hon; `Alt+1…9` visible results paste karein; focus, arrows, Escape aur shortcuts har screen par consistent hon.                           | Existing upgrade         | M      |
| CF03 | Consistent live history          | Search/tab filters live capture par preserve hon, pin order immediately update ho, next batches load hon, async responses stale state overwrite na karein.        | Existing fix             | M      |
| CF04 | Readable quick-paste panel       | 14px primary text, usable hit areas, compact image thumbnails, clear selection, resize/density options aur shortcut footer.                                       | Existing redesign        | M      |
| CF05 | Working Tauri settings           | Real persisted settings for shortcut, startup, appearance and capture; shortcut conflict/save error visible ho. Legacy Electron screen migrate ho.                | Legacy port + new wiring | M      |
| CF06 | Pause capture + excluded apps    | One-click pause; timer/manual resume; app denylist capture aur persistence se pehle apply ho. State tray aur popup donon mein visible ho.                         | New                      | M      |
| CF07 | Undo delete + Trash              | Single delete ke baad Undo; configurable short Trash retention. Permanent delete aur bulk clear exact scope batayein.                                             | New                      | M      |
| CF08 | Tray + first-run walkthrough     | Tray se Open library, Pause, Settings, Quit; onboarding mein copy → Alt+V → paste practice aur privacy choice.                                                    | New                      | M      |

### P1 — basic history se useful workspace

| ID   | Feature                         | User ko faida / expected behavior                                                                                                                             | Type                       | Effort |
| ---- | ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------- | ------ |
| CF09 | Full library workspace          | Sidebar + list + preview; single click preview select kare, explicit action paste kare. Window blur par hide na ho.                                           | New mode                   | L      |
| CF10 | Collections + tags              | Client replies, Design assets, Code snippets jaisi user-created collections. Suggested model: ek primary collection aur multiple tags per clip.               | New                        | M      |
| CF11 | Reusable snippets + templates   | Saved replies, addresses, briefs; title aur search aliases; `{{client}}` jaise fields ka form paste se pehle aaye.                                            | New                        | L      |
| CF12 | Paste actions + text transforms | Plain text, trim whitespace, change case, remove empty lines, clean URL tracking parameters. Preview aur explicit apply; original safe rahe.                  | New                        | M      |
| CF13 | Better search                   | Full-text search, matched text highlight, source/date/type filters; fuzzy title matching ko separate enhancement rakhein.                                     | Existing upgrade           | M      |
| CF14 | Content-based deduplication     | Text/content hashes; identical image bytes/decoded pixels par intentional policy. Re-copy par last-copied time update ho, user metadata preserve ho.          | Existing upgrade           | M      |
| CF15 | Retention + storage controls    | Never / 1 / 7 / 30 / custom days, history cap, disk quota. Pinned/snippets default protected; cleanup preview aur policy explanation.                         | Legacy port + new behavior | M      |
| CF16 | Complete backup + restore       | DB metadata ke saath actual image files aur snippets/settings archive hon. Restore preview, version check, merge/replace choice aur corrupt archive feedback. | Legacy port + new backend  | L      |

### P2 — meaningful power features

| ID   | Feature                          | User ko faida / expected behavior                                                                                                                                     | Type             | Effort |
| ---- | -------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------- | ------ |
| CF17 | Paste queue                      | Multiple clips ko chosen order mein queue karein; har explicit Next paste par sirf ek item, progress aur skip/stop controls.                                          | New              | L      |
| CF18 | Multi-select + merge             | Clips select karke separator/newline ke saath combine, preview, copy, tag, collection move ya delete.                                                                 | New              | M      |
| CF19 | Offline OCR                      | Screenshot se text extract; user-triggered job, progress/cancel, language selection aur editable result. Original image preserve rahe.                                | New              | L      |
| CF20 | Link previews                    | Local URL/domain parsing pehle; remote title/favicon fetch separate opt-in aur per-link action ho. URLs silently network par na jayen.                                | New              | M      |
| CF21 | Code-aware preview               | Language label, syntax highlighting, line numbers, wrap toggle, valid JSON prettify; code kabhi execute na ho.                                                        | Existing upgrade | M      |
| CF22 | Image utilities                  | Full-resolution zoom, save as PNG/JPEG, copy image, dimensions, crop/annotation as explicit derived copy.                                                             | Existing upgrade | L      |
| CF23 | Smart content types              | URL, email, color, JSON, path ko recognize karke appropriate safe preview/action; manual override mile.                                                               | New              | M      |
| CF24 | Collection import/export         | Selected collection ko portable local archive; included clips/images ka preview aur duplicate handling.                                                               | New              | M      |
| CF25 | Simple capture rules             | Example: VS Code clips → Code collection. Priority, enable/disable, exclusions aur “test on this clip”; original content automatically rewrite na ho.                 | New              | L      |
| CF26 | Sensitive-content handling       | App exclusions ke saath optional local secret-pattern detection, masked preview aur exclude-from-retention rules. Detection best-effort ho; secure vault claim na ho. | New              | L      |
| CF27 | Action menu / command palette    | `Ctrl+K` se current clip actions aur collection moves; keyboard discoverability, no arbitrary shell execution.                                                        | New              | M      |
| CF28 | Theme, density + language polish | System/light/dark, comfortable/compact, high contrast, reduced motion; Urdu text ka proper RTL content preview. Full app localization separate task.                  | New              | M      |
| CF32 | File/path clips + drag and drop  | Native file-list format support; metadata/path ko copied text se distinguish karein, missing-file state dikhayein. Export/drop temp file lifecycle explicit ho.       | New              | L      |

### P3 — optional; foundation ke baad

| ID   | Feature                      | User ko faida / expected behavior                                                                                                                                                 | Type                  | Effort |
| ---- | ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------- | ------ |
| CF29 | Optional AI transforms       | Rewrite, summarize, translate through an explicit preview flow. Local-model capability device-dependent; cloud provider ko data bhejne se pehle selected content disclose karein. | New, optional network | L      |
| CF30 | Opt-in encrypted device sync | Selected collections/snippets sync hon; key recovery, device removal, conflicts aur deletion propagation pehle design hon.                                                        | New service           | L      |
| CF31 | Shared team snippets         | Separate shared collections, roles aur change history. Personal clipboard history automatically share na ho.                                                                      | New service           | L      |

## Release order

1. **Foundation:** CF01–CF08. Real capture/paste, filter correctness, keyboard and readable popup establish karein.
2. **Workspace:** CF09–CF16. Collections, saved replies, transforms, search, storage aur backup.
3. **Power workflows:** CF17–CF28 + CF32. Demand ke mutabiq queue, OCR, image/code tools.
4. **Optional services:** CF29–CF31. AI/sync/team apni requirements aur cost validation ke baad.

Solo build ke liye pehla useful slice: CF01–CF06, phir CF09–CF13. Undo/tray ko early follow-up dein; services start karne se pehle P0 complete karein.

## Top features ke acceptance checks

- **Reliable paste:** failed clipboard write par Ctrl+V simulate na ho; original target unavailable ho to panel copy fallback aur clear error de. OS input dispatch ko target app mein content appear hone ka proof na samjhein; “Pasted” claim target acknowledgment ke baghair avoid karein.
- **Keyboard:** `invoice 2026` search karne se koi accidental paste na ho; `Alt+2` current visible second result ko target kare; editable fields aur nested dialogs shortcut conflicts se protected hon.
- **Live state:** Images tab mein text capture visible row na banaye; search active ho to unrelated clip result na bane; pin/unpin correct position preserve kare; 100 se zyada history browse ho.
- **Popup:** 380px minimum width aur 100/150/200% Windows scaling par text/actions clip na hon; image thumbnail row text row jitni predictable height rakhe.
- **Privacy:** excluded application ki copy database/image directory/search index mein persist na ho. Pause ka state restart policy ke mutabiq restore ho; UI aur backend same truth use karein.
- **Undo:** row/image Trash mein hon jab tak Undo available hai; undo metadata aur file restore kare; permanent clear apne scope ka exact count dikhaye.
- **Snippets:** missing template fields paste ko rokein; filled result preview ho; inserted values original template overwrite na karein.
- **Backup:** another clean profile par image + text + snippets restore hon; missing assets, corrupt archive, path traversal aur unsupported version safe error dein.
- **OCR:** supported local language pack ke saath no network; language pack missing ho to installation/status explain ho; low-confidence result editable ho.
- **Queue:** Next paste target change par pause/re-confirm kare; Escape queue state ko destroy kiye baghair popup band kare; app uncontrolled repeated paste na kare.

## Technical feasibility aur dependencies

- React + TypeScript + existing CSS, Tauri 2 + Rust + SQLite stack retain karein. UI proposal framework migration require nahi karta.
- CF05 native settings persistence/commands ka kaam hai; purana Electron UI copy karna kaafi nahi. Startup/hotkey changes OS integration aur conflict reporting require karte hain.
- CF09 ke liye popup aur library ko separate native window policies chahiye. Current single window fixed, always-on-top aur blur par hidden hai; full library standard resizable window ho.
- CF13 ke liye SQLite FTS5 candidate hai. Shipped SQLite build mein extension availability verify karein. FTS5 full-text indexing hai; typo tolerance/fuzzy matching apna separate layer hoga. [SQLite documentation](https://www.sqlite.org/fts5.html)
- CF11/CF10 ke liye collections/tags/snippets ki schema migration aur backup format versioning chahiye. Existing clips ka migration data preserve kare.
- CF14 dedup ke liye size/dimensions se content identity infer na karein. Hash policy text normalization aur image encoding differences ko explicitly define kare.
- CF19 ke liye on-device OCR provider ka Windows version, installed language packs, packaging/permissions aur Rust bridge spike karein; har device par support assume na karein.
- CF16/CF24 mein images SQLite ke bahar stored hain; DB-only copy complete backup nahi. Live WAL database ka consistent snapshot chahiye.
- CF07/CF15 mein Trash, retention, pinned protection aur manual permanent deletion ka shared policy define karein. Image file references transactionally consistent hon.
- Source app currently executable name hai. “Paste to Chrome” last captured foreground process ka label ho sakta hai; Gmail/tab identity tab tak claim na karein jab tak real integration na ho.
- Remote AI, link fetch aur sync baseline offline behavior se explicitly opt-in departures hain. Local operations mein internet compulsory na banayein.

## Product positioning

Windows clipboard history already history/pinning ka familiar baseline deta hai. ClipFlow ki value **searchable long-term collections + reusable snippets + predictable keyboard paste** par banayein. [Microsoft clipboard documentation](https://support.microsoft.com/en-us/windows/apps/using-the-clipboard)

Plain-text/format transformations useful precedents hain; PowerToys Advanced Paste bhi is category ka official example hai. ClipFlow ke liye recommendation is project ke workflow se nikli hai; yeh screenshot-based competitor comparison nahi. [Microsoft Advanced Paste documentation](https://learn.microsoft.com/en-us/windows/powertoys/advanced-paste)

## Filhal backlog se bahar rakhein

- Social feed, chat, billing dashboard aur decorative productivity analytics.
- Background mein clipboard content cloud ko bhejna.
- Full image editor, full IDE ya arbitrary script runner.
- Features ke sirf decorative buttons jo native backend se connected na hon.

## Research aur verification note

Skills used: Brainstorming, redesign-existing-projects, UI/UX Pro Max, ImageGen, verification-before-completion; Mobbin best-practices/search consulted. Mobbin search paid-plan requirement par refused hua, is liye koi Mobbin screen ya reference claim use nahi kiya gaya.

Source-code inspection aur official technical documentation se recommendations banayi gayi hain. Runtime UX, application build, performance aur native paste correctness is design-only task mein test nahi kiye gaye. Generated concept images proposed future UI hain; current app ke screenshots nahi.
