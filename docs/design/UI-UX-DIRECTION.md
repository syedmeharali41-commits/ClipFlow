# ClipFlow — UI/UX redesign direction

Date: 2 November 2026  
Scope: Concept images + UX recommendations. Application source unchanged.

## Design brief

User ka brief: current project ka UI/UX weak aur functionality basic lagti hai; better interface ideas, concept images aur feature list chahiye.

Assumptions: primary platform Windows; designers, developers aur freelancers likely audience; local-first behavior aur fast keyboard paste preserve karna hai. Audience/product positioning abhi user-validated research nahi.

Success: user clip jaldi identify kare, accidentally paste na kare, purani clips organize kar sake aur capture/paste state samajh sake.

## Teen approaches

| Approach                                   | Structure                                                                                | Faida                                                              | Trade-off                                                                |
| ------------------------------------------ | ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------ | ------------------------------------------------------------------------ |
| **A. Quick panel + library — recommended** | Alt+V popup for paste; standard separate window for browsing, preview and organization.  | Daily paste focused rehta hai, richer features ko jagah milti hai. | Do windows ki focus/state policy carefully implement karni hogi.         |
| B. Popup only                              | Current small interface ko readable list, tabs aur expandable details se improve karein. | Sab se kam scope; simple utility.                                  | Collections, editing aur image preview limited space mein cramped honge. |
| C. Workspace only                          | Har invocation par full library window.                                                  | Organization aur preview ki ample jagah.                           | Har paste ke liye bari window context interrupt karti hai.               |

## Concept images

AI-generated design proposals; current application ke running screenshots nahi. Example clip titles, counts aur app labels illustrative hain. Rendered text, precise spacing aur contrast implementation mein independently verify honge. Images mein labels/icons proposed functionality hain, working features nahi.

Render-specific corrections: dark concept mein `Ctrl+K Search` hint aaya hai; neeche keyboard table canonical hai (`Ctrl+F` search, `Ctrl+K` actions). Light concept ka “3 images” sample label grouped capture ka requirement nahi; current model ek image per captured clip hai. Donon concepts mein icon contrast, long-label truncation aur exact hit-area sizes implementation review ka hissa honge.

### 01 — Graphite + Mint / recommended

![ClipFlow graphite and mint library with companion quick-paste panel](concept-01-graphite-mint.png)

Quiet graphite surfaces, readable off-white type aur mint sirf selected state/focus/primary action mein. Code/image work aur frequent keyboard use ke liye preferred direction. Main library left aur companion quick panel right dikhaya gaya hai.

### 02 — Warm Light / alternative

![ClipFlow warm light library with companion quick-paste panel](concept-02-warm-light.png)

Warm white, stone sidebar aur botanical green accents. Daytime/client-facing work ke liye calmer appearance. Architecture aur behavior same rakhein; theme switch layout ko change na kare.

## Information architecture

```text
ClipFlow
├── Quick paste (Alt+V)
│   ├── Search + type filters
│   ├── Recent matching results
│   ├── Selected clip actions
│   └── Open library
└── Library (standard window)
    ├── All clips
    ├── Pinned
    ├── Snippets
    ├── User collections
    ├── Trash (when Undo/Trash ships)
    ├── Privacy & storage
    └── Settings
```

Type filters are the same source of truth in both windows. Collections and snippets future features hain; tab labels active backend support ke saath hi ship hon.

## Quick-paste panel

- Target default approximately **460×620 logical pixels**, existing **380×530** size as compact/minimum supported layout. Work area aur DPI ke mutabiq clamp karein; user size remember ho.
- Top: ClipFlow identity, capture status/pause, Open library. “Capture on” aur “Paused” text se bhi distinguish hon.
- Main search: approximately 40px height; search input open par focus aur select existing query kare, based on defined reset behavior.
- One simple type-filter row; overflow par More menu. Long labels ya counts ko tiny text mein compress na karein.
- 5–7 readable results typical default target; row ~64–72px, primary title + short preview + source/time. Screen height ke mutabiq scrolling allowed.
- Image row mein ~48px thumbnail; full 180px image list mein avoid karein. Preview action se larger view aaye.
- Selected row mein subtle fill + visible leading marker/focus outline; hover aur keyboard selection visually distinct hon.
- Footer: current last target, Enter paste, Ctrl+Enter copy, Esc close. Target unavailable ho to “Copy selected clip” fallback.
- Popup mein single click paste preserve kiya ja sakta hai, lekin pointer-down se pointer-up tak result identity stable rakhein. Hover se keyboard selection unexpectedly jump na kare.
- Blur par dismiss popup, jab nested menu/edit/permission interaction active na ho. Backend aur frontend same mode-aware policy use karein.

## Full library workspace

- Default approximately **1180×780 logical pixels**, resizable; no forced always-on-top. Regular taskbar entry aur native Windows minimize/maximize/close controls.
- Sidebar ~184–208px: Library entries, collections, privacy/storage and settings. Sidebar collapse support kare.
- Clip list ~340–400px: search, type filters, Today/Yesterday/date groups, source and relative time. Exact timestamp preview mein available ho.
- Flexible detail area, ideally >=360px: readable full text/image/code, metadata, tags/collection and actions.
- Library row click **select/preview** kare; explicit Paste action target app mein paste kare. Popup aur library ka different click behavior onboarding aur labels mein clear ho.
- Detail panel mein Copy, Paste and More. Pin/edit secondary toolbar mein; Delete primary paste ke bilkul saath default visible destructive button na ho.
- Narrow width (<~980px) par sidebar collapse aur preview drawer; chhoti window mein teen columns squeeze na karein. Breakpoints content fitting par tune hon.
- Source process ko friendly display name dein, fallback executable name. Unknown source ko honest “Unknown app” label.
- Last target native handle se verify ho; stale/closed target ka label active paste promise na banaye.
- Privacy/storage aur settings library views hon; primary flow ko modal-over-modal stack mein na badlein.

## Visual tokens — intended values

Actual UI mein semantic CSS variables use karein. Concept image se pixel sampling ko design-system source of truth na banayein.

| Token                   | Graphite + Mint | Warm Light |
| ----------------------- | --------------- | ---------- |
| Canvas                  | `#101315`       | `#EAE7E1`  |
| Main surface            | `#171C20`       | `#FBFAF7`  |
| Raised/hover surface    | `#20272C`       | `#F1F0EA`  |
| Primary text            | `#EDF2F0`       | `#202721`  |
| Secondary text          | `#A6B2B9`       | `#5E685E`  |
| Accent / primary button | `#8EE3BC`       | `#285C43`  |
| Text on primary         | `#102017`       | `#FFFFFF`  |
| Selected surface        | `#1B3027`       | `#E5EDE4`  |
| Border                  | `#37434A`       | `#D5D2C9`  |

- Typography: installed Segoe UI Variable/Segoe UI with system fallback; code uses Cascadia Code/Consolas. Offline startup external font request par depend na ho.
- Main content 14–15px; metadata 12–13px; section title 20–22px. Tiny all-caps badges reduce karein.
- Spacing scale 4/8/12/16/24/32. Outer window radius ~12px, inner controls ~6–8px. Dense rows aligned dividers use karein.
- Existing Lucide set retain karke stroke/size consistent rakhein. Context-menu emojis ko same icon family se replace karein.
- Pointer action targets >=32×32px; touch-facing targets >=44×44px. Body text contrast >=4.5:1; focus/meaningful UI boundaries >=3:1 on adjacent surfaces.
- Borders low-contrast decorative separators ho sakte hain; focus aur active affordances sirf un par depend na karein.

UI/UX Pro Max local search se dark high-contrast utility aur dense spacing input mila. Us ka generic marketing hero/CTA layout, remote font import aur decorative glow is desktop app ke liye reject kiye gaye. Final palette/layout product-specific design judgment hai.

## Keyboard behavior

| Shortcut                | Proposed result                                                                                      |
| ----------------------- | ---------------------------------------------------------------------------------------------------- |
| Alt+V                   | Global toggle quick panel; configurable and conflict-checked.                                        |
| Type / digits in search | Query input, never accidental paste.                                                                 |
| Arrow Up / Down         | List selection while list/search navigation applies; text editor mein caret behavior preserve ho.    |
| Enter                   | Popup mein selected clip paste; template fields required hon to form open.                           |
| Alt+1…9                 | Popup ke visible results ka quick paste, text entry ko interfere kiye baghair.                       |
| Ctrl+Enter              | Selected clip copy, without simulated paste. Proposed addition.                                      |
| Ctrl+I                  | Preview/details, current familiar binding retain.                                                    |
| Ctrl+F                  | Search focus in active ClipFlow window.                                                              |
| Ctrl+K                  | Action menu, when implemented.                                                                       |
| Esc                     | Nested menu/dialog → query clear → popup close; ek press ek layer. Library ko silently hide na kare. |

Exact shortcut behavior disabled/loading/empty states mein bhi defined ho. Context menu ke advertised shortcut ka real handler hona chahiye. Editable targets, IME composition aur key modifiers properly guard hon.

## States jo design ke saath chahiye

| State                      | UI behavior                                                                                                         |
| -------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| First use                  | “Copy text or an image, then press Alt+V.” Privacy/retention choice aur shortcut help.                              |
| No search results          | Query show ho, Clear search action; normal empty-history copy repeat na ho.                                         |
| Capture paused             | Persistent text indicator + Resume; old clips still available.                                                      |
| Loading history            | Stable list area; delayed loading par restrained placeholder. Har instant query par flashing skeleton avoid karein. |
| Native capture unavailable | Specific error + Retry; normal empty list ki tarah present na karein.                                               |
| Paste dispatch failure     | Panel open rahe/reopen ho, clear cause if known, Retry/Copy selected clip.                                          |
| Target unavailable         | Verified target na mile to copy fallback; stale application name avoid.                                             |
| Deleted                    | Undo toast, Trash policy ke mutabiq recoverability.                                                                 |
| Missing image file         | “Image file is missing”, metadata and remove action; broken image icon alone nahi.                                  |
| Storage limit              | Usage + proposed cleanup scope; pinned protection clear.                                                            |
| Search live update         | Stable selected item ID; new capture list ko jump ya wrong item paste na karwaye.                                   |

## Motion aur accessibility

Panel reveal ~120–160ms opacity + 4–6px translation; control feedback ~100–150ms. Keyboard navigation aur paste action animation completion ka wait na karein. List par decorative stagger, pointer spotlight, heavy backdrop blur aur smooth-scroll inertia avoid karein.

Reduced-motion mein movement remove karein. Focus indicators, semantic buttons, accessible names, list selection announcements aur menu keyboard navigation required hon. Text preview selectable ho; app-wide `user-select: none` content reading/copying block na kare.

## Suggested implementation boundaries

Yeh design handoff hai, approved implementation plan nahi. Aane wale implementation mein active app ko `QuickPasteWindow`, `LibraryWindow`, shared clip store/query layer aur `ClipPreview`/actions mein divide karna sensible hai. UI-only success states native command results ke saath tied hon.

Current stack retain karein; Electron leftovers ko native Tauri adapters se replace ya remove karein, bina unhein live functionality assume kiye. Two-window state shared native events/database se synchronize ho. Existing source mein is task ke dauran changes nahi kiye gaye.

## Evidence aur research limits

- Baseline: repository code inspection, not a rendered before screenshot or user testing.
- Mobbin search paid-plan requirement ki wajah se unavailable tha. Koi unseen reference screen cite/copy nahi ki gayi. [Mobbin plans](https://mobbin.com/pricing)
- Both concepts built-in ImageGen se generate huay. Exact prompts: [IMAGE-PROMPTS.md](IMAGE-PROMPTS.md).
- Native paste, DPI scaling, keyboard accessibility, contrast aur startup performance ko implementation ke waqt verify karna hoga; mockup se passing results infer nahi kiye gaye.
- Prioritized feature list aur official technical links: [FEATURE-ROADMAP.md](FEATURE-ROADMAP.md).
