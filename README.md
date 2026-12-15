# Endfex

A lightweight, high-speed desktop file explorer written in Rust using `eframe` / `egui`.

## Highlights

- **Home Dashboard:** Quick access cards with pastel folder icons, drive capacity bars, and recently modified items.
- **Integrated Borderless Titlebar & Multi-Tab:** Windows 11-style tab strip with draggable titlebar and window controls.
- **Command Bar & Windows `ShellNew` Menu:** Left-click `+ New ▾` for a Windows Explorer-style dropdown (New Folder, `ShellNew` registry templates, built-in `.txt`/`.bmp`/`.md`/`.json`/`.py`/`.zip`, and `Custom File...`), plus `Cut`, `Copy`, `Paste`, `Rename`, `Share`, `Delete`, `Sort`, `View`, `Filter`, and tools (`•••`).
- **Auto-Sort Downloads:** Watches `Downloads` in the background (with `AUTO` sidebar badge & right-click toggle) to move finished downloads into category subfolders (`Images`, `Documents`, `Archives`, `Media`, `Installers`, `Others`), skipping `.crdownload`/`.part`/`.tmp` partial files.
- **Automatic File Thumbnails:** Lazily loads Windows Shell thumbnails (`IShellItemImageFactory`) with `image` crate fallback directly in **Grid View**, **List View**, and the **Details / Quick Look** preview.
- **Lightweight Background Folder Sizing:** Computes folder sizes on a low-priority background thread with `AtomicU64` instant cancellation, 90-second caching, and automatic skipping of heavy system/dev folders (`AppData`, `Windows`, `node_modules`, `.git`, `target`), with full manual scan via `Disk Usage / Folder Sizes`.
- **Instant Fuzzy & Content Search:** Subsequence fuzzy matching in the active folder and **Global Search** (`Ctrl+Shift+F`), plus recursive content search (`isi:<text>` or `content:<text>`).
- **BLAKE3 Parallel Duplicate Finder:** 3-stage duplicate scan (size → 4 KB header → parallel `blake3` hash) with Recycle Bin cleanup.
- **Multiple View Modes & Split View:** Switch between `List`, `Grid`, `Tree`, `Miller Columns`, and `Treemap` views, toggle `Compact` / `Comfy` density, or open dual panes (`Ctrl+Shift+S`).
- **Smart Context Preview & Quick Look:** Live preview for images (with pixel dimensions), text/code, `.csv` tables, and `.zip` archive contents, plus `Space` Quick Look.
- **Smart Cleanup & File Tags:** 1-click folder organizer with dry-run preview & undo (`Ctrl+Z`), plus pastel file tags (`Important`, `Work`, `Review`, `Done`).
- **System Locale & Themes:** Defaults to OS language (`EN` / `ID`) with instant toggle, Light/Dark modes, and 5 pastel accent colors persisted in `config.json`.

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+K` | Open Command Palette |
| `Ctrl+Shift+F` | Open Global Fuzzy Search |
| `Ctrl+F` | Focus Search (`Enter` for subfolder search, `isi:<text>` for content search) |
| `Ctrl+T` / `Ctrl+W` | New Tab / Close Tab |
| `Ctrl+Shift+S` | Toggle Split View (Dual Pane) |
| `Ctrl+H` | Toggle Hidden Files |
| `Ctrl+D` | Toggle Dark / Light Mode |
| `Ctrl+A` | Select All |
| `Ctrl+C` / `Ctrl+X` / `Ctrl+V` | Copy / Cut / Paste |
| `Ctrl+Z` | Undo Rename / Move |
| `F2` | Rename / Bulk Rename |
| `Del` | Move to Recycle Bin |
| `Space` | Quick Look |
| `Alt+Enter` | File Properties |
| `Alt+Left` / `Alt+Right` / `Backspace` | Back / Forward / Up |
| `Ctrl+Shift+N` | Create New Folder |
| `F5` / `Ctrl+R` | Refresh Directory |

## Build & Run

Requires [Rust](https://www.rust-lang.org/tools/install) (Edition 2024 / `rustc 1.95+`).

```bash
# Run unit tests
cargo test

# Build optimized release executable (target/release/endfex.exe)
cargo build --release
```
