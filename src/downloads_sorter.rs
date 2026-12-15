use crate::fs_ops::{cleanup_bucket_for_path, unique_destination};
use crate::i18n::Lang;
use crossbeam_channel::{Receiver, unbounded};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct SortedDownloadEvent {
    pub file_name: String,
    pub bucket: &'static str,
}

const INCOMPLETE_EXTS: &[&str] = &[
    "crdownload",
    "part",
    "tmp",
    "temp",
    "opdownload",
    "download",
    "!ut",
    "aria2",
    "bc!",
    "partial",
    "filepart",
    "lnk",
];

pub fn is_incomplete_download(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return true;
    };
    if name.starts_with('.')
        || name.eq_ignore_ascii_case("desktop.ini")
        || name.eq_ignore_ascii_case("thumbs.db")
    {
        return true;
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    matches!(ext.as_deref(), Some(e) if INCOMPLETE_EXTS.contains(&e))
}

fn is_file_unlocked_and_stable(path: &Path) -> bool {
    let Ok(m1) = fs::metadata(path) else {
        return false;
    };
    if !m1.is_file() {
        return false;
    }
    if fs::OpenOptions::new().read(true).write(true).open(path).is_err() {
        return false;
    }
    std::thread::sleep(Duration::from_millis(120));
    let Ok(m2) = fs::metadata(path) else {
        return false;
    };
    m1.len() == m2.len()
}

fn move_file_into_bucket(path: &Path, downloads_dir: &Path, lang: Lang) -> Option<SortedDownloadEvent> {
    if !path.is_file() || is_incomplete_download(path) {
        return None;
    }
    let file_name = path.file_name()?.to_str()?.to_owned();
    let bucket = cleanup_bucket_for_path(path, lang)?;
    let target_dir = downloads_dir.join(bucket);
    if fs::create_dir_all(&target_dir).is_err() {
        return None;
    }
    let dst = unique_destination(&target_dir, &file_name);
    if fs::rename(path, &dst).is_err() {
        if fs::copy(path, &dst).is_err() {
            return None;
        }
        let _ = fs::remove_file(path);
    }
    Some(SortedDownloadEvent { file_name, bucket })
}

/// Immediately sorts all completed top-level files currently inside `downloads_dir`.
pub fn sort_directory_now(downloads_dir: &Path, lang: Lang) -> Vec<SortedDownloadEvent> {
    let Ok(read) = fs::read_dir(downloads_dir) else {
        return Vec::new();
    };
    let mut events = Vec::new();
    for item in read.flatten() {
        let p = item.path();
        if let Some(ev) = move_file_into_bucket(&p, downloads_dir, lang) {
            events.push(ev);
        }
    }
    events
}

pub struct DownloadsAutoSorter {
    enabled: Arc<AtomicBool>,
    lang_code: Arc<AtomicU8>,
    downloads_dir: Option<PathBuf>,
    event_rx: Receiver<SortedDownloadEvent>,
}

impl DownloadsAutoSorter {
    pub fn spawn(
        ctx: eframe::egui::Context,
        downloads_dir: Option<PathBuf>,
        initial_enabled: bool,
        initial_lang: Lang,
    ) -> Self {
        let enabled = Arc::new(AtomicBool::new(initial_enabled));
        let lang_code = Arc::new(AtomicU8::new(lang_to_u8(initial_lang)));
        let (event_tx, event_rx) = unbounded::<SortedDownloadEvent>();

        if let Some(dir) = downloads_dir.clone() {
            let enabled_bg = Arc::clone(&enabled);
            let lang_bg = Arc::clone(&lang_code);

            std::thread::spawn(move || {
                let (fs_tx, fs_rx) = unbounded::<notify::Result<Event>>();
                let mut watcher: Option<RecommendedWatcher> =
                    notify::recommended_watcher(move |res| {
                        let _ = fs_tx.send(res);
                    })
                    .ok();

                if let Some(w) = watcher.as_mut() {
                    let _ = w.watch(&dir, RecursiveMode::NonRecursive);
                }

                // path -> (last_event_time, retry_count)
                let mut pending: HashMap<PathBuf, (Instant, u8)> = HashMap::new();

                loop {
                    match fs_rx.recv_timeout(Duration::from_millis(350)) {
                        Ok(Ok(ev)) if !ev.kind.is_access() => {
                            if enabled_bg.load(Ordering::Relaxed) {
                                for p in ev.paths {
                                    if p.parent() == Some(dir.as_path()) {
                                        pending.insert(p, (Instant::now(), 0));
                                    }
                                }
                            }
                        }
                        Ok(_) => {}
                        Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                        Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    }

                    if !enabled_bg.load(Ordering::Relaxed) {
                        pending.clear();
                        continue;
                    }

                    let now = Instant::now();
                    let ready: Vec<PathBuf> = pending
                        .iter()
                        .filter(|(_, (ts, _))| now.duration_since(*ts) >= Duration::from_millis(750))
                        .map(|(p, _)| p.clone())
                        .collect();

                    let lang = u8_to_lang(lang_bg.load(Ordering::Relaxed));
                    for path in ready {
                        let Some((_, retries)) = pending.remove(&path) else {
                            continue;
                        };
                        if !path.is_file() || is_incomplete_download(&path) {
                            continue;
                        }
                        if !is_file_unlocked_and_stable(&path) {
                            if retries < 20 {
                                pending.insert(path, (Instant::now(), retries + 1));
                            }
                            continue;
                        }
                        if let Some(sorted) = move_file_into_bucket(&path, &dir, lang) {
                            let _ = event_tx.send(sorted);
                            ctx.request_repaint();
                        }
                    }
                }
                drop(watcher);
            });
        }

        Self {
            enabled,
            lang_code,
            downloads_dir,
            event_rx,
        }
    }

    pub fn set_enabled(&self, val: bool) {
        self.enabled.store(val, Ordering::Relaxed);
    }

    pub fn set_lang(&self, lang: Lang) {
        self.lang_code.store(lang_to_u8(lang), Ordering::Relaxed);
    }

    pub fn downloads_dir(&self) -> Option<&PathBuf> {
        self.downloads_dir.as_ref()
    }

    pub fn try_recv(&self) -> Option<SortedDownloadEvent> {
        self.event_rx.try_recv().ok()
    }
}

fn lang_to_u8(lang: Lang) -> u8 {
    match lang {
        Lang::En => 0,
        Lang::Id => 1,
    }
}

fn u8_to_lang(v: u8) -> Lang {
    match v {
        1 => Lang::Id,
        _ => Lang::En,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_incomplete_download_extensions() {
        assert!(is_incomplete_download(Path::new("file.crdownload")));
        assert!(is_incomplete_download(Path::new("video.part")));
        assert!(is_incomplete_download(Path::new("archive.tmp")));
        assert!(is_incomplete_download(Path::new("desktop.ini")));
        assert!(is_incomplete_download(Path::new(".hidden")));
        assert!(!is_incomplete_download(Path::new("photo.png")));
        assert!(!is_incomplete_download(Path::new("report.pdf")));
    }

    #[test]
    fn sorts_downloads_into_category_folders() {
        let dir = std::env::temp_dir().join(format!("endfex_dl_sort_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        fs::write(dir.join("photo.png"), b"img").unwrap();
        fs::write(dir.join("notes.pdf"), b"pdf").unwrap();
        fs::write(dir.join("bundle.zip"), b"zip").unwrap();
        fs::write(dir.join("setup.exe"), b"exe").unwrap();
        fs::write(dir.join("downloading.crdownload"), b"tmp").unwrap();

        let moved = sort_directory_now(&dir, Lang::En);
        assert_eq!(moved.len(), 4);
        assert!(dir.join("Images").join("photo.png").is_file());
        assert!(dir.join("Documents").join("notes.pdf").is_file());
        assert!(dir.join("Archives").join("bundle.zip").is_file());
        assert!(dir.join("Installers").join("setup.exe").is_file());
        assert!(dir.join("downloading.crdownload").is_file());

        let _ = fs::remove_dir_all(&dir);
    }
}
