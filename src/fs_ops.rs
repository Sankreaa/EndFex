use crate::i18n::Lang;
use chrono::{DateTime, Datelike, Local, Timelike};
use md5::Md5;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use sysinfo::Disks;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;

/// Semantic category used for both the "Jenis" column and icon rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FileKind {
    Folder,
    Pdf,
    Spreadsheet,
    Text,
    Image,
    Presentation,
    Archive,
    Audio,
    Video,
    Document,
    App,
    Other,
}

impl FileKind {
    /// Human-readable localized label.
    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Folder, Lang::Ja) => "フォルダー",
            (Self::Folder, Lang::Ko) => "폴더",
            (Self::Folder, Lang::Zh) => "文件夹",
            (Self::Folder, Lang::Es) => "Carpeta",
            (Self::Folder, Lang::Fr) => "Dossier",
            (Self::Folder, Lang::De) => "Ordner",
            (Self::Folder, _) => "Folder",
            (Self::Pdf, _) => "PDF",
            (Self::Spreadsheet, _) => "Spreadsheet",
            (Self::Text, Lang::Id) => "Teks",
            (Self::Text, Lang::Ja) => "テキスト",
            (Self::Text, Lang::Ko) => "텍스트",
            (Self::Text, Lang::Zh) => "文本",
            (Self::Text, Lang::Es) => "Texto",
            (Self::Text, Lang::Fr) => "Texte",
            (Self::Text, Lang::De) => "Text",
            (Self::Text, _) => "Text",
            (Self::Image, Lang::Id) => "Gambar",
            (Self::Image, Lang::Ja) => "画像",
            (Self::Image, Lang::Ko) => "이미지",
            (Self::Image, Lang::Zh) => "图像",
            (Self::Image, Lang::Es) => "Imagen",
            (Self::Image, Lang::Fr) => "Image",
            (Self::Image, Lang::De) => "Bild",
            (Self::Image, _) => "Image",
            (Self::Presentation, Lang::Id) => "Presentasi",
            (Self::Presentation, _) => "Presentation",
            (Self::Archive, Lang::Id) => "Arsip",
            (Self::Archive, Lang::Ja) => "アーカイブ",
            (Self::Archive, Lang::Ko) => "압축 파일",
            (Self::Archive, Lang::Zh) => "压缩包",
            (Self::Archive, Lang::Es) => "Archivo",
            (Self::Archive, Lang::Fr) => "Archive",
            (Self::Archive, Lang::De) => "Archiv",
            (Self::Archive, _) => "Archive",
            (Self::Audio, _) => "Audio",
            (Self::Video, _) => "Video",
            (Self::Document, Lang::Id) => "Dokumen",
            (Self::Document, Lang::Ja) => "ドキュメント",
            (Self::Document, Lang::Ko) => "문서",
            (Self::Document, Lang::Zh) => "文档",
            (Self::Document, Lang::Es) => "Documento",
            (Self::Document, Lang::Fr) => "Document",
            (Self::Document, Lang::De) => "Dokument",
            (Self::Document, _) => "Document",
            (Self::App, Lang::Id) => "Aplikasi",
            (Self::App, Lang::Ja) => "アプリ",
            (Self::App, Lang::Ko) => "앱",
            (Self::App, Lang::Zh) => "应用",
            (Self::App, Lang::Es) => "Aplicación",
            (Self::App, Lang::Fr) => "Application",
            (Self::App, Lang::De) => "Anwendung",
            (Self::App, _) => "Application",
            (Self::Other, Lang::Id) => "Berkas",
            (Self::Other, Lang::Ja) => "ファイル",
            (Self::Other, Lang::Ko) => "파일",
            (Self::Other, Lang::Zh) => "文件",
            (Self::Other, Lang::Es) => "Archivo",
            (Self::Other, Lang::Fr) => "Fichier",
            (Self::Other, Lang::De) => "Datei",
            (Self::Other, _) => "File",
        }
    }

    pub fn is_text_previewable(self) -> bool {
        matches!(self, Self::Text)
    }

    pub fn is_image_previewable(self) -> bool {
        matches!(self, Self::Image)
    }
}

/// Metadata for a single file or directory entry, preformatted for zero-alloc UI rendering.
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub name_lower: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_hidden: bool,
    pub is_symlink: bool,
    pub is_broken_symlink: bool,
    pub symlink_target: Option<PathBuf>,
    pub size_bytes: u64,
    pub item_count: Option<usize>,
    pub modified: Option<SystemTime>,
    pub modified_label: String,
    pub size_label: String,
    pub kind: FileKind,
}

/// Active sort column in the central table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortColumn {
    Name,
    Modified,
    Size,
    Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortState {
    pub column: SortColumn,
    pub ascending: bool,
}

impl Default for SortState {
    fn default() -> Self {
        Self {
            column: SortColumn::Name,
            ascending: true,
        }
    }
}

/// Disk capacity information for the sidebar "Komputer ini" section and storage bar.
#[derive(Debug, Clone)]
pub struct DiskInfo {
    pub name: String,
    pub mount_point: PathBuf,
    pub total_bytes: u64,
    pub available_bytes: u64,
}

impl DiskInfo {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    pub fn used_ratio(&self) -> f32 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.used_bytes() as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
        }
    }

    pub fn usage_summary(&self, lang: Lang) -> String {
        lang.storage_summary(
            &format_size_gb(self.used_bytes(), lang),
            &format_size_gb(self.total_bytes, lang),
        )
    }
}

/// Classifies a file extension into its semantic `FileKind`.
pub fn classify_path(path: &Path, is_dir: bool) -> FileKind {
    if is_dir {
        return FileKind::Folder;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    match ext.as_deref() {
        Some("pdf") => FileKind::Pdf,
        Some("xlsx" | "xls" | "csv" | "ods" | "tsv") => FileKind::Spreadsheet,
        Some(
            "txt" | "md" | "markdown" | "log" | "rs" | "toml" | "json" | "yaml" | "yml" | "xml"
            | "ini" | "cfg" | "conf" | "js" | "ts" | "jsx" | "tsx" | "py" | "html" | "css"
            | "scss" | "sql" | "sh" | "ps1" | "c" | "cpp" | "h" | "hpp" | "go" | "java",
        ) => FileKind::Text,
        Some("png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico") => FileKind::Image,
        Some("pptx" | "ppt" | "odp" | "key") => FileKind::Presentation,
        Some("zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "bz2" | "zst" | "iso") => {
            FileKind::Archive
        }
        Some("mp3" | "wav" | "flac" | "ogg" | "aac" | "m4a" | "opus") => FileKind::Audio,
        Some("mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv") => FileKind::Video,
        Some("docx" | "doc" | "odt" | "rtf") => FileKind::Document,
        Some("exe" | "msi" | "bat" | "cmd" | "appimage") => FileKind::App,
        _ => FileKind::Other,
    }
}

/// Formats a `SystemTime` using concise localized month abbreviations (e.g. `14 Dec 2026` / `14 Des 2026`).
pub fn format_modified(time: Option<SystemTime>, lang: Lang) -> String {
    let Some(t) = time else {
        return "-".to_owned();
    };
    let dt: DateTime<Local> = t.into();
    let month = match (dt.month(), lang) {
        (1, _) => "Jan",
        (2, _) => "Feb",
        (3, _) => "Mar",
        (4, _) => "Apr",
        (5, Lang::Id) => "Mei",
        (5, _) => "May",
        (6, _) => "Jun",
        (7, _) => "Jul",
        (8, Lang::Id) => "Agu",
        (8, _) => "Aug",
        (9, _) => "Sep",
        (10, Lang::Id) => "Okt",
        (10, _) => "Oct",
        (11, _) => "Nov",
        (12, Lang::Id) => "Des",
        (12, _) => "Dec",
        _ => "",
    };
    format!(
        "{} {} {} {:02}:{:02}",
        dt.day(),
        month,
        dt.year(),
        dt.hour(),
        dt.minute()
    )
}

/// Formats byte sizes with localized decimal separator (`2.4 MB` vs `2,4 MB`).
pub fn format_size(bytes: u64, lang: Lang) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    const TB: f64 = GB * 1024.0;

    let b = bytes as f64;
    let raw = if b >= TB {
        format!("{:.1} TB", b / TB)
    } else if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        return format!("{:.0} KB", (b / KB).round());
    } else {
        return format!("{bytes} B");
    };
    if matches!(lang, Lang::Id | Lang::Es | Lang::Fr | Lang::De) {
        raw.replace('.', ",")
    } else {
        raw
    }
}

/// Formats disk storage sizes in GB using localized decimal notation.
pub fn format_size_gb(bytes: u64, lang: Lang) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let gb = bytes as f64 / GB;
    if gb >= 10.0 || (gb - gb.round()).abs() < 0.05 {
        format!("{:.0} GB", gb.round())
    } else {
        let raw = format!("{:.1} GB", gb);
        if lang == Lang::Id {
            raw.replace('.', ",")
        } else {
            raw
        }
    }
}

/// Counts immediate children in a folder (capped for speed on huge directories).
fn count_dir_items_capped(path: &Path, cap: usize) -> Option<usize> {
    let read = fs::read_dir(path).ok()?;
    let mut count = 0usize;
    for entry in read.flatten() {
        let _ = entry;
        count += 1;
        if count >= cap {
            break;
        }
    }
    Some(count)
}

/// Checks if a file or directory is hidden (dotfile or Windows FILE_ATTRIBUTE_HIDDEN).
fn is_entry_hidden(name: &str, meta: Option<&fs::Metadata>) -> bool {
    if name.starts_with('.') {
        return true;
    }
    #[cfg(target_os = "windows")]
    if let Some(m) = meta {
        use std::os::windows::fs::MetadataExt;
        if (m.file_attributes() & 0x2) != 0 {
            return true;
        }
    }
    let _ = meta;
    false
}

/// Builds a `FileEntry` from a path + optional metadata.
pub fn build_file_entry(
    path: PathBuf,
    name: String,
    meta: Option<fs::Metadata>,
    lang: Lang,
    count_children: bool,
) -> FileEntry {
    let is_dir = meta
        .as_ref()
        .map(|m| m.is_dir())
        .unwrap_or_else(|| path.is_dir());
    let is_hidden = is_entry_hidden(&name, meta.as_ref());
    let size_bytes = if is_dir {
        0
    } else {
        meta.as_ref().map(|m| m.len()).unwrap_or(0)
    };
    let modified = meta.and_then(|m| m.modified().ok());
    let item_count = if is_dir && count_children {
        count_dir_items_capped(&path, 1000)
    } else {
        None
    };
    let size_label = if is_dir && !count_children {
        "-".to_owned()
    } else {
        format_entry_size(is_dir, item_count, size_bytes, lang)
    };
    let kind = classify_path(&path, is_dir);
    let name_lower = name.to_lowercase();
    FileEntry {
        name,
        name_lower,
        path,
        is_dir,
        is_hidden,
        is_symlink: false,
        is_broken_symlink: false,
        symlink_target: None,
        size_bytes,
        item_count,
        modified,
        modified_label: format_modified(modified, lang),
        size_label,
        kind,
    }
}

/// Reads all entries in `dir` using `DirEntry::metadata()` (zero extra syscalls on Windows).
pub fn scan_directory(dir: &Path, lang: Lang) -> io::Result<Vec<FileEntry>> {
    let mut entries = Vec::with_capacity(128);
    for item in fs::read_dir(dir)? {
        let Ok(entry) = item else {
            continue;
        };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_symlink = entry.file_type().map(|ft| ft.is_symlink()).unwrap_or(false);
        let meta = entry.metadata().ok();
        let mut fe = build_file_entry(path.clone(), name, meta, lang, false);
        if is_symlink {
            fe.is_symlink = true;
            fe.symlink_target = fs::read_link(&path).ok();
            fe.is_broken_symlink = !path.exists();
        }
        entries.push(fe);
    }
    Ok(entries)
}

/// Searches subfolders recursively up to `limit` matches for `query`.
pub fn deep_search_directory(root: &Path, query: &str, lang: Lang, limit: usize) -> Vec<FileEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut results = Vec::new();
    for entry in WalkDir::new(root)
        .min_depth(1)
        .max_depth(8)
        .into_iter()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.to_lowercase().contains(&q) {
            continue;
        }
        let path = entry.path().to_path_buf();
        let meta = entry.metadata().ok();
        results.push(build_file_entry(path, name, meta, lang, false));
        if results.len() >= limit {
            break;
        }
    }
    results
}

/// Searches inside text/code files recursively for `needle` (up to 512 KB per file).
pub fn content_search_directory(root: &Path, needle: &str, lang: Lang, limit: usize) -> Vec<FileEntry> {
    let q = needle.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut results = Vec::new();
    for entry in WalkDir::new(root)
        .min_depth(1)
        .max_depth(6)
        .into_iter()
        .flatten()
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let kind = classify_path(path, false);
        if !kind.is_text_previewable() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.len() > 512 * 1024 {
            continue;
        }
        let Ok(raw) = fs::read_to_string(path) else {
            continue;
        };
        if raw.to_lowercase().contains(&q) {
            let name = entry.file_name().to_string_lossy().into_owned();
            results.push(build_file_entry(path.to_path_buf(), name, Some(meta), lang, false));
            if results.len() >= limit {
                break;
            }
        }
    }
    results
}

/// Sums recursive file sizes across all nested subfolders (skipping symlinks/junctions).
pub fn compute_folder_size_recursive(dir: &Path) -> u64 {
    compute_folder_size_cancellable(dir, || false).unwrap_or(0)
}

/// Cancellable variant of `compute_folder_size_recursive` that yields periodically to keep I/O light.
pub fn compute_folder_size_cancellable<F: Fn() -> bool>(dir: &Path, is_cancelled: F) -> Option<u64> {
    let mut total = 0u64;
    let mut seen = 0u32;
    for entry in WalkDir::new(dir)
        .min_depth(1)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        seen = seen.wrapping_add(1);
        if seen.is_multiple_of(256) {
            if is_cancelled() {
                return None;
            }
            if seen.is_multiple_of(1024) {
                std::thread::yield_now();
            }
        }
        if entry.path_is_symlink() {
            continue;
        }
        if entry.file_type().is_file()
            && let Ok(m) = entry.metadata()
        {
            total = total.saturating_add(m.len());
        }
    }
    Some(total)
}

/// Folders skipped during *automatic* background folder-size calculation to avoid heavy disk spikes.
pub fn is_heavy_auto_skip_folder(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "appdata"
            | "windows"
            | "program files"
            | "program files (x86)"
            | "programdata"
            | "$recycle.bin"
            | "system volume information"
            | "recovery"
            | "node_modules"
            | ".git"
            | "target"
    )
}

#[derive(Debug, Clone)]
pub struct FileProperties {
    pub path: PathBuf,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub created: Option<SystemTime>,
    pub modified: Option<SystemTime>,
    pub accessed: Option<SystemTime>,
    pub readonly: bool,
}

pub fn read_file_properties(path: &Path) -> io::Result<FileProperties> {
    let meta = fs::metadata(path)?;
    Ok(FileProperties {
        path: path.to_path_buf(),
        is_dir: meta.is_dir(),
        // Computed asynchronously via worker + folder_size_cache so opening Properties never stalls UI.
        size_bytes: if meta.is_dir() { 0 } else { meta.len() },
        created: meta.created().ok(),
        modified: meta.modified().ok(),
        accessed: meta.accessed().ok(),
        readonly: meta.permissions().readonly(),
    })
}

pub fn set_file_readonly(path: &Path, readonly: bool) -> io::Result<()> {
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_readonly(readonly);
    fs::set_permissions(path, perms)
}

/// Plans a 1-click folder organization into category sub-folders without modifying disk yet.
/// Returns the semantic cleanup subfolder name for a regular top-level file, or `None` if skipped.
pub fn cleanup_bucket_for_path(path: &Path, lang: Lang) -> Option<&'static str> {
    let name = path.file_name().and_then(|n| n.to_str())?;
    if name.starts_with('.') {
        return None;
    }
    let kind = classify_path(path, false);
    let bucket = match (kind, lang) {
        (FileKind::Image, Lang::Id) => "Gambar",
        (FileKind::Image, _) => "Images",
        (
            FileKind::Pdf
            | FileKind::Document
            | FileKind::Spreadsheet
            | FileKind::Presentation
            | FileKind::Text,
            Lang::Id,
        ) => "Dokumen",
        (
            FileKind::Pdf
            | FileKind::Document
            | FileKind::Spreadsheet
            | FileKind::Presentation
            | FileKind::Text,
            _,
        ) => "Documents",
        (FileKind::Archive, Lang::Id) => "Arsip",
        (FileKind::Archive, _) => "Archives",
        (FileKind::Audio | FileKind::Video, _) => "Media",
        (FileKind::App, Lang::Id) => "Aplikasi",
        (FileKind::App, _) => "Installers",
        (FileKind::Other | FileKind::Folder, Lang::Id) => "Lainnya",
        (FileKind::Other | FileKind::Folder, _) => "Others",
    };
    Some(bucket)
}

pub fn plan_smart_cleanup(dir: &Path, lang: Lang) -> Vec<(PathBuf, PathBuf)> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut moves = Vec::new();
    for item in read.flatten() {
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(bucket) = cleanup_bucket_for_path(&path, lang) else {
            continue;
        };
        let target_dir = dir.join(bucket);
        let dst = unique_destination(&target_dir, name);
        moves.push((path, dst));
    }
    moves
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub size_bytes: u64,
    pub paths: Vec<PathBuf>,
}

/// Finds duplicate files in `root` using parallel 3-stage filtering: size -> 4KB head -> BLAKE3.
pub fn find_duplicates(root: &Path) -> Vec<DuplicateGroup> {
    use std::collections::HashMap;
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for entry in WalkDir::new(root)
        .min_depth(1)
        .max_depth(8)
        .into_iter()
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let len = meta.len();
        if len == 0 || len > 512 * 1024 * 1024 {
            continue;
        }
        by_size.entry(len).or_default().push(entry.path().to_path_buf());
    }

    let size_candidates: Vec<(u64, PathBuf)> = by_size
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .flat_map(|(sz, paths)| paths.into_iter().map(move |p| (sz, p)))
        .collect();

    let head_results: Vec<((u64, Vec<u8>), PathBuf)> = size_candidates
        .into_par_iter()
        .filter_map(|(size, p)| {
            let mut f = File::open(&p).ok()?;
            let mut head = vec![0u8; 4096.min(size as usize)];
            f.read_exact(&mut head).ok()?;
            Some(((size, head), p))
        })
        .collect();

    let mut by_head: HashMap<(u64, Vec<u8>), Vec<PathBuf>> = HashMap::new();
    for (key, p) in head_results {
        by_head.entry(key).or_default().push(p);
    }

    let hash_candidates: Vec<(u64, PathBuf)> = by_head
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .flat_map(|((sz, _), paths)| paths.into_iter().map(move |p| (sz, p)))
        .collect();

    let hashed: Vec<((u64, String), PathBuf)> = hash_candidates
        .into_par_iter()
        .filter_map(|(size, p)| {
            let hash = compute_blake3(&p).ok()?;
            Some(((size, hash), p))
        })
        .collect();

    let mut by_hash: HashMap<(u64, String), Vec<PathBuf>> = HashMap::new();
    for (key, p) in hashed {
        by_hash.entry(key).or_default().push(p);
    }

    let mut groups: Vec<DuplicateGroup> = by_hash
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .map(|((size_bytes, _), paths)| DuplicateGroup { size_bytes, paths })
        .collect();
    groups.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    groups
}

/// Lists entry names inside a `.zip` file without extracting it.
pub fn list_zip_entries(zip_path: &Path, limit: usize) -> Vec<String> {
    let Ok(file) = File::open(zip_path) else {
        return Vec::new();
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for i in 0..archive.len().min(limit) {
        if let Ok(entry) = archive.by_index(i)
            && let Ok(name) = entry.name()
        {
            out.push(name.into_owned());
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct IndexedItem {
    pub name: String,
    pub name_lower: String,
    pub path: PathBuf,
    pub is_dir: bool,
}

/// Builds a lightweight in-memory name index across `roots` (capped for instant startup/RAM).
pub fn build_global_index(roots: &[PathBuf], cap: usize) -> Vec<IndexedItem> {
    let mut out = Vec::with_capacity(8192);
    for root in roots {
        for entry in WalkDir::new(root)
            .min_depth(1)
            .max_depth(7)
            .into_iter()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || is_heavy_auto_skip_folder(&name) {
                continue;
            }
            let is_dir = entry.file_type().is_dir();
            let name_lower = name.to_lowercase();
            out.push(IndexedItem {
                name,
                name_lower,
                path: entry.path().to_path_buf(),
                is_dir,
            });
            if out.len() >= cap {
                return out;
            }
        }
    }
    out
}

fn global_index_cache_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("endfex").join("global_index.tsv"))
}

/// Returns the last-modified timestamp of the persisted global index file.
pub fn global_index_mtime() -> Option<SystemTime> {
    let path = global_index_cache_path()?;
    fs::metadata(path).ok()?.modified().ok()
}

/// Persists the global search index in a compact TSV file for instant startup search.
pub fn save_global_index(items: &[IndexedItem]) {
    let Some(path) = global_index_cache_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Ok(mut file) = File::create(path) else {
        return;
    };
    for item in items {
        let kind = if item.is_dir { 'D' } else { 'F' };
        let path_s = item.path.to_string_lossy();
        if !item.name.contains('\t') && !item.name.contains('\n') && !path_s.contains('\n') {
            let _ = writeln!(file, "{kind}\t{}\t{path_s}", item.name);
        }
    }
}

/// Loads previously persisted global search index items from disk.
pub fn load_global_index() -> Vec<IndexedItem> {
    let Some(path) = global_index_cache_path() else {
        return Vec::new();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(4096);
    for line in raw.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(k), Some(name), Some(p)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        out.push(IndexedItem {
            name: name.to_owned(),
            name_lower: name.to_lowercase(),
            path: PathBuf::from(p),
            is_dir: k == "D",
        });
    }
    out
}

/// Reads up to `max_bytes` from a binary file and formats a compact hex + ASCII preview.
pub fn read_hex_snippet(path: &Path, max_bytes: usize) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut buf = vec![0u8; max_bytes];
    let n = file.read(&mut buf).ok()?;
    if n == 0 {
        return None;
    }
    let mut out = String::new();
    for (row, chunk) in buf[..n].chunks(16).enumerate() {
        out.push_str(&format!("{:04X}: ", row * 16));
        for i in 0..16 {
            if let Some(b) = chunk.get(i) {
                out.push_str(&format!("{b:02X} "));
            } else {
                out.push_str("   ");
            }
        }
        out.push(' ');
        for &b in chunk {
            let ch = if (0x20..=0x7E).contains(&b) {
                b as char
            } else {
                '.'
            };
            out.push(ch);
        }
        out.push('\n');
    }
    Some(out)
}

/// Evaluates structured search operators (`ext:pdf`, `size:>1mb`, `kind:image`) plus remaining text.
pub fn filter_entry_by_operators(entry: &FileEntry, query: &str) -> (bool, String) {
    let mut text_parts = Vec::new();
    for token in query.split_whitespace() {
        if let Some(ext) = token.strip_prefix("ext:") {
            let wanted = ext.trim_start_matches('.').to_ascii_lowercase();
            let got = entry
                .path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if got != wanted {
                return (false, String::new());
            }
        } else if let Some(kind_s) = token.strip_prefix("kind:") {
            let ok = match kind_s.to_ascii_lowercase().as_str() {
                "folder" | "dir" => entry.is_dir,
                "image" | "img" => entry.kind == FileKind::Image,
                "pdf" => entry.kind == FileKind::Pdf,
                "doc" | "document" => matches!(
                    entry.kind,
                    FileKind::Document | FileKind::Pdf | FileKind::Text
                ),
                "archive" | "zip" => entry.kind == FileKind::Archive,
                "video" => entry.kind == FileKind::Video,
                "audio" => entry.kind == FileKind::Audio,
                _ => true,
            };
            if !ok {
                return (false, String::new());
            }
        } else if let Some(sz) = token.strip_prefix("size:>") {
            if let Some(min_b) = parse_size_filter(sz)
                && entry.size_bytes < min_b
            {
                return (false, String::new());
            }
        } else if let Some(sz) = token.strip_prefix("size:<") {
            if let Some(max_b) = parse_size_filter(sz)
                && entry.size_bytes > max_b
            {
                return (false, String::new());
            }
        } else {
            text_parts.push(token);
        }
    }
    (true, text_parts.join(" "))
}

fn parse_size_filter(raw: &str) -> Option<u64> {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(v) = s.strip_suffix("gb") {
        v.trim().parse::<u64>().ok().map(|n| n * 1024 * 1024 * 1024)
    } else if let Some(v) = s.strip_suffix("mb") {
        v.trim().parse::<u64>().ok().map(|n| n * 1024 * 1024)
    } else if let Some(v) = s.strip_suffix("kb") {
        v.trim().parse::<u64>().ok().map(|n| n * 1024)
    } else {
        s.strip_suffix('b').unwrap_or(&s).trim().parse::<u64>().ok()
    }
}

/// Converts an image file to `target_ext` (`png`, `jpg`, or `webp`) using a non-colliding name.
pub fn convert_image_format(src: &Path, target_ext: &str) -> io::Result<PathBuf> {
    let img = image::open(src).map_err(|e| io::Error::other(e.to_string()))?;
    let stem = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("converted");
    let parent = src.parent().unwrap_or_else(|| Path::new("."));
    let dst = unique_destination(parent, &format!("{stem}.{target_ext}"));
    img.save(&dst).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(dst)
}

/// Runs `git status --porcelain` for `dir` and returns a map of absolute paths -> status char.
pub fn detect_git_statuses(dir: &Path) -> std::collections::HashMap<PathBuf, char> {
    let mut map = std::collections::HashMap::new();
    let Some(_) = detect_git_branch(dir) else {
        return map;
    };
    let mut cmd = std::process::Command::new("git");
    cmd.args(["status", "--porcelain", "-u"])
        .current_dir(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let Ok(out) = cmd.output() else {
        return map;
    };
    if !out.status.success() {
        return map;
    }
    let mut root_cmd = std::process::Command::new("git");
    root_cmd.args(["rev-parse", "--show-toplevel"]).current_dir(dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        root_cmd.creation_flags(0x0800_0000);
    }
    let repo_root = root_cmd
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim().to_owned()))
        .unwrap_or_else(|| dir.to_path_buf());

    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if line.len() < 4 {
            continue;
        }
        let code = line.as_bytes();
        let ch = if code[0] == b'?' {
            '?'
        } else if code[0] == b'A' || code[1] == b'A' {
            'A'
        } else if code[0] == b'D' || code[1] == b'D' {
            'D'
        } else {
            'M'
        };
        let rel = line[3..].trim().trim_matches('"');
        map.insert(repo_root.join(rel), ch);
    }
    map
}

/// Detects the current Git branch by reading `.git/HEAD` in `dir` or its ancestors.
pub fn detect_git_branch(dir: &Path) -> Option<String> {
    let mut cur = Some(dir);
    while let Some(d) = cur {
        let head = d.join(".git").join("HEAD");
        if head.is_file() {
            let content = fs::read_to_string(head).ok()?;
            let trimmed = content.trim();
            if let Some(branch) = trimmed.strip_prefix("ref: refs/heads/") {
                return Some(branch.to_owned());
            }
            let short_sha: String = trimmed.chars().take(7).collect();
            if !short_sha.is_empty() {
                return Some(short_sha);
            }
            return None;
        }
        cur = d.parent();
    }
    None
}

/// Fast fuzzy matcher (substring + subsequence scoring, Everything/fzf-style).
pub fn fuzzy_score(haystack_lower: &str, query_lower: &str) -> Option<i32> {
    if query_lower.is_empty() {
        return Some(0);
    }
    if let Some(pos) = haystack_lower.find(query_lower) {
        let bonus = if pos == 0 { 200 } else { 0 };
        return Some(1000 + bonus - pos as i32 - haystack_lower.len() as i32);
    }
    let mut q_chars = query_lower.chars().peekable();
    let mut score = 0i32;
    let mut streak = 0i32;
    for (idx, ch) in haystack_lower.chars().enumerate() {
        if q_chars.peek() == Some(&ch) {
            q_chars.next();
            streak += 1;
            score += 10 + streak * 5 - (idx as i32 / 4);
            if q_chars.peek().is_none() {
                return Some(score);
            }
        } else {
            streak = 0;
        }
    }
    None
}

/// Computes lowercase hex BLAKE3 checksum of a file (SIMD-accelerated).
pub fn compute_blake3(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

#[derive(Debug, Clone)]
pub struct FileHashes {
    pub md5: String,
    pub sha256: String,
    pub blake3: String,
}

/// Computes MD5, SHA-256, and BLAKE3 in a single streaming pass over `path`.
pub fn compute_all_hashes(path: &Path) -> io::Result<FileHashes> {
    let mut file = File::open(path)?;
    let mut md5_h = Md5::new();
    let mut sha_h = Sha256::new();
    let mut b3_h = blake3::Hasher::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let slice = &buf[..n];
        md5_h.update(slice);
        sha_h.update(slice);
        b3_h.update(slice);
    }
    Ok(FileHashes {
        md5: bytes_to_hex(&md5_h.finalize()),
        sha256: bytes_to_hex(&sha_h.finalize()),
        blake3: b3_h.finalize().to_hex().to_string(),
    })
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    Overwrite,
    Skip,
    KeepBoth,
    OverwriteIfNewer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DateGroup {
    Today,
    Yesterday,
    EarlierThisWeek,
    EarlierThisMonth,
    LastMonth,
    Older,
}

impl DateGroup {
    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Today, Lang::Id) => "Hari ini",
            (Self::Today, Lang::Ja) => "今日",
            (Self::Today, Lang::Ko) => "오늘",
            (Self::Today, Lang::Zh) => "今天",
            (Self::Today, Lang::Es) => "Hoy",
            (Self::Today, Lang::Fr) => "Aujourd'hui",
            (Self::Today, Lang::De) => "Heute",
            (Self::Today, _) => "Today",
            (Self::Yesterday, Lang::Id) => "Kemarin",
            (Self::Yesterday, Lang::Ja) => "昨日",
            (Self::Yesterday, Lang::Ko) => "어제",
            (Self::Yesterday, Lang::Zh) => "昨天",
            (Self::Yesterday, Lang::Es) => "Ayer",
            (Self::Yesterday, Lang::Fr) => "Hier",
            (Self::Yesterday, Lang::De) => "Gestern",
            (Self::Yesterday, _) => "Yesterday",
            (Self::EarlierThisWeek, Lang::Id) => "Awal minggu ini",
            (Self::EarlierThisWeek, Lang::Ja) => "今週",
            (Self::EarlierThisWeek, Lang::Ko) => "이번 주",
            (Self::EarlierThisWeek, Lang::Zh) => "本周早些时候",
            (Self::EarlierThisWeek, Lang::Es) => "Esta semana",
            (Self::EarlierThisWeek, Lang::Fr) => "Cette semaine",
            (Self::EarlierThisWeek, Lang::De) => "Diese Woche",
            (Self::EarlierThisWeek, _) => "Earlier this week",
            (Self::EarlierThisMonth, Lang::Id) => "Awal bulan ini",
            (Self::EarlierThisMonth, Lang::Ja) => "今月",
            (Self::EarlierThisMonth, Lang::Ko) => "이번 달",
            (Self::EarlierThisMonth, Lang::Zh) => "本月早些时候",
            (Self::EarlierThisMonth, Lang::Es) => "Este mes",
            (Self::EarlierThisMonth, Lang::Fr) => "Ce mois-ci",
            (Self::EarlierThisMonth, Lang::De) => "Diesen Monat",
            (Self::EarlierThisMonth, _) => "Earlier this month",
            (Self::LastMonth, Lang::Id) => "Bulan lalu",
            (Self::LastMonth, Lang::Ja) => "先月",
            (Self::LastMonth, Lang::Ko) => "지난달",
            (Self::LastMonth, Lang::Zh) => "上个月",
            (Self::LastMonth, Lang::Es) => "El mes pasado",
            (Self::LastMonth, Lang::Fr) => "Le mois dernier",
            (Self::LastMonth, Lang::De) => "Letzten Monat",
            (Self::LastMonth, _) => "Last month",
            (Self::Older, Lang::Id) => "Lebih lama",
            (Self::Older, Lang::Ja) => "それ以前",
            (Self::Older, Lang::Ko) => "이전",
            (Self::Older, Lang::Zh) => "更早",
            (Self::Older, Lang::Es) => "Hace tiempo",
            (Self::Older, Lang::Fr) => "Plus ancien",
            (Self::Older, Lang::De) => "Älter",
            (Self::Older, _) => "A long time ago",
        }
    }
}

/// Classifies `time` into Windows-style relative date groups (`Today`, `Yesterday`, etc.).
pub fn classify_date_group(time: Option<SystemTime>) -> DateGroup {
    let Some(t) = time else {
        return DateGroup::Older;
    };
    let dt: DateTime<Local> = t.into();
    let d = dt.date_naive();
    let today = Local::now().date_naive();
    let days = (today - d).num_days();
    if days <= 0 {
        DateGroup::Today
    } else if days == 1 {
        DateGroup::Yesterday
    } else if days <= 7 {
        DateGroup::EarlierThisWeek
    } else if d.year() == today.year() && d.month() == today.month() {
        DateGroup::EarlierThisMonth
    } else if (d.year() == today.year() && d.month() + 1 == today.month())
        || (d.year() + 1 == today.year() && d.month() == 12 && today.month() == 1)
    {
        DateGroup::LastMonth
    } else {
        DateGroup::Older
    }
}

#[derive(Debug, Clone)]
pub struct FileConflict {
    pub dest: PathBuf,
    pub src_size: u64,
    pub dst_size: u64,
    pub src_modified: Option<SystemTime>,
    pub dst_modified: Option<SystemTime>,
}

pub fn detect_conflicts(sources: &[PathBuf], target_dir: &Path) -> Vec<FileConflict> {
    let mut conflicts = Vec::new();
    for src in sources {
        let Some(name) = src.file_name() else {
            continue;
        };
        let dst = target_dir.join(name);
        if dst.exists() && src != &dst {
            let sm = fs::metadata(src).ok();
            let dm = fs::metadata(&dst).ok();
            conflicts.push(FileConflict {
                dest: dst,
                src_size: sm.as_ref().map(|m| m.len()).unwrap_or(0),
                dst_size: dm.as_ref().map(|m| m.len()).unwrap_or(0),
                src_modified: sm.and_then(|m| m.modified().ok()),
                dst_modified: dm.and_then(|m| m.modified().ok()),
            });
        }
    }
    conflicts
}

/// Scans entries inside a `.zip` archive as virtual `FileEntry` rows.
pub fn scan_zip_virtual_entries(zip_path: &Path, lang: Lang) -> io::Result<Vec<FileEntry>> {
    let file = File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(io::Error::other)?;
    let mut out = Vec::with_capacity(archive.len().min(500));
    for i in 0..archive.len().min(500) {
        let Ok(entry) = archive.by_index(i) else {
            continue;
        };
        let Ok(name_cow) = entry.name() else {
            continue;
        };
        let name = name_cow.into_owned();
        let is_dir = entry.is_dir();
        let size_bytes = entry.size();
        let kind = classify_path(Path::new(&name), is_dir);
        let size_label = if is_dir {
            "Folder".to_owned()
        } else {
            format_size(size_bytes, lang)
        };
        out.push(FileEntry {
            name_lower: name.to_lowercase(),
            path: PathBuf::from(&name),
            name,
            is_dir,
            is_hidden: false,
            is_symlink: false,
            is_broken_symlink: false,
            symlink_target: None,
            size_bytes,
            item_count: None,
            modified: None,
            modified_label: "-".to_owned(),
            size_label,
            kind,
        });
    }
    Ok(out)
}

/// Extracts a single entry from a `.zip` archive into `target_dir`.
pub fn extract_single_zip_entry(
    zip_path: &Path,
    entry_name: &str,
    target_dir: &Path,
) -> io::Result<PathBuf> {
    let file = File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(io::Error::other)?;
    let mut entry = archive.by_name(entry_name).map_err(io::Error::other)?;
    let file_name = Path::new(entry_name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("extracted_file");
    let dest = unique_destination(target_dir, file_name);
    if entry.is_dir() {
        fs::create_dir_all(&dest)?;
    } else {
        let mut out = File::create(&dest)?;
        io::copy(&mut entry, &mut out)?;
    }
    Ok(dest)
}

pub fn create_symlink(target: &Path, link_path: &Path) -> io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        if target.is_dir() {
            std::os::windows::fs::symlink_dir(target, link_path)
        } else {
            std::os::windows::fs::symlink_file(target, link_path)
        }
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link_path)
    }
}

pub fn create_hardlink(target: &Path, link_path: &Path) -> io::Result<()> {
    fs::hard_link(target, link_path)
}

/// Compresses selected files/folders into a `.zip` archive.
pub fn compress_to_zip(sources: &[PathBuf], zip_path: &Path) -> io::Result<()> {
    let file = File::create(zip_path)?;
    let mut writer = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    for src in sources {
        let base_parent = src.parent().unwrap_or(src);
        if src.is_dir() {
            for entry in WalkDir::new(src).into_iter().flatten() {
                let path = entry.path();
                let rel = path.strip_prefix(base_parent).unwrap_or(path);
                let name = rel.to_string_lossy().replace('\\', "/");
                if path.is_dir() {
                    writer.add_directory(name, options).map_err(io::Error::other)?;
                } else {
                    writer.start_file(name, options).map_err(io::Error::other)?;
                    let mut f = File::open(path)?;
                    io::copy(&mut f, &mut writer)?;
                }
            }
        } else if src.is_file() {
            let name = src
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file")
                .to_owned();
            writer.start_file(name, options).map_err(io::Error::other)?;
            let mut f = File::open(src)?;
            io::copy(&mut f, &mut writer)?;
        }
    }
    writer.finish().map_err(io::Error::other)?;
    Ok(())
}

/// Extracts a `.zip` archive into `target_dir` safely (preventing zip-slip traversal).
/// Extracts `.zip` using native `zip` crate, `.tar*` via system `tar`, and `.7z`/`.rar` via CLI if installed.
pub fn extract_archive_here(archive_path: &Path, target_dir: &Path) -> io::Result<usize> {
    let ext = archive_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext == "zip" {
        return extract_zip_here(archive_path, target_dir);
    }
    if matches!(ext.as_str(), "tar" | "gz" | "tgz" | "xz" | "bz2") {
        let status = std::process::Command::new("tar")
            .arg("-xf")
            .arg(archive_path)
            .arg("-C")
            .arg(target_dir)
            .status()?;
        if status.success() {
            return Ok(fs::read_dir(target_dir).map(|r| r.count()).unwrap_or(1));
        }
        return Err(io::Error::other("tar extraction failed"));
    }
    if ext == "7z" {
        let status = std::process::Command::new("7z")
            .arg("x")
            .arg("-y")
            .arg(format!("-o{}", target_dir.display()))
            .arg(archive_path)
            .status()?;
        if status.success() {
            return Ok(fs::read_dir(target_dir).map(|r| r.count()).unwrap_or(1));
        }
        return Err(io::Error::other("7z extraction failed"));
    }
    if ext == "rar" {
        let status = std::process::Command::new("unrar")
            .arg("x")
            .arg("-y")
            .arg(archive_path)
            .arg(target_dir)
            .status()?;
        if status.success() {
            return Ok(fs::read_dir(target_dir).map(|r| r.count()).unwrap_or(1));
        }
        return Err(io::Error::other("unrar extraction failed"));
    }
    Err(io::Error::other(format!("Unsupported archive format: .{ext}")))
}

pub fn extract_zip_here(zip_path: &Path, target_dir: &Path) -> io::Result<usize> {
    let file = File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(io::Error::other)?;
    let count = archive.len();
    for i in 0..count {
        let mut entry = archive.by_index(i).map_err(io::Error::other)?;
        let Some(rel_path) = entry.enclosed_name() else {
            continue;
        };
        let out_path = target_dir.join(rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out_file = File::create(&out_path)?;
            io::copy(&mut entry, &mut out_file)?;
            let _ = out_file.flush();
        }
    }
    Ok(count)
}

pub fn format_entry_size(
    is_dir: bool,
    item_count: Option<usize>,
    size_bytes: u64,
    lang: Lang,
) -> String {
    match (is_dir, item_count, lang) {
        (true, Some(1000), Lang::Id) => "999+ item".to_owned(),
        (true, Some(1000), _) => "999+ items".to_owned(),
        (true, Some(1), Lang::En) => "1 item".to_owned(),
        (true, Some(n), Lang::En) => format!("{n} items"),
        (true, Some(n), Lang::Ja) => format!("{n} 項目"),
        (true, Some(n), Lang::Ko) => format!("{n}개"),
        (true, Some(n), Lang::Zh) => format!("{n} 项"),
        (true, Some(n), _) => format!("{n} item"),
        (true, None, _) => "-".to_owned(),
        (false, _, _) => format_size(size_bytes, lang),
    }
}

/// Recomputes preformatted labels on existing entries when the user switches UI language.
pub fn reformat_entries(entries: &mut [FileEntry], lang: Lang) {
    for entry in entries {
        entry.modified_label = format_modified(entry.modified, lang);
        entry.size_label =
            format_entry_size(entry.is_dir, entry.item_count, entry.size_bytes, lang);
    }
}

/// Sorts entries in-place (using parallel sort on large directories), folders first.
pub fn sort_entries(entries: &mut [FileEntry], sort: SortState) {
    let cmp = |a: &FileEntry, b: &FileEntry| {
        if a.is_dir != b.is_dir {
            return b.is_dir.cmp(&a.is_dir);
        }
        let ord = match sort.column {
            SortColumn::Name => a.name_lower.cmp(&b.name_lower),
            SortColumn::Modified => a.modified.cmp(&b.modified),
            SortColumn::Size => {
                if a.is_dir && b.is_dir {
                    a.size_bytes
                        .cmp(&b.size_bytes)
                        .then_with(|| a.item_count.cmp(&b.item_count))
                } else {
                    a.size_bytes.cmp(&b.size_bytes)
                }
            }
            SortColumn::Kind => a
                .kind
                .label(Lang::En)
                .cmp(b.kind.label(Lang::En))
                .then_with(|| name_ext(&a.name_lower).cmp(name_ext(&b.name_lower)))
                .then_with(|| a.name_lower.cmp(&b.name_lower)),
        };
        let ordered = if sort.ascending { ord } else { ord.reverse() };
        if ordered == Ordering::Equal {
            a.name_lower.cmp(&b.name_lower)
        } else {
            ordered
        }
    };
    if entries.len() > 256 {
        entries.par_sort_unstable_by(cmp);
    } else {
        entries.sort_by(cmp);
    }
}

fn name_ext(name_lower: &str) -> &str {
    name_lower.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("")
}

/// Queries mounted local disks using `sysinfo` with only the `disk` feature enabled.
pub fn list_disks() -> Vec<DiskInfo> {
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for disk in disks.iter() {
        let mount = disk.mount_point().to_path_buf();
        let raw_name = disk.name().to_string_lossy().trim().to_owned();
        let mount_str = mount.to_string_lossy().trim_end_matches('\\').to_owned();
        let label = if raw_name.is_empty() {
            if mount_str.is_empty() {
                "/".to_owned()
            } else {
                format!("Drive ({mount_str})")
            }
        } else if mount_str.is_empty() {
            raw_name
        } else {
            format!("{raw_name} ({mount_str})")
        };
        out.push(DiskInfo {
            name: label,
            mount_point: mount,
            total_bytes: disk.total_space(),
            available_bytes: disk.available_space(),
        });
    }
    out.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));

    #[cfg(windows)]
    {
        for net_drive in list_mapped_network_drives() {
            if !out.iter().any(|d| d.mount_point == net_drive.mount_point) {
                out.push(net_drive);
            }
        }
        out.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));
    }

    out
}

#[cfg(windows)]
fn list_mapped_network_drives() -> Vec<DiskInfo> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDriveStringsW(len: u32, buf: *mut u16) -> u32;
        fn GetDriveTypeW(root_path: *const u16) -> u32;
    }
    const DRIVE_REMOTE: u32 = 4;
    let mut buf = vec![0u16; 512];
    let n = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) };
    if n == 0 || n as usize >= buf.len() {
        return Vec::new();
    }
    let mut drives = Vec::new();
    for slice in buf[..n as usize].split(|&c| c == 0) {
        if slice.is_empty() {
            continue;
        }
        let wide: Vec<u16> = slice.iter().copied().chain(std::iter::once(0)).collect();
        let dtype = unsafe { GetDriveTypeW(wide.as_ptr()) };
        if dtype == DRIVE_REMOTE {
            let s = String::from_utf16_lossy(slice);
            let label = format!("Network ({})", s.trim_end_matches('\\'));
            drives.push(DiskInfo {
                name: label,
                mount_point: PathBuf::from(&s),
                total_bytes: 0,
                available_bytes: 0,
            });
        }
    }
    drives
}

/// Finds the disk matching `current_path` by longest mount-point prefix.
pub fn active_disk_for_path<'a>(disks: &'a [DiskInfo], current_path: &Path) -> Option<&'a DiskInfo> {
    disks
        .iter()
        .filter(|d| current_path.starts_with(&d.mount_point))
        .max_by_key(|d| d.mount_point.as_os_str().len())
        .or_else(|| disks.first())
}

/// Resolves Windows OneDrive directory if present in standard environment variables or home.
pub fn detect_onedrive_dir() -> Option<PathBuf> {
    for key in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Ok(val) = std::env::var(key) {
            let p = PathBuf::from(val);
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    if let Some(home) = dirs::home_dir() {
        let candidate = home.join("OneDrive");
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}

/// Organizes top-level image files in `dir` into `YYYY-MM` subfolders by modified date.
pub fn organize_screenshots_by_month(dir: &Path) -> usize {
    let Ok(read) = fs::read_dir(dir) else {
        return 0;
    };
    let mut moved = 0usize;
    for item in read.flatten() {
        let p = item.path();
        if !p.is_file() || classify_path(&p, false) != FileKind::Image {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let modified = item
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .unwrap_or_else(SystemTime::now);
        let dt: DateTime<Local> = modified.into();
        let bucket = format!("{:04}-{:02}", dt.year(), dt.month());
        let target_dir = dir.join(bucket);
        if fs::create_dir_all(&target_dir).is_err() {
            continue;
        }
        let dst = unique_destination(&target_dir, name);
        if fs::rename(&p, &dst).is_ok() {
            moved += 1;
        }
    }
    moved
}

/// Generates a non-colliding destination path (`name (1).ext`) inside `target_dir`.
pub fn unique_destination(target_dir: &Path, file_name: &str) -> PathBuf {
    let candidate = target_dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    let ext = path.extension().and_then(|e| e.to_str());

    for idx in 1..10_000 {
        let next_name = match ext {
            Some(e) => format!("{stem} ({idx}).{e}"),
            None => format!("{stem} ({idx})"),
        };
        let next_path = target_dir.join(next_name);
        if !next_path.exists() {
            return next_path;
        }
    }
    candidate
}

/// Recursively copies a file or directory to `dst` with chunked progress and cancellation.
pub fn copy_recursive_with_progress(
    src: &Path,
    dst: &Path,
    on_bytes: &mut dyn FnMut(u64),
    is_cancelled: &dyn Fn() -> bool,
) -> io::Result<()> {
    if is_cancelled() {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
    }
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for item in fs::read_dir(src)? {
            let entry = item?;
            let child_dst = dst.join(entry.file_name());
            copy_recursive_with_progress(&entry.path(), &child_dst, on_bytes, is_cancelled)?;
        }
    } else {
        let file_len = fs::metadata(src).map(|m| m.len()).unwrap_or(0);
        if file_len <= 512 * 1024 {
            fs::copy(src, dst)?;
            on_bytes(file_len);
        } else {
            let mut reader = File::open(src)?;
            let mut writer = File::create(dst)?;
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                if is_cancelled() {
                    drop(writer);
                    let _ = fs::remove_file(dst);
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
                }
                let n = reader.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                writer.write_all(&buf[..n])?;
                on_bytes(n as u64);
            }
        }
    }
    Ok(())
}

/// Recursively copies a file or directory to `dst`.
pub fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    copy_recursive_with_progress(src, dst, &mut |_| {}, &|| false)
}

/// Moves a file or directory, falling back to copy + remove across volumes.
pub fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            copy_recursive(src, dst)?;
            if src.is_dir() {
                fs::remove_dir_all(src)
            } else {
                fs::remove_file(src)
            }
        }
    }
}

/// Moves files/folders to the OS Recycle Bin / Trash.
pub fn move_to_trash(paths: &[PathBuf]) -> Result<(), String> {
    trash::delete_all(paths).map_err(|e| format!("Gagal memindahkan ke Recycle Bin: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn formats_size_by_language() {
        assert_eq!(format_size(512, Lang::Id), "512 B");
        assert_eq!(format_size(12 * 1024, Lang::Id), "12 KB");
        assert_eq!(format_size((2.4 * 1024.0 * 1024.0) as u64, Lang::Id), "2,4 MB");
        assert_eq!(format_size((2.4 * 1024.0 * 1024.0) as u64, Lang::En), "2.4 MB");
    }

    #[test]
    fn formats_localized_month_names() {
        let dt = Local.with_ymd_and_hms(2026, 12, 14, 10, 0, 0).unwrap();
        let st: SystemTime = dt.into();
        assert_eq!(format_modified(Some(st), Lang::Id), "14 Des 2026 10:00");
        assert_eq!(format_modified(Some(st), Lang::En), "14 Dec 2026 10:00");

        let dt_aug = Local.with_ymd_and_hms(2026, 8, 5, 10, 0, 0).unwrap();
        let st_aug: SystemTime = dt_aug.into();
        assert_eq!(format_modified(Some(st_aug), Lang::Id), "5 Agu 2026 10:00");
        assert_eq!(format_modified(Some(st_aug), Lang::En), "5 Aug 2026 10:00");
    }

    #[test]
    fn classifies_common_extensions() {
        assert_eq!(classify_path(Path::new("Aset"), true), FileKind::Folder);
        assert_eq!(classify_path(Path::new("laporan.pdf"), false), FileKind::Pdf);
        assert_eq!(
            classify_path(Path::new("anggaran.xlsx"), false),
            FileKind::Spreadsheet
        );
        assert_eq!(classify_path(Path::new("catatan.md"), false), FileKind::Text);
        assert_eq!(classify_path(Path::new("banner.png"), false), FileKind::Image);
        assert_eq!(
            classify_path(Path::new("presentasi.pptx"), false),
            FileKind::Presentation
        );
        assert_eq!(classify_path(Path::new("arsip.zip"), false), FileKind::Archive);
    }

    #[test]
    fn sorts_folders_before_files() {
        let mut items = vec![
            FileEntry {
                name: "a_file.txt".into(),
                name_lower: "a_file.txt".into(),
                path: PathBuf::from("a_file.txt"),
                is_dir: false,
                is_hidden: false,
                is_symlink: false,
                is_broken_symlink: false,
                symlink_target: None,
                size_bytes: 100,
                item_count: None,
                modified: None,
                modified_label: "-".into(),
                size_label: "100 B".into(),
                kind: FileKind::Text,
            },
            FileEntry {
                name: "z_folder".into(),
                name_lower: "z_folder".into(),
                path: PathBuf::from("z_folder"),
                is_dir: true,
                is_hidden: false,
                is_symlink: false,
                is_broken_symlink: false,
                symlink_target: None,
                size_bytes: 0,
                item_count: Some(2),
                modified: None,
                modified_label: "-".into(),
                size_label: "2 item".into(),
                kind: FileKind::Folder,
            },
        ];
        sort_entries(&mut items, SortState::default());
        assert!(items[0].is_dir);
        assert_eq!(items[0].name, "z_folder");
    }

    #[test]
    fn sorts_folders_by_computed_size_and_files_by_kind_extension() {
        let mk = |name: &str, is_dir: bool, size_bytes: u64, item_count: Option<usize>| FileEntry {
            name: name.into(),
            name_lower: name.to_lowercase(),
            path: PathBuf::from(name),
            is_dir,
            is_hidden: false,
            is_symlink: false,
            is_broken_symlink: false,
            symlink_target: None,
            size_bytes,
            item_count,
            modified: None,
            modified_label: "-".into(),
            size_label: String::new(),
            kind: classify_path(Path::new(name), is_dir),
        };
        let mut folders = vec![
            mk("small_many", true, 200, Some(20)),
            mk("big_few", true, 5000, Some(2)),
        ];
        sort_entries(
            &mut folders,
            SortState {
                column: SortColumn::Size,
                ascending: false,
            },
        );
        assert_eq!(folders[0].name, "big_few");

        let mut files = vec![
            mk("note.txt", false, 10, None),
            mk("z_first.aex", false, 10, None),
            mk("a_second.zz", false, 10, None),
            mk("pic.png", false, 10, None),
        ];
        sort_entries(
            &mut files,
            SortState {
                column: SortColumn::Kind,
                ascending: true,
            },
        );
        // En labels: File (.aex < .zz) < Image < Text
        assert_eq!(
            files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
            vec!["z_first.aex", "a_second.zz", "pic.png", "note.txt"]
        );
    }

    #[test]
    fn fuzzy_scores_exact_and_subsequence() {
        let exact = fuzzy_score("laporan-desember.pdf", "desember").unwrap();
        let subseq = fuzzy_score("laporan-desember.pdf", "ldp").unwrap();
        assert!(exact > subseq);
        assert!(fuzzy_score("laporan-desember.pdf", "xyz").is_none());
    }

    #[test]
    fn classifies_today_yesterday_and_older() {
        let now = SystemTime::now();
        assert_eq!(classify_date_group(Some(now)), DateGroup::Today);
        let yesterday = now - std::time::Duration::from_secs(24 * 3600);
        assert_eq!(classify_date_group(Some(yesterday)), DateGroup::Yesterday);
        let old = now - std::time::Duration::from_secs(90 * 24 * 3600);
        assert_eq!(classify_date_group(Some(old)), DateGroup::Older);
    }

    #[test]
    fn filters_entries_with_search_operators() {
        let entry = FileEntry {
            name: "report.pdf".into(),
            name_lower: "report.pdf".into(),
            path: PathBuf::from("report.pdf"),
            is_dir: false,
            is_hidden: false,
            is_symlink: false,
            is_broken_symlink: false,
            symlink_target: None,
            size_bytes: 2 * 1024 * 1024,
            item_count: None,
            modified: None,
            modified_label: String::new(),
            size_label: String::new(),
            kind: FileKind::Pdf,
        };
        let (ok, rest) = filter_entry_by_operators(&entry, "ext:pdf size:>1mb rep");
        assert!(ok);
        assert_eq!(rest, "rep");
        let (ok_fail, _) = filter_entry_by_operators(&entry, "ext:png");
        assert!(!ok_fail);
        let (ok_sz, _) = filter_entry_by_operators(&entry, "size:>10mb");
        assert!(!ok_sz);
    }

    #[test]
    fn reads_hex_snippet_from_binary_file() {
        let p = std::env::temp_dir().join(format!("endfex_hex_{}.bin", std::process::id()));
        fs::write(&p, b"ABCD\x00\xFF").unwrap();
        let hex = read_hex_snippet(&p, 64).unwrap();
        assert!(hex.starts_with("0000: 41 42 43 44 00 FF"));
        assert!(hex.contains("ABCD.."));
        let _ = fs::remove_file(&p);
    }

    #[test]
    fn organizes_screenshots_into_year_month_folders() {
        let dir = std::env::temp_dir().join(format!("endfex_ss_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("shot.png"), b"png").unwrap();
        let moved = organize_screenshots_by_month(&dir);
        assert_eq!(moved, 1);
        assert!(!dir.join("shot.png").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
