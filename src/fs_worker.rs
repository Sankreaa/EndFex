use crate::fs_ops::{
    ConflictPolicy, DuplicateGroup, FileEntry, FileHashes, FileKind, IndexedItem, SortState,
    build_global_index, compress_to_zip, compute_all_hashes, compute_folder_size_cancellable,
    compute_folder_size_recursive, content_search_directory, copy_recursive,
    copy_recursive_with_progress, deep_search_directory, extract_archive_here, extract_single_zip_entry, find_duplicates,
    list_zip_entries, move_path, move_to_trash, read_hex_snippet, scan_directory,
    scan_zip_virtual_entries, sort_entries, unique_destination,
};
use crate::i18n::Lang;
use crossbeam_channel::{Receiver, Sender, unbounded};
use image::imageops::FilterType;
use rayon::prelude::*;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

#[derive(Debug)]
pub enum WorkerCommand {
    ScanDir {
        tab_id: u64,
        request_id: u64,
        path: PathBuf,
        sort: SortState,
        lang: Lang,
    },
    DeepSearch {
        tab_id: u64,
        request_id: u64,
        root: PathBuf,
        query: String,
        lang: Lang,
    },
    ContentSearch {
        tab_id: u64,
        request_id: u64,
        root: PathBuf,
        needle: String,
        lang: Lang,
    },
    ComputeFolderSizes {
        tab_id: u64,
        request_id: u64,
        dir: PathBuf,
        folders: Vec<PathBuf>,
    },
    LoadPreview {
        request_id: u64,
        path: PathBuf,
        kind: FileKind,
    },
    Paste {
        sources: Vec<PathBuf>,
        target_dir: PathBuf,
        is_move: bool,
    },
    PasteWithPolicy {
        sources: Vec<PathBuf>,
        target_dir: PathBuf,
        is_move: bool,
        policy: ConflictPolicy,
    },
    ScanZip {
        tab_id: u64,
        request_id: u64,
        zip_path: PathBuf,
        lang: Lang,
    },
    ExtractZipEntry {
        zip_path: PathBuf,
        entry_name: String,
        target_dir: PathBuf,
    },
    ComputeAllHashes {
        path: PathBuf,
    },
    DeleteToTrash {
        paths: Vec<PathBuf>,
        refresh_dir: PathBuf,
    },
    Rename {
        from: PathBuf,
        to: PathBuf,
        refresh_dir: PathBuf,
    },
    BulkRename {
        pairs: Vec<(PathBuf, PathBuf)>,
        refresh_dir: PathBuf,
    },
    CreateFolder {
        parent: PathBuf,
        name: String,
    },
    CompressZip {
        sources: Vec<PathBuf>,
        target_dir: PathBuf,
        archive_name: String,
    },
    ExtractZip {
        archive: PathBuf,
        target_dir: PathBuf,
    },
    ExecuteMoves {
        moves: Vec<(PathBuf, PathBuf)>,
        refresh_dir: PathBuf,
    },
    FindDuplicates {
        root: PathBuf,
    },
    BuildGlobalIndex {
        roots: Vec<PathBuf>,
    },
}

#[derive(Debug)]
pub enum PreviewPayload {
    Text(String),
    CsvTable(Vec<Vec<String>>),
    ZipList(Vec<String>),
    Image {
        width: usize,
        height: usize,
        orig_width: u32,
        orig_height: u32,
        rgba: Vec<u8>,
    },
    None,
}

#[derive(Debug)]
pub enum WorkerEvent {
    DirScanned {
        tab_id: u64,
        request_id: u64,
        path: PathBuf,
        result: Result<Vec<FileEntry>, String>,
    },
    DeepSearchDone {
        tab_id: u64,
        request_id: u64,
        root: PathBuf,
        entries: Vec<FileEntry>,
    },
    PreviewLoaded {
        request_id: u64,
        path: PathBuf,
        payload: PreviewPayload,
    },
    AllHashesComputed {
        path: PathBuf,
        result: Result<FileHashes, String>,
    },
    FolderSizesComputed {
        tab_id: u64,
        request_id: u64,
        dir: PathBuf,
        sizes: Vec<(PathBuf, u64)>,
    },
    DuplicatesFound {
        groups: Vec<DuplicateGroup>,
    },
    GlobalIndexBuilt {
        items: Vec<IndexedItem>,
    },
    OpCompleted {
        message: String,
        error: Option<String>,
        refresh_dir: PathBuf,
    },
}

#[derive(Debug, Clone)]
pub struct TransferProgress {
    pub active: bool,
    pub is_move: bool,
    pub current_file: String,
    pub done_items: usize,
    pub total_items: usize,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub started_at: Instant,
}

impl Default for TransferProgress {
    fn default() -> Self {
        Self {
            active: false,
            is_move: false,
            current_file: String::new(),
            done_items: 0,
            total_items: 0,
            done_bytes: 0,
            total_bytes: 0,
            started_at: Instant::now(),
        }
    }
}

pub struct FsWorker {
    fast_tx: Sender<WorkerCommand>,
    bg_tx: Sender<WorkerCommand>,
    evt_rx: Receiver<WorkerEvent>,
    size_gen: Arc<AtomicU64>,
    transfer_progress: Arc<Mutex<TransferProgress>>,
    transfer_cancel: Arc<AtomicBool>,
}

impl FsWorker {
    /// Spawns a high-priority worker (directory scan, preview, file ops) and a separate
    /// cancellable background worker (folder sizes, global index, duplicates) so navigation
    /// is never blocked by heavy background scans.
    pub fn spawn(ctx: eframe::egui::Context) -> Self {
        let (fast_tx, fast_rx) = unbounded::<WorkerCommand>();
        let (bg_tx, bg_rx) = unbounded::<WorkerCommand>();
        let (evt_tx, evt_rx) = unbounded::<WorkerEvent>();
        let size_gen = Arc::new(AtomicU64::new(0));
        let transfer_progress = Arc::new(Mutex::new(TransferProgress::default()));
        let transfer_cancel = Arc::new(AtomicBool::new(false));

        let fast_evt_tx = evt_tx.clone();
        let fast_ctx = ctx.clone();
        let fast_prog = Arc::clone(&transfer_progress);
        let fast_cancel = Arc::clone(&transfer_cancel);
        thread::Builder::new()
            .name("fs-fast-worker".to_owned())
            .spawn(move || {
                while let Ok(cmd) = fast_rx.recv() {
                    let event = match cmd {
                        WorkerCommand::Paste {
                            sources,
                            target_dir,
                            is_move,
                        } => handle_paste_with_progress(
                            &sources,
                            &target_dir,
                            is_move,
                            None,
                            &fast_prog,
                            &fast_cancel,
                            &fast_ctx,
                        ),
                        WorkerCommand::PasteWithPolicy {
                            sources,
                            target_dir,
                            is_move,
                            policy,
                        } => handle_paste_with_progress(
                            &sources,
                            &target_dir,
                            is_move,
                            Some(policy),
                            &fast_prog,
                            &fast_cancel,
                            &fast_ctx,
                        ),
                        other => handle_command(other),
                    };
                    let _ = fast_evt_tx.send(event);
                    fast_ctx.request_repaint();
                }
            })
            .expect("failed to spawn fs-fast-worker thread");

        let bg_gen = Arc::clone(&size_gen);
        thread::Builder::new()
            .name("fs-bg-worker".to_owned())
            .spawn(move || {
                #[cfg(windows)]
                lower_current_thread_priority();

                while let Ok(cmd) = bg_rx.recv() {
                    if let WorkerCommand::ComputeFolderSizes {
                        tab_id,
                        request_id,
                        dir,
                        folders,
                    } = cmd
                    {
                        let my_gen = bg_gen.load(Ordering::Relaxed);
                        let mut batch = Vec::with_capacity(4);
                        for f in folders {
                            if bg_gen.load(Ordering::Relaxed) != my_gen {
                                break;
                            }
                            let Some(sz) = compute_folder_size_cancellable(&f, || {
                                bg_gen.load(Ordering::Relaxed) != my_gen
                            }) else {
                                break;
                            };
                            batch.push((f, sz));
                            if batch.len() >= 4 {
                                let _ = evt_tx.send(WorkerEvent::FolderSizesComputed {
                                    tab_id,
                                    request_id,
                                    dir: dir.clone(),
                                    sizes: std::mem::take(&mut batch),
                                });
                                ctx.request_repaint();
                            }
                            thread::sleep(std::time::Duration::from_millis(5));
                        }
                        if !batch.is_empty() && bg_gen.load(Ordering::Relaxed) == my_gen {
                            let _ = evt_tx.send(WorkerEvent::FolderSizesComputed {
                                tab_id,
                                request_id,
                                dir,
                                sizes: batch,
                            });
                            ctx.request_repaint();
                        }
                        continue;
                    }
                    let event = handle_command(cmd);
                    let _ = evt_tx.send(event);
                    ctx.request_repaint();
                }
            })
            .expect("failed to spawn fs-bg-worker thread");

        Self {
            fast_tx,
            bg_tx,
            evt_rx,
            size_gen,
            transfer_progress,
            transfer_cancel,
        }
    }

    pub fn transfer_progress(&self) -> TransferProgress {
        self.transfer_progress
            .lock()
            .map(|p| p.clone())
            .unwrap_or_default()
    }

    pub fn cancel_transfer(&self) {
        self.transfer_cancel.store(true, Ordering::Relaxed);
    }

    pub fn send(&self, cmd: WorkerCommand) {
        match &cmd {
            WorkerCommand::ScanDir { .. } => {
                self.size_gen.fetch_add(1, Ordering::Relaxed);
                let _ = self.fast_tx.send(cmd);
            }
            WorkerCommand::ComputeFolderSizes { .. } => {
                self.size_gen.fetch_add(1, Ordering::Relaxed);
                let _ = self.bg_tx.send(cmd);
            }
            WorkerCommand::BuildGlobalIndex { .. }
            | WorkerCommand::FindDuplicates { .. }
            | WorkerCommand::DeepSearch { .. }
            | WorkerCommand::ContentSearch { .. } => {
                let _ = self.bg_tx.send(cmd);
            }
            _ => {
                let _ = self.fast_tx.send(cmd);
            }
        }
    }

    pub fn try_recv(&self) -> Option<WorkerEvent> {
        self.evt_rx.try_recv().ok()
    }
}

#[cfg(windows)]
fn lower_current_thread_priority() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn SetThreadPriority(h_thread: *mut std::ffi::c_void, priority: i32) -> i32;
    }
    const THREAD_PRIORITY_BELOW_NORMAL: i32 = -1;
    unsafe {
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

fn resolve_transfer_dest(
    src: &Path,
    target_dir: &Path,
    file_name: &str,
    policy: Option<ConflictPolicy>,
) -> Option<(PathBuf, bool)> {
    match policy {
        None => Some((unique_destination(target_dir, file_name), false)),
        Some(pol) => {
            let direct = target_dir.join(file_name);
            let dst = if direct.exists() {
                match pol {
                    ConflictPolicy::Skip => return None,
                    ConflictPolicy::KeepBoth => unique_destination(target_dir, file_name),
                    ConflictPolicy::Overwrite => direct.clone(),
                    ConflictPolicy::OverwriteIfNewer => {
                        let sm = fs::metadata(src).and_then(|m| m.modified()).ok();
                        let dm = fs::metadata(&direct).and_then(|m| m.modified()).ok();
                        if sm > dm { direct.clone() } else { return None }
                    }
                }
            } else {
                direct
            };
            let overwrite = dst.exists()
                && (pol == ConflictPolicy::Overwrite || dst == target_dir.join(file_name));
            Some((dst, overwrite))
        }
    }
}

fn is_access_denied_text(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    m.contains("access denied")
        || m.contains("permission denied")
        || m.contains("0x80270021")
        || m.contains("0x80070005")
        || m.contains("os error 5")
}

fn handle_paste_with_progress(
    sources: &[PathBuf],
    target_dir: &Path,
    is_move: bool,
    policy: Option<ConflictPolicy>,
    progress: &Arc<Mutex<TransferProgress>>,
    cancel: &Arc<AtomicBool>,
    ctx: &eframe::egui::Context,
) -> WorkerEvent {
    cancel.store(false, Ordering::Relaxed);
    let total_bytes: u64 = sources
        .iter()
        .filter_map(|p| fs::metadata(p).ok().map(|m| if m.is_file() { m.len() } else { 0 }))
        .sum();
    if let Ok(mut p) = progress.lock() {
        *p = TransferProgress {
            active: true,
            is_move,
            current_file: String::new(),
            done_items: 0,
            total_items: sources.len(),
            done_bytes: 0,
            total_bytes,
            started_at: Instant::now(),
        };
    }
    ctx.request_repaint();

    let mut count = 0usize;
    let mut err_msg: Option<String> = None;

    for (idx, src) in sources.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            err_msg = Some("Transfer cancelled".to_owned());
            break;
        }
        let Some(file_name) = src.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if is_move && src.parent() == Some(target_dir) {
            continue;
        }
        if let Ok(mut p) = progress.lock() {
            p.current_file = file_name.to_owned();
        }
        ctx.request_repaint();

        let Some((dst, overwrite)) = resolve_transfer_dest(src, target_dir, file_name, policy) else {
            continue;
        };

        let mut res: std::io::Result<()> = Ok(());
        if overwrite {
            res = if dst.is_dir() {
                fs::remove_dir_all(&dst)
            } else {
                fs::remove_file(&dst)
            };
        }

        if res.is_ok() {
            res = if is_move {
                move_path(src, &dst)
            } else {
                let mut last_repaint = Instant::now();
                let mut on_bytes = |n: u64| {
                    if let Ok(mut p) = progress.lock() {
                        p.done_bytes = p.done_bytes.saturating_add(n);
                    }
                    if last_repaint.elapsed().as_millis() >= 60 {
                        last_repaint = Instant::now();
                        ctx.request_repaint();
                    }
                };
                copy_recursive_with_progress(src, &dst, &mut on_bytes, &|| {
                    cancel.load(Ordering::Relaxed)
                })
            };
        }

        if let Err(ref e) = res
            && e.kind() == std::io::ErrorKind::PermissionDenied
            && !cancel.load(Ordering::Relaxed)
        {
            let mut batch = vec![(src.clone(), dst.clone())];
            let mut batch_overwrite = overwrite;
            for rem_src in &sources[idx + 1..] {
                let Some(rem_name) = rem_src.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if is_move && rem_src.parent() == Some(target_dir) {
                    continue;
                }
                if let Some((rem_dst, rem_ow)) =
                    resolve_transfer_dest(rem_src, target_dir, rem_name, policy)
                {
                    batch_overwrite |= rem_ow;
                    batch.push((rem_src.clone(), rem_dst));
                }
            }
            match crate::ntfs_usn::run_elevated_copy_or_move_batch(&batch, is_move, batch_overwrite)
            {
                Ok(()) => {
                    count += batch.len();
                    if let Ok(mut p) = progress.lock() {
                        p.done_items = count;
                    }
                    ctx.request_repaint();
                    break;
                }
                Err(elev_err) => {
                    err_msg = Some(format!("Failed '{file_name}': {elev_err}"));
                    break;
                }
            }
        }

        if let Err(e) = res {
            err_msg = Some(if cancel.load(Ordering::Relaxed) {
                "Transfer cancelled".to_owned()
            } else {
                format!("Failed '{file_name}': {e}")
            });
            break;
        }
        count += 1;
        if let Ok(mut p) = progress.lock() {
            p.done_items = count;
        }
        ctx.request_repaint();
    }

    if let Ok(mut p) = progress.lock() {
        p.active = false;
    }
    ctx.request_repaint();

    if let Some(error) = err_msg {
        return WorkerEvent::OpCompleted {
            message: String::new(),
            error: Some(error),
            refresh_dir: target_dir.to_path_buf(),
        };
    }

    let verb = if is_move { "dipindahkan" } else { "disalin" };
    WorkerEvent::OpCompleted {
        message: format!("{count} item {verb}"),
        error: None,
        refresh_dir: target_dir.to_path_buf(),
    }
}

fn handle_command(cmd: WorkerCommand) -> WorkerEvent {
    match cmd {
        WorkerCommand::ScanDir {
            tab_id,
            request_id,
            path,
            sort,
            lang,
        } => {
            let result = match scan_directory(&path, lang) {
                Ok(mut entries) => {
                    sort_entries(&mut entries, sort);
                    Ok(entries)
                }
                Err(e) => Err(match lang {
                    Lang::Id => format!("Tidak dapat membuka folder: {e}"),
                    Lang::Ja => format!("フォルダーを開けません: {e}"),
                    Lang::Ko => format!("폴더를 열 수 없습니다: {e}"),
                    Lang::Zh => format!("无法打开文件夹: {e}"),
                    _ => format!("Unable to open folder: {e}"),
                }),
            };
            WorkerEvent::DirScanned {
                tab_id,
                request_id,
                path,
                result,
            }
        }
        WorkerCommand::DeepSearch {
            tab_id,
            request_id,
            root,
            query,
            lang,
        } => {
            let entries = deep_search_directory(&root, &query, lang, 500);
            WorkerEvent::DeepSearchDone {
                tab_id,
                request_id,
                root,
                entries,
            }
        }
        WorkerCommand::ContentSearch {
            tab_id,
            request_id,
            root,
            needle,
            lang,
        } => {
            let entries = content_search_directory(&root, &needle, lang, 250);
            WorkerEvent::DeepSearchDone {
                tab_id,
                request_id,
                root,
                entries,
            }
        }
        WorkerCommand::ComputeFolderSizes {
            tab_id,
            request_id,
            dir,
            folders,
        } => {
            let sizes = folders
                .into_par_iter()
                .map(|f| {
                    let sz = compute_folder_size_recursive(&f);
                    (f, sz)
                })
                .collect();
            WorkerEvent::FolderSizesComputed {
                tab_id,
                request_id,
                dir,
                sizes,
            }
        }
        WorkerCommand::LoadPreview {
            request_id,
            path,
            kind,
        } => {
            let payload = load_preview_payload(&path, kind);
            WorkerEvent::PreviewLoaded {
                request_id,
                path,
                payload,
            }
        }
        WorkerCommand::Paste {
            sources,
            target_dir,
            is_move,
        } => {
            let mut count = 0usize;
            for src in &sources {
                let Some(file_name) = src.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if is_move && src.parent() == Some(target_dir.as_path()) {
                    continue;
                }
                let dst = unique_destination(&target_dir, file_name);
                let res = if is_move {
                    move_path(src, &dst)
                } else {
                    copy_recursive(src, &dst)
                };
                if let Err(e) = res {
                    return WorkerEvent::OpCompleted {
                        message: String::new(),
                        error: Some(format!("Gagal memproses '{file_name}': {e}")),
                        refresh_dir: target_dir,
                    };
                }
                count += 1;
            }
            let verb = if is_move { "dipindahkan" } else { "disalin" };
            WorkerEvent::OpCompleted {
                message: format!("{count} item {verb}"),
                error: None,
                refresh_dir: target_dir,
            }
        }
        WorkerCommand::DeleteToTrash { paths, refresh_dir } => {
            let total = paths.len();
            let res = move_to_trash(&paths).or_else(|err| {
                if is_access_denied_text(&err) {
                    crate::ntfs_usn::run_elevated_delete_to_trash(&paths)
                        .map_err(|e| format!("{err} ({e})"))
                } else {
                    Err(err)
                }
            });
            match res {
                Ok(()) => WorkerEvent::OpCompleted {
                    message: format!("{total} item dipindahkan ke Recycle Bin"),
                    error: None,
                    refresh_dir,
                },
                Err(err) => WorkerEvent::OpCompleted {
                    message: String::new(),
                    error: Some(err),
                    refresh_dir,
                },
            }
        }
        WorkerCommand::Rename {
            from,
            to,
            refresh_dir,
        } => {
            let res = match fs::rename(&from, &to) {
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    crate::ntfs_usn::run_elevated_rename_batch(&[(from, to)])
                }
                other => other,
            };
            match res {
                Ok(()) => WorkerEvent::OpCompleted {
                    message: "Nama berhasil diubah".to_owned(),
                    error: None,
                    refresh_dir,
                },
                Err(e) => WorkerEvent::OpCompleted {
                    message: String::new(),
                    error: Some(format!("Gagal mengubah nama: {e}")),
                    refresh_dir,
                },
            }
        }
        WorkerCommand::BulkRename { pairs, refresh_dir } => {
            let mut count = 0usize;
            let mut denied_pairs = Vec::new();
            for (from, to) in pairs {
                if from == to {
                    continue;
                }
                match fs::rename(&from, &to) {
                    Ok(()) => count += 1,
                    Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                        denied_pairs.push((from, to));
                    }
                    Err(_) => {}
                }
            }
            if !denied_pairs.is_empty()
                && crate::ntfs_usn::run_elevated_rename_batch(&denied_pairs).is_ok()
            {
                count += denied_pairs.len();
            }
            WorkerEvent::OpCompleted {
                message: format!("{count} item renamed"),
                error: None,
                refresh_dir,
            }
        }
        WorkerCommand::CreateFolder { parent, name } => {
            let target = unique_destination(&parent, &name);
            let res = match fs::create_dir(&target) {
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    crate::ntfs_usn::run_elevated_create_dir(&target)
                }
                other => other,
            };
            match res {
                Ok(()) => WorkerEvent::OpCompleted {
                    message: format!(
                        "Folder '{}' dibuat",
                        target.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    error: None,
                    refresh_dir: parent,
                },
                Err(e) => WorkerEvent::OpCompleted {
                    message: String::new(),
                    error: Some(format!("Gagal membuat folder: {e}")),
                    refresh_dir: parent,
                },
            }
        }
        WorkerCommand::CompressZip {
            sources,
            target_dir,
            archive_name,
        } => {
            let zip_path = unique_destination(&target_dir, &archive_name);
            match compress_to_zip(&sources, &zip_path) {
                Ok(()) => WorkerEvent::OpCompleted {
                    message: format!(
                        "ZIP: {}",
                        zip_path.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    error: None,
                    refresh_dir: target_dir,
                },
                Err(e) => WorkerEvent::OpCompleted {
                    message: String::new(),
                    error: Some(format!("ZIP error: {e}")),
                    refresh_dir: target_dir,
                },
            }
        }
        WorkerCommand::ExtractZip {
            archive,
            target_dir,
        } => {
            let stem = archive
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("extracted");
            let dest = unique_destination(&target_dir, stem);
            let _ = fs::create_dir_all(&dest);
            match extract_archive_here(&archive, &dest) {
                Ok(n) => WorkerEvent::OpCompleted {
                    message: format!("Extracted {n} items"),
                    error: None,
                    refresh_dir: target_dir,
                },
                Err(e) => WorkerEvent::OpCompleted {
                    message: String::new(),
                    error: Some(format!("Extract error: {e}")),
                    refresh_dir: target_dir,
                },
            }
        }
        WorkerCommand::ComputeAllHashes { path } => WorkerEvent::AllHashesComputed {
            result: compute_all_hashes(&path).map_err(|e| format!("Hash error: {e}")),
            path,
        },
        WorkerCommand::ScanZip {
            tab_id,
            request_id,
            zip_path,
            lang,
        } => {
            let result = scan_zip_virtual_entries(&zip_path, lang)
                .map_err(|e| format!("ZIP error: {e}"));
            WorkerEvent::DirScanned {
                tab_id,
                request_id,
                path: zip_path,
                result,
            }
        }
        WorkerCommand::ExtractZipEntry {
            zip_path,
            entry_name,
            target_dir,
        } => match extract_single_zip_entry(&zip_path, &entry_name, &target_dir) {
            Ok(dest) => WorkerEvent::OpCompleted {
                message: format!(
                    "Extracted: {}",
                    dest.file_name().unwrap_or_default().to_string_lossy()
                ),
                error: None,
                refresh_dir: target_dir,
            },
            Err(e) => WorkerEvent::OpCompleted {
                message: String::new(),
                error: Some(format!("Extract error: {e}")),
                refresh_dir: target_dir,
            },
        },
        WorkerCommand::PasteWithPolicy {
            sources,
            target_dir,
            is_move,
            policy,
        } => {
            let mut count = 0usize;
            for src in &sources {
                let Some(file_name) = src.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if is_move && src.parent() == Some(target_dir.as_path()) {
                    continue;
                }
                let direct = target_dir.join(file_name);
                let dst = if direct.exists() {
                    match policy {
                        ConflictPolicy::Skip => continue,
                        ConflictPolicy::KeepBoth => unique_destination(&target_dir, file_name),
                        ConflictPolicy::Overwrite => direct,
                        ConflictPolicy::OverwriteIfNewer => {
                            let sm = fs::metadata(src).and_then(|m| m.modified()).ok();
                            let dm = fs::metadata(&direct).and_then(|m| m.modified()).ok();
                            if sm > dm {
                                direct
                            } else {
                                continue;
                            }
                        }
                    }
                } else {
                    direct
                };
                if dst.exists() && policy == ConflictPolicy::Overwrite || (dst == target_dir.join(file_name) && dst.exists()) {
                    if dst.is_dir() {
                        let _ = fs::remove_dir_all(&dst);
                    } else {
                        let _ = fs::remove_file(&dst);
                    }
                }
                let res = if is_move {
                    move_path(src, &dst)
                } else {
                    copy_recursive(src, &dst)
                };
                if let Err(e) = res {
                    return WorkerEvent::OpCompleted {
                        message: String::new(),
                        error: Some(format!("Failed '{file_name}': {e}")),
                        refresh_dir: target_dir,
                    };
                }
                count += 1;
            }
            WorkerEvent::OpCompleted {
                message: format!("{count} item(s) processed"),
                error: None,
                refresh_dir: target_dir,
            }
        }
        WorkerCommand::ExecuteMoves { moves, refresh_dir } => {
            let mut count = 0usize;
            for (from, to) in moves {
                if let Some(parent) = to.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if move_path(&from, &to).is_ok() {
                    count += 1;
                }
            }
            WorkerEvent::OpCompleted {
                message: format!("{count} items moved"),
                error: None,
                refresh_dir,
            }
        }
        WorkerCommand::FindDuplicates { root } => WorkerEvent::DuplicatesFound {
            groups: find_duplicates(&root),
        },
        WorkerCommand::BuildGlobalIndex { roots } => WorkerEvent::GlobalIndexBuilt {
            items: build_global_index(&roots, 120_000),
        },
    }
}

fn load_preview_payload(path: &PathBuf, kind: FileKind) -> PreviewPayload {
    if kind == FileKind::Archive
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        let items = list_zip_entries(path, 60);
        if !items.is_empty() {
            return PreviewPayload::ZipList(items);
        }
    }

    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
        && let Ok(mut file) = File::open(path)
    {
        let mut buf = vec![0u8; 8192];
        if let Ok(n) = file.read(&mut buf) {
            buf.truncate(n);
            let text = String::from_utf8_lossy(&buf);
            let rows: Vec<Vec<String>> = text
                .lines()
                .take(25)
                .map(|line| {
                    line.split(',')
                        .take(6)
                        .map(|c| c.trim().trim_matches('"').to_owned())
                        .collect()
                })
                .collect();
            if !rows.is_empty() {
                return PreviewPayload::CsvTable(rows);
            }
        }
    }

    if kind.is_text_previewable() {
        let Ok(mut file) = File::open(path) else {
            return PreviewPayload::None;
        };
        let mut buf = [0u8; 8192];
        let Ok(n) = file.read(&mut buf) else {
            return PreviewPayload::None;
        };
        let text = String::from_utf8_lossy(&buf[..n]).into_owned();
        return PreviewPayload::Text(text);
    }

    if kind.is_image_previewable() {
        if let Ok(meta) = fs::metadata(path)
            && meta.len() > 25 * 1024 * 1024
        {
            return PreviewPayload::None;
        }
        if let Ok(img) = image::open(path) {
            let orig_width = img.width();
            let orig_height = img.height();
            let thumb = if orig_width > 360 || orig_height > 360 {
                img.resize(360, 360, FilterType::Triangle)
            } else {
                img
            };
            let rgba_img = thumb.to_rgba8();
            let (w, h) = rgba_img.dimensions();
            return PreviewPayload::Image {
                width: w as usize,
                height: h as usize,
                orig_width,
                orig_height,
                rgba: rgba_img.into_raw(),
            };
        }
    }

    // Fallback to Windows Shell / embedded thumbnail for videos, PDFs, PSDs, etc.
    if let Some((width, height, rgba)) = crate::thumbnails::load_thumbnail_rgba(path, 360) {
        return PreviewPayload::Image {
            width,
            height,
            orig_width: width as u32,
            orig_height: height as u32,
            rgba,
        };
    }

    // Fallback to compact hex dump preview for binary/unknown files.
    if let Some(hex) = read_hex_snippet(path, 256) {
        return PreviewPayload::Text(hex);
    }

    PreviewPayload::None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_access_denied_messages_and_resolves_overwrite() {
        assert!(is_access_denied_text("windows error: access denied to the source (0x80270021)"));
        assert!(is_access_denied_text("Access is denied. (os error 5)"));
        assert!(!is_access_denied_text("file not found"));

        let tmp = std::env::temp_dir();
        let existing = std::env::current_exe().unwrap();
        let parent = existing.parent().unwrap();
        let fname = existing.file_name().unwrap().to_str().unwrap();
        let (dst, overwrite) =
            resolve_transfer_dest(&existing, parent, fname, Some(ConflictPolicy::Overwrite)).unwrap();
        assert_eq!(dst, existing);
        assert!(overwrite);
        let (dst2, ow2) = resolve_transfer_dest(&existing, &tmp, fname, None).unwrap();
        assert_eq!(dst2.parent(), Some(tmp.as_path()));
        assert!(!ow2);
    }
}
