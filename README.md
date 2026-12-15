<div align="center">

# ⚡ Endfex

**A lightweight (~5 MB), high-speed, zero-telemetry desktop file explorer for Windows — built in Rust with `eframe` / `egui`.**

[![CI](https://github.com/Sankreaa/EndFex/actions/workflows/ci.yml/badge.svg)](https://github.com/Sankreaa/EndFex/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-Edition%202024-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows-0078D6.svg)](#build--run)

</div>

---

## ✨ Why Endfex?

Windows File Explorer is heavy, single-featured, and often freezes on large folders. **Endfex** packs modern power-user workflows into a **single ~5 MB native executable** with off-thread scanning, zero telemetry, and instant responsiveness.

| | Windows File Explorer | **Endfex** |
| :--- | :--- | :--- |
| **Footprint** | Heavy OS shell process | **~5 MB single `.exe`**, low RAM & GPU usage |
| **Tabs & Panes** | Basic tabs, no split view | **Draggable tabs**, `Ctrl+Shift+T` reopen, **Dual-Pane Split View** |
| **View Modes** | List & Icons | **List, Grid, Tree, Miller Columns & Treemap** |
| **Search & Duplicates** | Slow Windows Search | **Fuzzy + Operator Search**, content search & **BLAKE3 Duplicate Finder** |
| **Downloads** | Manual cleanup | **Auto-Sort Downloads** with custom extension rules |
| **Privacy** | Telemetry / cloud prompts | **100% offline, MIT open-source** |

---

## 🚀 Key Features

### 🧭 Navigation, Views & Organization
- **Borderless Windows 11 Titlebar & Multi-Tab:** Draggable tab reordering, tab duplication, `Ctrl+Shift+T` reopen closed tab, and automatic tab/window session restore.
- **5 View Modes:** Switch seamlessly between **List**, **Grid**, **Tree**, **Miller Columns**, and **Treemap** (with per-folder view & sort memory).
- **Collapsible & Grouped Pinned Folders:** Dedicated **Pinned Folders** sidebar section with custom expandable groups, **Folder Colors**, and drag-and-drop onto sidebar items or breadcrumb segments.
- **Home Dashboard:** Quick-access cards, drive & mapped network drive (`DRIVE_REMOTE`) capacity bars, and recent items.

### 🖱️ File Explorer-Grade Interactions
- **Modern Right-Click Context Menu:** Header card with file badge/metadata, 4 quick-action tiles (`Copy`, `Cut`, `Paste`, `Rename`), inline colored **Tags**, shortcut pills, **Open With...**, **Convert Image** (`PNG` / `JPG` / `WebP`), and **Move to Recycle Bin**.
- **Empty-Space Context Menu & Marquee Selection:** Right-click empty folder space for `New`, `Paste`, `Sort`, `Refresh`, `Terminal`, and `Properties`; click-and-drag to rubber-band select multiple items.
- **Windows `ShellNew` `+ New ▾` Menu:** Left-click `+ New ▾` for New Folder, Shortcut (`.lnk`), installed Windows `ShellNew` templates (`.docx`, `.xlsx`, `.pptx`, `.rar`, `.zip`, etc.), built-in templates, and Custom File—with automatic inline rename (`F2`).
- **Full Drag & Drop:** Internal drag-drop between panes/tabs/breadcrumbs, external drop-in, and native Windows **OLE `DoDragDrop`** drag-out to Desktop, browsers, or other apps.

### ⚡ Power Tools & Automation
- **Auto-Sort Downloads & System Tray:** Watches `Downloads` in the background (ignoring `.crdownload`/`.part`/`.tmp` partial downloads) and sorts finished files into category folders or custom extension rules, with optional **Minimize to Tray**.
- **Automatic Native Thumbnails + Persistent Disk Cache:** Lazily extracts Windows Shell thumbnails (`IShellItemImageFactory`) for images, videos, PDFs, PSDs, and `.exe`/`.lnk` icons, cached on disk with `blake3`.
- **Rich Details Preview & Quick Look (`Space`):** Rendered Markdown, syntax-highlighted code, CSV tables, ZIP contents, Hex dump for binary files, and image dimensions.
- **Transfer Progress + On-Demand UAC:** Chunked copy progress bar (`MB/s`) with **Cancel**, plus automatic Windows UAC fallback when copying/moving to protected folders like `Program Files`.
- **Developer & Cleanup Suite:** **Git branch & status badges** (`M`, `?`, `A`, `D`), **Open in Code** quick-launch, **Folder Diff** (Split View), **Inline Terminal (`Ctrl+\``)**, **BLAKE3 Duplicate Finder**, **Smart Cleanup**, **Organize Screenshots (`YYYY-MM`)**, **Checksums (MD5 / SHA-256 / BLAKE3)**, **Bulk Rename**, and **Symlink/Hardlink** creator.
- **Optional Elevated NTFS USN Index:** Main UI always stays unprivileged (matching Arke's security model), with an optional on-demand `--build-usn-index` UAC helper for fast cross-drive indexing.

---

## 🔍 Search & Filter Operators

- **Type-Ahead Jump:** Start typing anywhere in the file list to jump directly to matching filenames.
- **Structured Operators:** Combine `ext:pdf`, `size:>5mb`, `size:<500kb`, or `kind:image|pdf|doc|archive|video|audio|folder` with fuzzy text.
- **Recursive Content Search:** Press `Enter` in the search box with `isi:<text>` or `content:<text>`.

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+K` | Open Command Palette |
| `Ctrl+Shift+F` | Open Global Fuzzy Search |
| `Ctrl+F` | Focus Search (`Enter` for deep/content search) |
| `Ctrl+T` / `Ctrl+W` / `Ctrl+Shift+T` | New Tab / Close Tab / Reopen Closed Tab |
| `Ctrl+Shift+S` | Toggle Split View (Dual Pane) |
| ``Ctrl+` `` | Toggle Inline Terminal Panel |
| `Ctrl+H` / `Ctrl+D` | Toggle Hidden Files / Dark-Light Theme |
| `Ctrl+A` / `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Select All / Copy / Cut / Paste |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `F2` | Inline Rename / Bulk Rename |
| `Del` | Move to Recycle Bin |
| `Space` / `Alt+Enter` | Quick Look / File Properties |
| `Alt+Left` / `Alt+Right` / `Backspace` | Back / Forward / Up |
| `Ctrl+Shift+N` / `F5` | Create New Folder / Refresh |

---

## 🛠️ Build & Run

Requires [Rust](https://www.rust-lang.org/tools/install) (Edition 2024).

```bash
# Run unit tests
cargo test

# Build optimized release executable (target/release/endfex.exe)
cargo build --release
```

### Portable Mode
Create an empty file named `portable` (no extension) next to `endfex.exe` to store `config.json` in the same folder instead of `%APPDATA%\endfex\`.

---

## 📄 License

Distributed under the [MIT License](LICENSE). Contributions and Pull Requests are welcome!
