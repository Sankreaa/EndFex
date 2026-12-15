use crossbeam_channel::{Receiver, unbounded};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Lightweight non-recursive directory watcher for auto-refreshing the active folder.
pub struct DirWatcher {
    watcher: Option<RecommendedWatcher>,
    rx: Receiver<notify::Result<Event>>,
    watched_path: Option<PathBuf>,
    last_refresh: Instant,
    pending_event: bool,
    pending_paths: Vec<PathBuf>,
}

impl DirWatcher {
    pub fn new(ctx: eframe::egui::Context) -> Self {
        let (tx, rx) = unbounded::<notify::Result<Event>>();
        let watcher = notify::recommended_watcher(move |res| {
            let _ = tx.send(res);
            ctx.request_repaint();
        })
        .ok();

        Self {
            watcher,
            rx,
            watched_path: None,
            last_refresh: Instant::now(),
            pending_event: false,
            pending_paths: Vec::new(),
        }
    }

    /// Switches the watched directory to `path`.
    pub fn watch(&mut self, path: &Path) {
        if self.watched_path.as_deref() == Some(path) {
            return;
        }
        let Some(watcher) = self.watcher.as_mut() else {
            return;
        };
        if let Some(prev) = self.watched_path.take() {
            let _ = watcher.unwatch(&prev);
        }
        if watcher.watch(path, RecursiveMode::NonRecursive).is_ok() {
            self.watched_path = Some(path.to_path_buf());
        }
        // Drain stale events from previous directory.
        while self.rx.try_recv().is_ok() {}
        self.pending_event = false;
        self.pending_paths.clear();
    }

    /// Returns changed paths when the active directory should be re-scanned (debounced to 350ms).
    /// Ignores access and metadata-only events so reading thumbnails never triggers a flicker loop.
    pub fn poll_changes(&mut self) -> Option<Vec<PathBuf>> {
        let mut saw_change = false;
        while let Ok(res) = self.rx.try_recv() {
            if let Ok(event) = res {
                let is_metadata_only = matches!(
                    event.kind,
                    notify::EventKind::Modify(notify::event::ModifyKind::Metadata(_))
                );
                if !event.kind.is_access() && !is_metadata_only {
                    saw_change = true;
                    for p in event.paths {
                        if !self.pending_paths.contains(&p) {
                            self.pending_paths.push(p);
                        }
                    }
                }
            }
        }
        if saw_change {
            self.pending_event = true;
        }
        if self.pending_event && self.last_refresh.elapsed() >= Duration::from_millis(350) {
            self.pending_event = false;
            self.last_refresh = Instant::now();
            return Some(std::mem::take(&mut self.pending_paths));
        }
        None
    }
}
