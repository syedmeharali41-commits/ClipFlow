# ClipFlow 2.0 ⚡

> **Ultra-Fast, Native Smart Clipboard Manager for Windows**  
> Rebuilt from scratch with **Tauri 2.0**, **Rust**, **React 18**, and **SQLite (WAL Mode)**.

---

## 🚀 Key Highlights & Improvements

* **⚡ Ultra-Lightweight**: Consumes only **~15MB – 25MB RAM** (compared to 200MB+ in Electron).
* **💎 Premium Fluent Dark UI**: Built with React 18, TypeScript, and modern Windows 11 Fluent dark styling.
* **⚡ 1 to 9 Quick Paste**: Press `Alt + V` followed by `1`, `2`, ..., `9` to instantly paste recent items without navigation.
* **🖼️ Structured Lifetime Image & Text Storage**:
  * SQLite database (`%LOCALAPPDATA%\ClipFlow\data\clipboard.db`) tracks metadata, search indexes, character counts, and timestamps.
  * Images are stored on disk in structured folders: `%LOCALAPPDATA%\ClipFlow\images\YYYY-MM\` (Zero database bloat!).
* **⌨️ Zero-Lag Win32 Paste Simulation**: Automatically restores focus to the active target window and executes `Ctrl + V` steadily.
* **🔒 100% Offline & Private**: All data resides locally on your PC.

---

## 🛠️ Tech Stack

* **Shell & Core**: [Tauri 2.0](https://tauri.app/) (Rust core using native Windows Edge WebView2)
* **Frontend**: React 18, TypeScript, Vite, Lucide Icons
* **Database**: Embedded SQLite via `rusqlite` in WAL (Write-Ahead Logging) mode
* **Native Windows APIs**: `AddClipboardFormatListener`, `GetForegroundWindow`, `keybd_event`

---

## 💻 Running the App

### 1. Development Mode:
```bash
npm run tauri dev
```

### 2. Build for Production:
```bash
npm run tauri build
```
Creates a tiny standalone installer in `src-tauri/target/release/bundle/`.

---

## ⌨️ Shortcuts

* `Alt + V`: Open / Toggle ClipFlow Popup
* `1` to `9`: Instant Quick Paste
* `↑` / `↓` Arrow Keys: Navigate Clips
* `Enter`: Paste Selected Clip
* `Esc`: Hide Popup
