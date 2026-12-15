<div align="center">

# ⚡ Endfex

**A blazingly light (~5.3 MB), zero-telemetry, power-user File Explorer for Windows — written in pure Rust (`eframe` / `egui`).**

[![CI](https://github.com/Sankreaa/EndFex/actions/workflows/ci.yml/badge.svg)](https://github.com/Sankreaa/EndFex/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-Edition%202024-orange.svg)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows-0078D6.svg)](#%EF%B8%8F-build--run)

[Preview](#-preview) • [Features](#-key-features) • [Themes & Settings](#-themes-customization--windows-integration) • [Operators](#-search--filter-operators) • [Shortcuts](#%EF%B8%8F-keyboard-shortcuts) • [Architecture](#-architecture) • [Build](#-build--run)

</div>

<p align="center">
  <img src="assets/preview.png" alt="Endfex Preview" width="880" />
</p>

---

## ✨ Why Endfex?

Windows File Explorer is heavy, inconsistent across views, and often stalls on huge directories. **Endfex** brings modern workflows, developer utilities, and automated file organization into a **single ~5.3 MB native `.exe`** with zero background telemetry and low RAM/CPU/GPU footprint.

| | Windows File Explorer | **Endfex** |
| :--- | :--- | :--- |
| **Binary & Footprint** | Heavy OS shell host | **~5.3 MB single `.exe`**, LTO + `opt-level = "z"`, idle-friendly rendering |
| **Tabs & Dual Pane** | Basic tabs, no split pane | **Draggable tabs**, `Ctrl+Shift+T` reopen closed tab, **Split View (`Ctrl+Shift+S`)** |
| **View Modes** | List & Icons | **List, Grid (2D arrow nav), Tree, Miller Columns & Treemap** |
| **Search & Duplicates** | Slow OS indexers | **Fuzzy + Operator Search**, content scan & **BLAKE3 Duplicate Finder** |
| **Context Menu & New** | Legacy/slow shell menu | **Redesigned modern menu**, inline tags, image converter & `ShellNew` templates |
| **Automation** | Manual sorting | **Auto-Sort Downloads** with custom rules + optional **System Tray** |
| **Privacy** | Telemetry / cloud nags | **100% offline, open-source (MIT)** |

---

## 🚀 Key Features

### 🧭 Navigation, Views & Organization
- **Custom Windows 11 Titlebar & Multi-Tab:** Drag-to-reorder tabs, tab duplication, `Ctrl+Shift+T` reopen closed tabs, session restore, and CLI directory launch (`endfex.exe <folder>`).
- **5 Switchable View Modes:** **List** (proportional resizable columns saved to config, folder byte-size & type/extension sorting), **Grid** (2D `ArrowUp`/`ArrowDown`/`ArrowLeft`/`ArrowRight` navigation), **Tree**, **Miller Columns**, and **Treemap** — all remembering per-folder view & sort settings.
- **Dual-Pane Split View (`Ctrl+Shift+S`):** Manage two directories side-by-side across List, Grid, Tree, and Miller views, drag files directly between panes, or run **Compare Split Panes** (Folder Diff).
- **Grouped & Ordered Pinned Folders:** Dedicated **Pinned Folders** section in the sidebar with collapsible custom groups, **Rename Group**, **Ungroup All**, **Move Up / Move Down** ordering, **Folder Colors**, and drag-and-drop targets on sidebar items and breadcrumb segments.
- **Home Dashboard:** Quick-access cards, local & mapped network drive (`DRIVE_REMOTE`) capacity bars, and recent items.

### 🖱️ Modern Explorer Interactions
- **Unified Right-Click Context Menus (Items & Empty Space):** File badge/metadata header, 4 quick-action tiles (`Copy`, `Cut`, `Paste`, `Rename`), inline colored **Tags**, keyboard shortcut pills, **Open With...**, **Convert Image** (`PNG` / `JPG` / `WebP`), and **Move to Recycle Bin** — with matching icon-and-shortcut design on empty folder space.
- **Smart `+ New ▾` Menu:** Create Folders, Windows Shortcuts (`.lnk`), native Windows `ShellNew` document types (`.docx`, `.xlsx`, `.pptx`, `.rar`, `.zip`, etc.), built-in templates, or custom extensions — jumping straight into inline rename (`F2`).
- **Full Drag & Drop + Rubber-Band Selection:** Marquee mouse selection, internal drag-and-drop across tabs/sidebar/breadcrumbs, external drop-in, and native Windows **OLE `DoDragDrop`** drag-out to Desktop, browsers, or chat apps.

### ⚡ Power Tools, Automation & Security
- **Auto-Sort Downloads + System Tray:** Background watcher ignores incomplete browser files (`.crdownload`, `.part`, `.tmp`) and routes completed downloads by file category or custom extension rules, with optional **Minimize to Tray**.
- **Native Thumbnails + BLAKE3 Disk Cache:** Lazy extraction via Windows Shell (`IShellItemImageFactory`) for images, videos, PDFs, PSDs, and `.exe`/`.lnk` icons, backed by an LRU texture cache and persistent disk cache.
- **Rich Preview & Quick Look (`Space`):** Rendered Markdown, syntax-highlighted code, CSV tables, ZIP inspection (plus virtual `.zip` browsing & extraction), Hex dump for binary files, and image dimensions.
- **Chunked Copy/Move Progress + On-Demand UAC:** Live progress bar (`MB/s`) with **Cancel** button, plus automatic Windows UAC elevation helper only when modifying protected locations (e.g., `Program Files`).
- **Developer & Cleanup Toolkit:** Git branch & per-file status badges (`M`, `?`, `A`, `D`), **Open in VS Code**, **Inline Terminal (`Ctrl+\``)**, **BLAKE3 Duplicate Finder**, **Smart Cleanup**, **Organize Screenshots (`YYYY-MM`)**, **Checksums (`MD5` / `SHA-256` / `BLAKE3`)**, **Bulk Rename**, and **Symlink / Hardlink** creator.
- **Optional Elevated NTFS USN Index:** Main app always stays unprivileged; run `--build-usn-index` on demand to refresh `global_index.tsv`, which Global Search (`Ctrl+Shift+F`) automatically hot-reloads on disk change.

---

## 🎨 Themes, Customization & Windows Integration

Press **`Ctrl+,`** (or open **Settings** from `Ctrl+K` / `•••` menu) to open the searchable two-column Settings modal (`General`, `Appearance`, `Behavior`, `Downloads`, and `System & Tools`):
- **5 Built-in Theme Presets:** `Dark`, `Light`, `Nord`, `Dracula`, and `Catppuccin`
- **Accent Colors & Custom Picker:** `Blue`, `Teal`, `Lavender`, `Peach`, `Pink`, plus a full custom sRGB accent color picker
- **Multilingual UI (8 Languages):** `EN`, `ID`, `JP`, `KR`, `CN`, `ES`, `FR`, and `DE` (auto-detects OS locale with in-app switcher across menus, settings, and file dialogs)
- **Workspace & Behavior Controls:** Density (`Comfortable` / `Compact`), default view mode, `Show Hidden`, `Details Panel`, **Single-click to open**, **Confirm before deleting**, `Vim Mode (j/k/h/l)`, paste conflict handling (`Always Ask` / `Auto Keep Both` / `Auto Overwrite`), Downloads date grouping (`Today / Older`), and **Auto-Sort Downloads Rules**
- **Optional Windows Explorer Integration & Maintenance:** Toggle **`Open with Endfex`** in Windows Explorer folder & background context menus (`HKCU\Software\Classes` — **no Administrator rights required**), **Restart as Admin**, rebuild the NTFS USN index, clear thumbnail cache, or reset all settings to default

---

## 🔍 Search & Filter Operators

- **Type-Ahead Jump:** Start typing anywhere in a folder to jump straight to matching filenames.
- **Structured Operators:** Combine `ext:pdf`, `size:>5mb`, `size:<500kb`, or `kind:image|pdf|doc|archive|video|audio|folder` with fuzzy matching.
- **Recursive Content Search:** Press `Enter` in the search box using `isi:<text>` or `content:<text>`, and pin favorite queries via **Saved Searches**.

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+,` | Open Settings |
| `Ctrl+K` | Open Command Palette |
| `Ctrl+Shift+F` | Global Fuzzy Search (`global_index.tsv`) |
| `Ctrl+F` | Focus Search (`Enter` for deep / content search) |
| `Ctrl+T` / `Ctrl+W` / `Ctrl+Shift+T` | New Tab / Close Tab / Reopen Closed Tab |
| `Ctrl+Shift+S` | Toggle Dual-Pane Split View |
| ``Ctrl+` `` | Toggle Inline Terminal Panel |
| `Ctrl+H` / `Ctrl+D` | Toggle Hidden Files / Dark–Light Theme |
| `Ctrl+A` / `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Select All / Copy / Cut / Paste |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `F2` | Inline Rename (single) / Bulk Rename (multi) |
| `Arrow Keys` (Grid) | Move 2D across cells & rows (`±1`, `±cols`) |
| `j` / `k` / `h` / `l` | Vim Navigation (when enabled in Settings) |
| `Space` / `Alt+Enter` | Quick Look / Properties |
| `Alt+Left` / `Alt+Right` / `Backspace` | Back / Forward / Up Directory |
| `Ctrl+Shift+N` / `F5` | Create New Folder / Refresh |
| `Del` | Move Selected Items to Recycle Bin |

---

## 🧱 Architecture

```text
src/
├── main.rs               # Entrypoint, CLI path arg, UAC helper mode (--build-usn-index)
├── app.rs                # State management, tabs/split-pane, shortcuts, modals & worker loop
├── config.rs             # Persistent JSON config (themes, layout, column widths, pins, rules)
├── fs_ops.rs             # Parallel directory ops, sorting, operators, checksums & index I/O
├── fs_worker.rs          # Background worker (scans, chunked transfers, folder sizes, UAC fallback)
├── thumbnails.rs         # Windows Shell thumbnail loader + BLAKE3 disk cache
├── downloads_sorter.rs   # Background Downloads folder monitor & rule-based sorter
├── ntfs_usn.rs           # On-demand NTFS USN Journal index builder
├── ole_drag.rs           # Native Windows OLE DoDragDrop drag-out handler
├── shell_new.rs          # ShellNew template discovery, shortcuts & HKCU Explorer integration
├── tray.rs               # Windows System Tray integration
├── watcher.rs            # Filesystem directory change watcher
├── i18n.rs               # 8-language localization (EN, ID, JP, KR, CN, ES, FR, DE)
└── ui/                   # eframe/egui components (commandbar, file_view, settings_modal, sidebar, preview, theme, etc.)
```

---

## 🛠️ Build & Run

Requires **[Rust](https://www.rust-lang.org/tools/install)** (Edition 2024) on Windows.

```bash
# Run unit tests
cargo test

# Build optimized release binary (target/release/endfex.exe, ~5.3 MB)
cargo build --release
```

### Portable Mode
Place an empty file named `portable` (no extension) next to `endfex.exe` to store `config.json` alongside the binary instead of `%APPDATA%\endfex\`.

---

## 📄 License

Distributed under the [MIT License](LICENSE). Contributions, bug reports, and Pull Requests are welcome!
