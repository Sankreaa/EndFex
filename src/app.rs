use crate::config::{AppConfig, ViewMode};
use crate::fs_ops::{
    DiskInfo, DuplicateGroup, FileEntry, FileProperties, IndexedItem, SortState,
    active_disk_for_path, build_file_entry, detect_git_branch, detect_onedrive_dir,
    format_modified, format_size, fuzzy_score, list_disks, plan_smart_cleanup,
    read_file_properties, reformat_entries, set_file_readonly, sort_entries,
};
use crate::fs_worker::{FsWorker, PreviewPayload, WorkerCommand, WorkerEvent};
use crate::i18n::Lang;
use crate::ui::commandbar::{CommandBarAction, TypeFilter, show_command_bar};
use crate::ui::file_view::{FileViewAction, show_file_view};
use crate::ui::home_view::{HomeAction, show_home_view};
use crate::ui::preview::{PreviewAction, PreviewContent, show_preview_panel};
use crate::ui::sidebar::{SidebarAction, SidebarData, show_sidebar};
use crate::ui::tabbar::{TabBarAction, TabDescriptor, show_tabbar, tab_title_for_path};
use crate::ui::theme::AppTheme;
use crate::ui::topbar::{TopbarAction, show_topbar};
use crate::ui::treemap::{TreemapAction, show_treemap};
use crate::watcher::DirWatcher;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Frame, Id, LayerId, Margin, Order, RichText, Stroke, Vec2,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct ClipboardState {
    paths: Vec<PathBuf>,
    is_move: bool,
}

#[derive(Debug, Clone)]
enum UndoAction {
    Rename { from: PathBuf, to: PathBuf },
    BulkRename { pairs: Vec<(PathBuf, PathBuf)> },
    Moves { moves: Vec<(PathBuf, PathBuf)> },
}

#[derive(Debug, Clone)]
enum ModalDialog {
    Rename {
        target: PathBuf,
        new_name: String,
    },
    BulkRename {
        targets: Vec<PathBuf>,
        find: String,
        replace: String,
        prefix: String,
        suffix: String,
        use_counter: bool,
    },
    NewFolder {
        name: String,
    },
    CommandPalette {
        query: String,
        selected: usize,
    },
    Properties(FileProperties),
    SmartCleanup {
        dir: PathBuf,
        moves: Vec<(PathBuf, PathBuf)>,
    },
    Duplicates {
        groups: Vec<DuplicateGroup>,
        scanning: bool,
    },
    GlobalSearch {
        query: String,
        selected: usize,
    },
    QuickLook,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivePane {
    Primary,
    Secondary,
}

struct TabState {
    id: u64,
    current_path: PathBuf,
    history_back: Vec<PathBuf>,
    history_forward: Vec<PathBuf>,
    entries: Vec<FileEntry>,
    visible_indices: Vec<usize>,
    selected_indices: BTreeSet<usize>,
    primary_idx: Option<usize>,
    sort: SortState,
    type_filter: TypeFilter,
    search_query: String,
    last_search_query: String,
    editing_path: bool,
    path_input: String,
    loading: bool,
    error_message: Option<String>,
    scan_seq: u64,
    git_branch: Option<String>,
}

impl TabState {
    fn new(id: u64, path: PathBuf) -> Self {
        let git_branch = detect_git_branch(&path);
        Self {
            id,
            path_input: path.to_string_lossy().into_owned(),
            current_path: path,
            history_back: Vec::new(),
            history_forward: Vec::new(),
            entries: Vec::new(),
            visible_indices: Vec::new(),
            selected_indices: BTreeSet::new(),
            primary_idx: None,
            sort: SortState::default(),
            type_filter: TypeFilter::All,
            search_query: String::new(),
            last_search_query: String::new(),
            editing_path: false,
            loading: false,
            error_message: None,
            scan_seq: 0,
            git_branch,
        }
    }

    fn rebuild_filter(&mut self, show_hidden: bool) {
        let q = self.search_query.trim().to_lowercase();
        self.visible_indices.clear();
        if q.is_empty() {
            for (idx, entry) in self.entries.iter().enumerate() {
                if (show_hidden || !entry.is_hidden) && self.type_filter.matches(entry.kind) {
                    self.visible_indices.push(idx);
                }
            }
        } else {
            let mut scored: Vec<(i32, usize)> = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| (show_hidden || !e.is_hidden) && self.type_filter.matches(e.kind))
                .filter_map(|(idx, e)| fuzzy_score(&e.name_lower, &q).map(|s| (s, idx)))
                .collect();
            scored.sort_by(|a, b| b.0.cmp(&a.0));
            self.visible_indices.extend(scored.into_iter().map(|(_, idx)| idx));
        }
        self.selected_indices
            .retain(|idx| self.visible_indices.contains(idx));
        if let Some(p) = self.primary_idx
            && !self.visible_indices.contains(&p)
        {
            self.primary_idx = self.selected_indices.iter().next().copied();
        }
        self.last_search_query = self.search_query.clone();
    }
}

pub struct ExplorerApp {
    config: AppConfig,
    theme: AppTheme,
    lang: Lang,
    worker: FsWorker,
    watcher: DirWatcher,
    sidebar_data: SidebarData,
    disks: Vec<DiskInfo>,
    home_dir: Option<PathBuf>,
    username: String,

    tabs: Vec<TabState>,
    active_tab: usize,
    split_pane: Option<TabState>,
    active_pane: ActivePane,
    next_tab_id: u64,

    focus_search: bool,
    status_toast: Option<(String, Instant)>,
    preview_seq: u64,
    col_widths: [f32; 3],

    preview_for_path: Option<PathBuf>,
    preview_content: PreviewContent,

    global_index: Vec<IndexedItem>,
    indexing_global: bool,

    clipboard: Option<ClipboardState>,
    internal_drag: Option<Vec<PathBuf>>,
    undo_stack: Vec<UndoAction>,
    modal: Option<ModalDialog>,
}

impl ExplorerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = AppConfig::load();
        let theme = AppTheme::from_mode(config.resolved_theme(), config.accent);
        theme.apply(&cc.egui_ctx);

        let lang = config.resolved_lang();
        let worker = FsWorker::spawn(cc.egui_ctx.clone());
        let watcher = DirWatcher::new(cc.egui_ctx.clone());
        let onedrive = detect_onedrive_dir();
        let sidebar_data = SidebarData::detect(onedrive, lang);
        let disks = list_disks();
        let home_dir = dirs::home_dir();
        let username = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "User".to_owned());
        let fallback_path = home_dir
            .clone()
            .or_else(|| disks.first().map(|d| d.mount_point.clone()))
            .unwrap_or_else(|| PathBuf::from("."));

        let mut tabs = Vec::new();
        let mut next_id = 1u64;
        for p in &config.saved_tabs {
            if p.is_dir() {
                tabs.push(TabState::new(next_id, p.clone()));
                next_id += 1;
            }
        }
        if tabs.is_empty() {
            tabs.push(TabState::new(next_id, fallback_path));
            next_id += 1;
        }
        let active_tab = config.saved_active_tab.min(tabs.len() - 1);
        let active_tab_id = tabs[active_tab].id;

        let mut app = Self {
            config,
            theme,
            lang,
            worker,
            watcher,
            sidebar_data,
            disks,
            home_dir,
            username,
            tabs,
            active_tab,
            split_pane: None,
            active_pane: ActivePane::Primary,
            next_tab_id: next_id,
            focus_search: false,
            status_toast: None,
            preview_seq: 0,
            col_widths: [115.0, 95.0, 100.0],
            preview_for_path: None,
            preview_content: PreviewContent::None,
            global_index: Vec::new(),
            indexing_global: false,
            clipboard: None,
            internal_drag: None,
            undo_stack: Vec::new(),
            modal: None,
        };
        app.request_scan_by_id(active_tab_id);
        app
    }

    fn pane(&self) -> &TabState {
        match self.active_pane {
            ActivePane::Secondary => self.split_pane.as_ref().unwrap_or(&self.tabs[self.active_tab]),
            ActivePane::Primary => &self.tabs[self.active_tab],
        }
    }

    fn pane_mut(&mut self) -> &mut TabState {
        match self.active_pane {
            ActivePane::Secondary if self.split_pane.is_some() => {
                self.split_pane.as_mut().expect("checked")
            }
            _ => &mut self.tabs[self.active_tab],
        }
    }

    fn find_tab_by_id_mut(&mut self, id: u64) -> Option<&mut TabState> {
        if let Some(sp) = self.split_pane.as_mut()
            && sp.id == id
        {
            return Some(sp);
        }
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn default_home_path(&self) -> PathBuf {
        self.home_dir
            .clone()
            .or_else(|| self.disks.first().map(|d| d.mount_point.clone()))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), Instant::now()));
    }

    fn save_tab_session(&mut self) {
        self.config.saved_tabs = self.tabs.iter().map(|t| t.current_path.clone()).collect();
        self.config.saved_active_tab = self.active_tab;
        self.config.save();
    }

    fn execute_drop_into(&mut self, sources: Vec<PathBuf>, target_dir: PathBuf, is_copy: bool) {
        let filtered: Vec<PathBuf> = sources
            .into_iter()
            .filter(|s| s != &target_dir && s.parent() != Some(target_dir.as_path()))
            .collect();
        if filtered.is_empty() {
            return;
        }
        self.worker.send(WorkerCommand::Paste {
            sources: filtered,
            target_dir,
            is_move: !is_copy,
        });
    }

    fn open_new_tab(&mut self, path: PathBuf) {
        if !path.is_dir() {
            self.set_toast(self.lang.folder_not_found(&path));
            return;
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(TabState::new(id, path));
        let idx = self.tabs.len() - 1;
        self.active_pane = ActivePane::Primary;
        self.switch_tab(idx);
        self.request_scan_by_id(id);
        self.save_tab_session();
    }

    fn switch_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        self.active_tab = idx;
        self.active_pane = ActivePane::Primary;
        self.preview_for_path = None;
        self.preview_content = PreviewContent::None;
        let path = self.tabs[idx].current_path.clone();
        self.watcher.watch(&path);
        if self.tabs[idx].entries.is_empty() && !self.tabs[idx].loading {
            let id = self.tabs[idx].id;
            self.request_scan_by_id(id);
        }
        self.save_tab_session();
    }

    fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs.len() == 1 {
            let home = self.default_home_path();
            self.active_pane = ActivePane::Primary;
            self.navigate_to(home, false);
            return;
        }
        self.tabs.remove(idx);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        } else if idx < self.active_tab {
            self.active_tab -= 1;
        }
        self.switch_tab(self.active_tab);
        self.save_tab_session();
    }

    fn toggle_split_view(&mut self) {
        if self.split_pane.is_some() {
            self.split_pane = None;
            self.active_pane = ActivePane::Primary;
        } else {
            let id = self.next_tab_id;
            self.next_tab_id += 1;
            let path = self.tabs[self.active_tab].current_path.clone();
            self.split_pane = Some(TabState::new(id, path));
            self.active_pane = ActivePane::Secondary;
            self.request_scan_by_id(id);
        }
    }

    fn navigate_to(&mut self, target: PathBuf, record_history: bool) {
        if !target.is_dir() {
            self.set_toast(self.lang.folder_not_found(&target));
            return;
        }
        let id = {
            let tab = self.pane_mut();
            if record_history && target != tab.current_path {
                tab.history_back.push(tab.current_path.clone());
                tab.history_forward.clear();
            }
            tab.current_path = target.clone();
            tab.path_input = target.to_string_lossy().into_owned();
            tab.editing_path = false;
            tab.selected_indices.clear();
            tab.primary_idx = None;
            tab.search_query.clear();
            tab.last_search_query.clear();
            tab.git_branch = detect_git_branch(&target);
            tab.id
        };
        self.preview_for_path = None;
        self.preview_content = PreviewContent::None;
        self.request_scan_by_id(id);
        self.save_tab_session();
    }

    fn show_tagged_virtual_view(&mut self, tag_key: &str) {
        let lang = self.lang;
        let show_hidden = self.config.show_hidden;
        let entries: Vec<FileEntry> = self
            .config
            .file_tags
            .iter()
            .filter(|(_, v)| v.as_str() == tag_key)
            .filter_map(|(path, _)| {
                let name = path.file_name()?.to_string_lossy().into_owned();
                let meta = fs::symlink_metadata(path).ok();
                Some(build_file_entry(path.clone(), name, meta, lang, false))
            })
            .collect();
        let count = entries.len();
        let tab = self.pane_mut();
        tab.entries = entries;
        tab.selected_indices.clear();
        tab.primary_idx = None;
        tab.rebuild_filter(show_hidden);
        self.set_toast(format!("{}: {}", lang.tag_label(tag_key), count));
    }

    fn go_back(&mut self) {
        if let Some(prev) = self.pane_mut().history_back.pop() {
            let cur = self.pane().current_path.clone();
            self.pane_mut().history_forward.push(cur);
            self.navigate_to(prev, false);
        }
    }

    fn go_forward(&mut self) {
        if let Some(next) = self.pane_mut().history_forward.pop() {
            let cur = self.pane().current_path.clone();
            self.pane_mut().history_back.push(cur);
            self.navigate_to(next, false);
        }
    }

    fn go_up(&mut self) {
        if let Some(parent) = self.pane().current_path.parent().map(Path::to_path_buf) {
            self.navigate_to(parent, true);
        }
    }

    fn request_scan_by_id(&mut self, tab_id: u64) {
        let lang = self.lang;
        let active_id = self.pane().id;
        let Some(tab) = self.find_tab_by_id_mut(tab_id) else {
            return;
        };
        tab.scan_seq += 1;
        tab.loading = true;
        tab.error_message = None;
        let seq = tab.scan_seq;
        let path = tab.current_path.clone();
        let sort = tab.sort;
        if tab_id == active_id {
            self.watcher.watch(&path);
        }
        self.worker.send(WorkerCommand::ScanDir {
            tab_id,
            request_id: seq,
            path,
            sort,
            lang,
        });
    }

    fn select_single(&mut self, ctx: &egui::Context, idx: usize) {
        let tab = self.pane_mut();
        tab.selected_indices.clear();
        tab.selected_indices.insert(idx);
        tab.primary_idx = Some(idx);
        self.refresh_preview_for_primary(ctx);
    }

    fn select_toggle(&mut self, ctx: &egui::Context, idx: usize) {
        let tab = self.pane_mut();
        if tab.selected_indices.contains(&idx) {
            tab.selected_indices.remove(&idx);
            if tab.primary_idx == Some(idx) {
                tab.primary_idx = tab.selected_indices.iter().next().copied();
            }
        } else {
            tab.selected_indices.insert(idx);
            tab.primary_idx = Some(idx);
        }
        self.refresh_preview_for_primary(ctx);
    }

    fn select_range(&mut self, ctx: &egui::Context, target_idx: usize) {
        let tab = self.pane_mut();
        let anchor = tab.primary_idx.unwrap_or(target_idx);
        let pos_a = tab.visible_indices.iter().position(|&v| v == anchor);
        let pos_b = tab.visible_indices.iter().position(|&v| v == target_idx);
        if let (Some(a), Some(b)) = (pos_a, pos_b) {
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            tab.selected_indices.clear();
            for &v in &tab.visible_indices[lo..=hi] {
                tab.selected_indices.insert(v);
            }
            tab.primary_idx = Some(target_idx);
        } else {
            tab.selected_indices.clear();
            tab.selected_indices.insert(target_idx);
            tab.primary_idx = Some(target_idx);
        }
        self.refresh_preview_for_primary(ctx);
    }

    fn refresh_preview_for_primary(&mut self, ctx: &egui::Context) {
        let entry = self
            .pane()
            .primary_idx
            .and_then(|i| self.pane().entries.get(i))
            .cloned();
        let Some(entry) = entry else {
            self.preview_for_path = None;
            self.preview_content = PreviewContent::None;
            return;
        };
        if !self.config.show_preview && !matches!(self.modal, Some(ModalDialog::QuickLook)) {
            return;
        }
        if self.preview_for_path.as_ref() == Some(&entry.path) {
            return;
        }
        self.preview_for_path = Some(entry.path.clone());
        self.preview_content = PreviewContent::None;
        let is_csv = entry
            .path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
        let is_zip = entry
            .path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
        if entry.kind.is_text_previewable()
            || entry.kind.is_image_previewable()
            || is_csv
            || is_zip
        {
            self.preview_seq += 1;
            self.worker.send(WorkerCommand::LoadPreview {
                request_id: self.preview_seq,
                path: entry.path,
                kind: entry.kind,
            });
        }
        ctx.request_repaint();
    }

    fn open_item(&mut self, path: PathBuf, is_dir: bool) {
        if is_dir {
            self.navigate_to(path, true);
        } else if let Err(e) = opener::open(&path) {
            self.set_toast(format!("{e}"));
        }
    }

    fn open_in_terminal(&mut self, path: &Path) {
        #[cfg(target_os = "windows")]
        {
            let res = std::process::Command::new("wt")
                .args(["-d", &path.to_string_lossy()])
                .spawn()
                .or_else(|_| {
                    std::process::Command::new("cmd")
                        .args(["/C", "start", "cmd", "/K", "cd", "/d", &path.to_string_lossy()])
                        .spawn()
                });
            if let Err(e) = res {
                self.set_toast(format!("{e}"));
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = opener::open(path);
        }
    }

    fn reveal_in_os_explorer(&mut self, path: &Path) {
        #[cfg(target_os = "windows")]
        {
            let arg = format!("/select,{}", path.display());
            if let Err(e) = std::process::Command::new("explorer").arg(arg).spawn() {
                self.set_toast(format!("{e}"));
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let target = path.parent().unwrap_or(path);
            if let Err(e) = opener::open(target) {
                self.set_toast(format!("{e}"));
            }
        }
    }

    fn toggle_language(&mut self) {
        self.lang = self.lang.toggle();
        self.config.lang_override = Some(match self.lang {
            Lang::En => "en".to_owned(),
            Lang::Id => "id".to_owned(),
        });
        self.config.save();
        self.sidebar_data = SidebarData::detect(detect_onedrive_dir(), self.lang);
        for tab in &mut self.tabs {
            reformat_entries(&mut tab.entries, self.lang);
        }
        if let Some(sp) = self.split_pane.as_mut() {
            reformat_entries(&mut sp.entries, self.lang);
        }
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.config.dark_mode = !self.config.dark_mode;
        self.config.save();
        self.theme = AppTheme::from_mode(self.config.resolved_theme(), self.config.accent);
        self.theme.apply(ctx);
    }

    fn cycle_accent(&mut self, ctx: &egui::Context) {
        self.config.accent = self.config.accent.next();
        self.config.save();
        self.theme = AppTheme::from_mode(self.config.resolved_theme(), self.config.accent);
        self.theme.apply(ctx);
    }

    fn toggle_density(&mut self) {
        self.config.compact_density = !self.config.compact_density;
        self.config.save();
    }

    fn toggle_hidden_files(&mut self) {
        self.config.show_hidden = !self.config.show_hidden;
        self.config.save();
        let show_hidden = self.config.show_hidden;
        for tab in &mut self.tabs {
            tab.rebuild_filter(show_hidden);
        }
        if let Some(sp) = self.split_pane.as_mut() {
            sp.rebuild_filter(show_hidden);
        }
    }

    fn cycle_view_mode(&mut self) {
        self.config.view_mode = match self.config.view_mode {
            ViewMode::List => ViewMode::Grid,
            ViewMode::Grid => {
                self.trigger_folder_sizes();
                ViewMode::Treemap
            }
            ViewMode::Treemap => ViewMode::List,
        };
        self.config.save();
    }

    fn trigger_folder_sizes(&mut self) {
        let tab = self.pane();
        let folders: Vec<PathBuf> = tab
            .entries
            .iter()
            .filter(|e| e.is_dir)
            .map(|e| e.path.clone())
            .collect();
        if folders.is_empty() {
            return;
        }
        let id = tab.id;
        let seq = tab.scan_seq;
        let dir = tab.current_path.clone();
        self.set_toast(self.lang.working_label());
        self.worker.send(WorkerCommand::ComputeFolderSizes {
            tab_id: id,
            request_id: seq,
            dir,
            folders,
        });
    }

    fn open_smart_cleanup(&mut self) {
        let dir = self.pane().current_path.clone();
        let moves = plan_smart_cleanup(&dir, self.lang);
        self.modal = Some(ModalDialog::SmartCleanup { dir, moves });
    }

    fn open_duplicate_finder(&mut self) {
        let root = self.pane().current_path.clone();
        self.modal = Some(ModalDialog::Duplicates {
            groups: Vec::new(),
            scanning: true,
        });
        self.worker.send(WorkerCommand::FindDuplicates { root });
    }

    fn open_global_search(&mut self) {
        if self.global_index.is_empty() && !self.indexing_global {
            self.indexing_global = true;
            let roots = if let Some(h) = &self.home_dir {
                vec![h.clone()]
            } else {
                self.disks.iter().map(|d| d.mount_point.clone()).collect()
            };
            self.worker.send(WorkerCommand::BuildGlobalIndex { roots });
        }
        self.modal = Some(ModalDialog::GlobalSearch {
            query: String::new(),
            selected: 0,
        });
    }

    fn open_properties_for(&mut self, path: &Path) {
        match read_file_properties(path) {
            Ok(props) => self.modal = Some(ModalDialog::Properties(props)),
            Err(e) => self.set_toast(format!("{e}")),
        }
    }

    fn trigger_undo(&mut self) {
        let Some(act) = self.undo_stack.pop() else {
            self.set_toast(self.lang.nothing_to_undo());
            return;
        };
        let refresh_dir = self.pane().current_path.clone();
        match act {
            UndoAction::Rename { from, to } => {
                self.worker.send(WorkerCommand::Rename {
                    from: to,
                    to: from,
                    refresh_dir,
                });
            }
            UndoAction::BulkRename { pairs } => {
                let reversed = pairs.into_iter().map(|(a, b)| (b, a)).collect();
                self.worker.send(WorkerCommand::BulkRename {
                    pairs: reversed,
                    refresh_dir,
                });
            }
            UndoAction::Moves { moves } => {
                let reversed = moves.into_iter().map(|(a, b)| (b, a)).collect();
                self.worker.send(WorkerCommand::ExecuteMoves {
                    moves: reversed,
                    refresh_dir,
                });
            }
        }
    }

    fn selected_paths_in_active_pane(&self) -> Vec<PathBuf> {
        let tab = self.pane();
        tab.selected_indices
            .iter()
            .filter_map(|&i| tab.entries.get(i).map(|e| e.path.clone()))
            .collect()
    }

    fn poll_worker_and_watcher(&mut self, ctx: &egui::Context) {
        let show_hidden = self.config.show_hidden;
        while let Some(evt) = self.worker.try_recv() {
            match evt {
                WorkerEvent::DirScanned {
                    tab_id,
                    request_id,
                    path,
                    result,
                } => {
                    let Some(tab) = self.find_tab_by_id_mut(tab_id) else {
                        continue;
                    };
                    if request_id != tab.scan_seq || path != tab.current_path {
                        continue;
                    }
                    tab.loading = false;
                    match result {
                        Ok(entries) => {
                            let prev_sel_paths: Vec<PathBuf> = tab
                                .selected_indices
                                .iter()
                                .filter_map(|&i| tab.entries.get(i).map(|e| e.path.clone()))
                                .collect();
                            tab.entries = entries;
                            tab.error_message = None;
                            tab.rebuild_filter(show_hidden);
                            tab.selected_indices.clear();
                            for p in prev_sel_paths {
                                if let Some(idx) = tab.entries.iter().position(|e| e.path == p) {
                                    tab.selected_indices.insert(idx);
                                }
                            }
                            tab.primary_idx = tab.selected_indices.iter().next().copied();

                            // Automatically compute folder sizes in background for all folders
                            let folders: Vec<PathBuf> = tab
                                .entries
                                .iter()
                                .filter(|e| e.is_dir)
                                .map(|e| e.path.clone())
                                .collect();
                            if !folders.is_empty() {
                                let seq = tab.scan_seq;
                                let dir = tab.current_path.clone();
                                self.worker.send(WorkerCommand::ComputeFolderSizes {
                                    tab_id,
                                    request_id: seq,
                                    dir,
                                    folders,
                                });
                            }
                        }
                        Err(err) => {
                            tab.entries.clear();
                            tab.visible_indices.clear();
                            tab.error_message = Some(err);
                        }
                    }
                }
                WorkerEvent::DeepSearchDone {
                    tab_id,
                    request_id,
                    root,
                    mut entries,
                } => {
                    let lang = self.lang;
                    let Some(tab) = self.find_tab_by_id_mut(tab_id) else {
                        continue;
                    };
                    if request_id != tab.scan_seq || root != tab.current_path {
                        continue;
                    }
                    tab.loading = false;
                    sort_entries(&mut entries, tab.sort);
                    let count = entries.len();
                    tab.entries = entries;
                    tab.rebuild_filter(show_hidden);
                    self.set_toast(lang.deep_search_done(count));
                }
                WorkerEvent::FolderSizesComputed {
                    tab_id,
                    request_id,
                    dir,
                    sizes,
                } => {
                    let lang = self.lang;
                    let Some(tab) = self.find_tab_by_id_mut(tab_id) else {
                        continue;
                    };
                    if request_id != tab.scan_seq || dir != tab.current_path {
                        continue;
                    }
                    for (folder_path, bytes) in sizes {
                        if let Some(entry) = tab.entries.iter_mut().find(|e| e.path == folder_path)
                        {
                            entry.size_bytes = bytes;
                            entry.size_label = format_size(bytes, lang);
                        }
                    }
                    if tab.sort.column == crate::fs_ops::SortColumn::Size {
                        sort_entries(&mut tab.entries, tab.sort);
                        tab.rebuild_filter(show_hidden);
                    }
                }
                WorkerEvent::DuplicatesFound { groups } => {
                    if let Some(ModalDialog::Duplicates {
                        groups: g,
                        scanning,
                    }) = &mut self.modal
                    {
                        *g = groups;
                        *scanning = false;
                    }
                }
                WorkerEvent::GlobalIndexBuilt { items } => {
                    self.indexing_global = false;
                    self.global_index = items;
                }
                WorkerEvent::PreviewLoaded {
                    request_id,
                    path,
                    payload,
                } => {
                    if request_id != self.preview_seq
                        || self.preview_for_path.as_ref() != Some(&path)
                    {
                        continue;
                    }
                    self.preview_content = match payload {
                        PreviewPayload::Text(t) => PreviewContent::Text(t),
                        PreviewPayload::CsvTable(rows) => PreviewContent::CsvTable(rows),
                        PreviewPayload::ZipList(items) => PreviewContent::ZipList(items),
                        PreviewPayload::Image {
                            width,
                            height,
                            orig_width,
                            orig_height,
                            rgba,
                        } => {
                            let img =
                                egui::ColorImage::from_rgba_unmultiplied([width, height], &rgba);
                            let texture = ctx.load_texture(
                                format!("preview_{request_id}"),
                                img,
                                egui::TextureOptions::LINEAR,
                            );
                            PreviewContent::Image {
                                texture,
                                orig_width,
                                orig_height,
                            }
                        }
                        PreviewPayload::None => PreviewContent::None,
                    };
                }
                WorkerEvent::Sha256Computed { result } => match result {
                    Ok(hash) => {
                        ctx.copy_text(hash.clone());
                        let short: String = hash.chars().take(16).collect();
                        self.set_toast(format!("SHA-256 copied: {short}..."));
                    }
                    Err(e) => self.set_toast(e),
                },
                WorkerEvent::OpCompleted {
                    message,
                    error,
                    refresh_dir,
                } => {
                    let text = error.unwrap_or(message);
                    self.set_toast(text);
                    self.disks = list_disks();
                    let mut ids_to_refresh: Vec<u64> = self
                        .tabs
                        .iter()
                        .filter(|t| t.current_path == refresh_dir)
                        .map(|t| t.id)
                        .collect();
                    if let Some(sp) = &self.split_pane
                        && sp.current_path == refresh_dir
                    {
                        ids_to_refresh.push(sp.id);
                    }
                    for id in ids_to_refresh {
                        self.request_scan_by_id(id);
                    }
                }
            }
        }

        if self.watcher.poll_should_refresh() && !self.pane().loading {
            let id = self.pane().id;
            self.request_scan_by_id(id);
        }
    }

    fn handle_drag_and_drop(&mut self, ctx: &egui::Context) {
        let hovered = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovered {
            let painter = ctx.layer_painter(LayerId::new(
                Order::Foreground,
                Id::unique("drop_files_overlay"),
            ));
            let rect = ctx.content_rect();
            painter.rect_filled(rect, 0.0, Color32::from_black_alpha(150));
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                self.lang.drop_files_overlay(),
                egui::FontId::proportional(18.0),
                Color32::WHITE,
            );
        }

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.worker.send(WorkerCommand::Paste {
                sources: dropped,
                target_dir: self.pane().current_path.clone(),
                is_move: false,
            });
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let wants_kb = ctx.egui_wants_keyboard_input();

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::K)) {
            self.modal = Some(ModalDialog::CommandPalette {
                query: String::new(),
                selected: 0,
            });
            return;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::F)) {
            self.open_global_search();
            return;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::T)) {
            let path = self.default_home_path();
            self.open_new_tab(path);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::W)) {
            self.close_tab(self.active_tab);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::F)) {
            self.focus_search = true;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::D)) {
            self.toggle_theme(ctx);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::H)) {
            self.toggle_hidden_files();
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::S)) {
            self.toggle_split_view();
        }
        if ctx.input(|i| {
            (i.modifiers.ctrl && i.key_pressed(egui::Key::R)) || i.key_pressed(egui::Key::F5)
        }) {
            let id = self.pane().id;
            self.request_scan_by_id(id);
        }
        if ctx.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft)) {
            self.go_back();
        }
        if ctx.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::ArrowRight)) {
            self.go_forward();
        }

        if wants_kb || self.modal.is_some() {
            return;
        }

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::A)) {
            let all: Vec<usize> = self.pane().visible_indices.clone();
            let tab = self.pane_mut();
            tab.selected_indices = all.into_iter().collect();
            tab.primary_idx = tab.selected_indices.iter().next().copied();
            self.refresh_preview_for_primary(ctx);
            return;
        }

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z)) {
            self.trigger_undo();
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Space)) && self.pane().primary_idx.is_some() {
            self.modal = Some(ModalDialog::QuickLook);
            self.refresh_preview_for_primary(ctx);
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Backspace)) {
            self.go_up();
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) && !self.pane().visible_indices.is_empty()
        {
            let next_pos = match self
                .pane()
                .primary_idx
                .and_then(|sel| self.pane().visible_indices.iter().position(|&v| v == sel))
            {
                Some(pos) => (pos + 1).min(self.pane().visible_indices.len() - 1),
                None => 0,
            };
            let next_idx = self.pane().visible_indices[next_pos];
            self.select_single(ctx, next_idx);
        }

        if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) && !self.pane().visible_indices.is_empty()
        {
            let prev_pos = match self
                .pane()
                .primary_idx
                .and_then(|sel| self.pane().visible_indices.iter().position(|&v| v == sel))
            {
                Some(pos) => pos.saturating_sub(1),
                None => 0,
            };
            let prev_idx = self.pane().visible_indices[prev_pos];
            self.select_single(ctx, prev_idx);
        }

        if ctx.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::Enter))
            && let Some(entry) = self
                .pane()
                .primary_idx
                .and_then(|i| self.pane().entries.get(i))
                .cloned()
        {
            self.open_properties_for(&entry.path);
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Enter))
            && let Some(entry) = self
                .pane()
                .primary_idx
                .and_then(|i| self.pane().entries.get(i))
                .cloned()
        {
            self.open_item(entry.path, entry.is_dir);
        }

        if ctx.input(|i| i.key_pressed(egui::Key::F2)) {
            let paths = self.selected_paths_in_active_pane();
            if paths.len() > 1 {
                self.modal = Some(ModalDialog::BulkRename {
                    targets: paths,
                    find: String::new(),
                    replace: String::new(),
                    prefix: String::new(),
                    suffix: String::new(),
                    use_counter: false,
                });
            } else if let Some(entry) = self
                .pane()
                .primary_idx
                .and_then(|i| self.pane().entries.get(i))
                .cloned()
            {
                self.modal = Some(ModalDialog::Rename {
                    target: entry.path,
                    new_name: entry.name,
                });
            }
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            let paths = self.selected_paths_in_active_pane();
            if !paths.is_empty() {
                self.worker.send(WorkerCommand::DeleteToTrash {
                    paths,
                    refresh_dir: self.pane().current_path.clone(),
                });
            }
        }

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::C)) {
            let paths = self.selected_paths_in_active_pane();
            if !paths.is_empty() {
                let label = if paths.len() == 1 {
                    paths[0]
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default()
                        .to_owned()
                } else {
                    format!("{} items", paths.len())
                };
                self.set_toast(self.lang.copied_toast(&label));
                self.clipboard = Some(ClipboardState {
                    paths,
                    is_move: false,
                });
            }
        }

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::X)) {
            let paths = self.selected_paths_in_active_pane();
            if !paths.is_empty() {
                let label = if paths.len() == 1 {
                    paths[0]
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default()
                        .to_owned()
                } else {
                    format!("{} items", paths.len())
                };
                self.set_toast(self.lang.cut_toast(&label));
                self.clipboard = Some(ClipboardState {
                    paths,
                    is_move: true,
                });
            }
        }

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::V))
            && let Some(cb) = self.clipboard.clone()
        {
            self.worker.send(WorkerCommand::Paste {
                sources: cb.paths,
                target_dir: self.pane().current_path.clone(),
                is_move: cb.is_move,
            });
            if cb.is_move {
                self.clipboard = None;
            }
        }

        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::N)) {
            self.modal = Some(ModalDialog::NewFolder {
                name: self.lang.default_new_folder().to_owned(),
            });
        }
    }

    fn show_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.modal.take() else {
            return;
        };
        let mut keep_open = true;

        match &mut modal {
            ModalDialog::QuickLook => {
                let entry = self
                    .pane()
                    .primary_idx
                    .and_then(|i| self.pane().entries.get(i))
                    .cloned();
                let title = entry
                    .as_ref()
                    .map(|e| e.name.as_str())
                    .unwrap_or("Quick Look");
                egui::Window::new(title)
                    .collapsible(false)
                    .resizable(true)
                    .default_size([560.0, 440.0])
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        match &self.preview_content {
                            PreviewContent::Image { texture, .. } => {
                                ui.centered_and_justified(|ui| {
                                    let max = ui.available_size() - Vec2::new(16.0, 44.0);
                                    let ts = texture.resolution_vec2();
                                    let scale = (max.x / ts.x).min(max.y / ts.y).min(1.0);
                                    ui.image((texture.id(), ts * scale));
                                });
                            }
                            PreviewContent::Text(snippet) => {
                                egui::ScrollArea::vertical()
                                    .max_height(360.0)
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(snippet)
                                                .monospace()
                                                .size(12.0)
                                                .color(self.theme.text_primary),
                                        );
                                    });
                            }
                            PreviewContent::ZipList(items) => {
                                egui::ScrollArea::vertical()
                                    .max_height(360.0)
                                    .show(ui, |ui| {
                                        for item in items {
                                            ui.monospace(item);
                                        }
                                    });
                            }
                            PreviewContent::CsvTable(rows) => {
                                egui::ScrollArea::both()
                                    .max_height(360.0)
                                    .show(ui, |ui| {
                                        egui::Grid::new("ql_csv").striped(true).show(ui, |ui| {
                                            for r in rows {
                                                for c in r {
                                                    ui.label(c);
                                                }
                                                ui.end_row();
                                            }
                                        });
                                    });
                            }
                            PreviewContent::None => {
                                if let Some(e) = &entry {
                                    ui.label(format!(
                                        "{} · {}",
                                        e.kind.label(self.lang),
                                        e.size_label
                                    ));
                                }
                            }
                        }
                        ui.add_space(8.0);
                        if ui.button(self.lang.close_label()).clicked()
                            || ui.input(|i| {
                                i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Space)
                            })
                        {
                            keep_open = false;
                        }
                    });
            }
            ModalDialog::CommandPalette { query, selected } => {
                egui::Window::new("Command Palette (Ctrl+K)")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_TOP, [0.0, 80.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(400.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(query)
                                .desired_width(ui.available_width())
                                .hint_text(self.lang.command_palette_hint()),
                        );
                        if !resp.has_focus() {
                            resp.request_focus();
                        }
                        ui.add_space(6.0);
                        let q = query.trim().to_lowercase();
                        let all_commands = [
                            ("toggle_theme", format!("Toggle {} / {}", self.lang.dark_mode(), self.lang.light_mode())),
                            ("cycle_accent", format!("Accent: {}", self.config.accent.name())),
                            ("toggle_density", format!("Density: {}", self.lang.density_label(self.config.compact_density))),
                            ("toggle_split", format!("{} (Ctrl+Shift+S)", self.lang.split_view())),
                            ("cycle_view", format!("View: {:?} (List/Grid/Treemap)", self.config.view_mode)),
                            ("toggle_hidden", format!("{} (Ctrl+H)", self.lang.hidden_label())),
                            ("smart_cleanup", self.lang.smart_cleanup().to_owned()),
                            ("find_dupes", self.lang.find_duplicates().to_owned()),
                            ("global_search", format!("{} (Ctrl+Shift+F)", self.lang.global_search())),
                            ("folder_sizes", self.lang.disk_usage().to_owned()),
                            ("new_tab", format!("{} (Ctrl+T)", self.lang.new_tab_tip())),
                            ("new_folder", format!("{} (Ctrl+Shift+N)", self.lang.new_folder_ctx())),
                            ("open_terminal", self.lang.open_in_terminal().to_owned()),
                            ("toggle_lang", format!("Switch Language ({})", self.lang.code())),
                            ("go_home", "Go to Home".to_owned()),
                        ];
                        let filtered: Vec<(&'static str, String)> = all_commands
                            .into_iter()
                            .filter(|(_, lbl)| q.is_empty() || lbl.to_lowercase().contains(&q))
                            .collect();

                        if !filtered.is_empty() {
                            if *selected >= filtered.len() {
                                *selected = filtered.len() - 1;
                            }
                            if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                                *selected = (*selected + 1) % filtered.len();
                            }
                            if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                                *selected = selected.checked_sub(1).unwrap_or(filtered.len() - 1);
                            }
                        } else {
                            *selected = 0;
                        }

                        let mut triggered: Option<&'static str> = None;
                        for (idx, (id, label)) in filtered.iter().enumerate() {
                            if ui.selectable_label(idx == *selected, label).clicked() {
                                triggered = Some(*id);
                            }
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Enter))
                            && let Some((id, _)) = filtered.get(*selected)
                        {
                            triggered = Some(*id);
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            keep_open = false;
                        }
                        if let Some(cmd) = triggered {
                            keep_open = false;
                            match cmd {
                                "toggle_theme" => self.toggle_theme(ctx),
                                "cycle_accent" => self.cycle_accent(ctx),
                                "toggle_density" => self.toggle_density(),
                                "toggle_split" => self.toggle_split_view(),
                                "cycle_view" => self.cycle_view_mode(),
                                "toggle_hidden" => self.toggle_hidden_files(),
                                "smart_cleanup" => {
                                    self.open_smart_cleanup();
                                    return;
                                }
                                "find_dupes" => {
                                    self.open_duplicate_finder();
                                    return;
                                }
                                "global_search" => {
                                    self.open_global_search();
                                    return;
                                }
                                "folder_sizes" => self.trigger_folder_sizes(),
                                "new_tab" => {
                                    let p = self.default_home_path();
                                    self.open_new_tab(p);
                                }
                                "new_folder" => {
                                    self.modal = Some(ModalDialog::NewFolder {
                                        name: self.lang.default_new_folder().to_owned(),
                                    });
                                    return;
                                }
                                "open_terminal" => {
                                    let p = self.pane().current_path.clone();
                                    self.open_in_terminal(&p);
                                }
                                "toggle_lang" => self.toggle_language(),
                                "go_home" => {
                                    let p = self.default_home_path();
                                    self.navigate_to(p, true);
                                }
                                _ => {}
                            }
                        }
                    });
            }
            ModalDialog::SmartCleanup { dir, moves } => {
                egui::Window::new(self.lang.smart_cleanup())
                    .collapsible(false)
                    .resizable(true)
                    .default_size([460.0, 340.0])
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.label(format!("{} ({} files)", dir.display(), moves.len()));
                        ui.separator();
                        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                            for (from, to) in moves.iter().take(60) {
                                let f_name = from.file_name().unwrap_or_default().to_string_lossy();
                                let t_bucket = to
                                    .parent()
                                    .and_then(|p| p.file_name())
                                    .unwrap_or_default()
                                    .to_string_lossy();
                                ui.label(format!("{f_name}  →  {t_bucket}/{f_name}"));
                            }
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let btn = egui::Button::new(
                                RichText::new(self.lang.apply_label()).color(Color32::WHITE),
                            )
                            .fill(self.theme.accent)
                            .stroke(Stroke::NONE);
                            if !moves.is_empty() && ui.add(btn).clicked() {
                                self.undo_stack.push(UndoAction::Moves {
                                    moves: moves.clone(),
                                });
                                self.worker.send(WorkerCommand::ExecuteMoves {
                                    moves: moves.clone(),
                                    refresh_dir: dir.clone(),
                                });
                                keep_open = false;
                            }
                            if ui.button(self.lang.cancel()).clicked()
                                || ui.input(|i| i.key_pressed(egui::Key::Escape))
                            {
                                keep_open = false;
                            }
                        });
                    });
            }
            ModalDialog::Duplicates { groups, scanning } => {
                egui::Window::new(self.lang.find_duplicates())
                    .collapsible(false)
                    .resizable(true)
                    .default_size([520.0, 380.0])
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        if *scanning {
                            ui.spinner();
                            ui.label(self.lang.working_label());
                        } else if groups.is_empty() {
                            ui.label("No duplicates found.");
                        } else {
                            let mut to_trash = None;
                            egui::ScrollArea::vertical().max_height(290.0).show(ui, |ui| {
                                for grp in groups.iter().take(40) {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} ({} copies)",
                                            format_size(grp.size_bytes, self.lang),
                                            grp.paths.len()
                                        ))
                                        .strong(),
                                    );
                                    for p in &grp.paths {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(p.to_string_lossy().as_ref())
                                                    .size(11.5)
                                                    .color(self.theme.text_secondary),
                                            );
                                            if ui.small_button("Trash").clicked() {
                                                to_trash = Some(p.clone());
                                            }
                                        });
                                    }
                                    ui.separator();
                                }
                            });
                            if let Some(p) = to_trash {
                                self.worker.send(WorkerCommand::DeleteToTrash {
                                    paths: vec![p],
                                    refresh_dir: self.pane().current_path.clone(),
                                });
                                keep_open = false;
                            }
                        }
                        if ui.button(self.lang.close_label()).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Escape))
                        {
                            keep_open = false;
                        }
                    });
            }
            ModalDialog::GlobalSearch { query, selected } => {
                egui::Window::new(format!("{} (Ctrl+Shift+F)", self.lang.global_search()))
                    .collapsible(false)
                    .resizable(true)
                    .default_size([540.0, 400.0])
                    .anchor(Align2::CENTER_TOP, [0.0, 70.0])
                    .show(ctx, |ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(query)
                                .desired_width(ui.available_width())
                                .hint_text("Type filename..."),
                        );
                        if !resp.has_focus() {
                            resp.request_focus();
                        }
                        if self.indexing_global {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label("Indexing drives...");
                            });
                        } else {
                            ui.label(
                                RichText::new(format!("Indexed: {} items", self.global_index.len()))
                                    .size(11.0)
                                    .color(self.theme.text_muted),
                            );
                        }
                        ui.separator();
                        let q = query.trim().to_lowercase();
                        let mut results: Vec<(i32, &IndexedItem)> = if q.is_empty() {
                            Vec::new()
                        } else {
                            let mut matches: Vec<(i32, &IndexedItem)> = self
                                .global_index
                                .iter()
                                .filter_map(|item| {
                                    fuzzy_score(&item.name_lower, &q).map(|s| (s, item))
                                })
                                .collect();
                            matches.sort_by(|a, b| b.0.cmp(&a.0));
                            matches.truncate(80);
                            matches
                        };

                        if !results.is_empty() {
                            if *selected >= results.len() {
                                *selected = results.len() - 1;
                            }
                            if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                                *selected = (*selected + 1) % results.len();
                            }
                            if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                                *selected = selected.checked_sub(1).unwrap_or(results.len() - 1);
                            }
                        } else {
                            *selected = 0;
                        }

                        let mut jump_to = None;
                        egui::ScrollArea::vertical().max_height(290.0).show(ui, |ui| {
                            for (idx, (_, item)) in results.drain(..).enumerate() {
                                let row_resp = ui.selectable_label(
                                    idx == *selected,
                                    format!("{}  —  {}", item.name, item.path.display()),
                                );
                                if row_resp.clicked() {
                                    jump_to = Some((item.path.clone(), item.is_dir));
                                }
                            }
                        });
                        if jump_to.is_none()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            && !q.is_empty()
                        {
                            let mut matches: Vec<(i32, &IndexedItem)> = self
                                .global_index
                                .iter()
                                .filter_map(|item| {
                                    fuzzy_score(&item.name_lower, &q).map(|s| (s, item))
                                })
                                .collect();
                            matches.sort_by(|a, b| b.0.cmp(&a.0));
                            if let Some((_, item)) = matches.get(*selected) {
                                jump_to = Some((item.path.clone(), item.is_dir));
                            }
                        }
                        if let Some((path, is_dir)) = jump_to {
                            keep_open = false;
                            if is_dir {
                                self.navigate_to(path, true);
                            } else if let Some(parent) = path.parent() {
                                self.navigate_to(parent.to_path_buf(), true);
                            }
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            keep_open = false;
                        }
                    });
            }
            ModalDialog::BulkRename {
                targets,
                find,
                replace,
                prefix,
                suffix,
                use_counter,
            } => {
                egui::Window::new(self.lang.bulk_rename_title())
                    .collapsible(false)
                    .resizable(true)
                    .default_size([460.0, 360.0])
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Find:");
                            ui.text_edit_singleline(find);
                            ui.label("Replace:");
                            ui.text_edit_singleline(replace);
                        });
                        ui.horizontal(|ui| {
                            ui.label("Prefix:");
                            ui.text_edit_singleline(prefix);
                            ui.label("Suffix:");
                            ui.text_edit_singleline(suffix);
                            ui.checkbox(use_counter, "001..");
                        });
                        ui.separator();

                        let pairs: Vec<(PathBuf, PathBuf)> = targets
                            .iter()
                            .enumerate()
                            .filter_map(|(idx, p)| {
                                let parent = p.parent()?;
                                let stem = p.file_stem()?.to_str()?;
                                let ext = p.extension().and_then(|e| e.to_str());
                                let replaced = if find.is_empty() {
                                    stem.to_owned()
                                } else {
                                    stem.replace(find.as_str(), replace.as_str())
                                };
                                let counter = if *use_counter {
                                    format!("_{:03}", idx + 1)
                                } else {
                                    String::new()
                                };
                                let new_name = match ext {
                                    Some(e) => format!("{prefix}{replaced}{suffix}{counter}.{e}"),
                                    None => format!("{prefix}{replaced}{suffix}{counter}"),
                                };
                                Some((p.clone(), parent.join(new_name)))
                            })
                            .collect();

                        egui::ScrollArea::vertical().max_height(170.0).show(ui, |ui| {
                            for (from, to) in pairs.iter().take(40) {
                                let a = from.file_name().unwrap_or_default().to_string_lossy();
                                let b = to.file_name().unwrap_or_default().to_string_lossy();
                                ui.label(format!("{a}  →  {b}"));
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let save_btn = egui::Button::new(
                                RichText::new(self.lang.save()).color(Color32::WHITE),
                            )
                            .fill(self.theme.accent)
                            .stroke(Stroke::NONE);
                            if ui.add(save_btn).clicked() {
                                if !pairs.is_empty() {
                                    self.undo_stack.push(UndoAction::BulkRename {
                                        pairs: pairs.clone(),
                                    });
                                    self.worker.send(WorkerCommand::BulkRename {
                                        pairs,
                                        refresh_dir: self.pane().current_path.clone(),
                                    });
                                }
                                keep_open = false;
                            }
                            if ui.button(self.lang.cancel()).clicked()
                                || ui.input(|i| i.key_pressed(egui::Key::Escape))
                            {
                                keep_open = false;
                            }
                        });
                    });
            }
            ModalDialog::Properties(props) => {
                let title = props
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Properties")
                    .to_owned();
                egui::Window::new(title)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(340.0);
                        ui.label(
                            RichText::new(props.path.to_string_lossy().as_ref())
                                .size(11.5)
                                .color(self.theme.text_secondary),
                        );
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label(self.lang.col_size());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(format!(
                                    "{} ({} B)",
                                    format_size(props.size_bytes, self.lang),
                                    props.size_bytes
                                ));
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label(self.lang.created_label());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(format_modified(props.created, self.lang));
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label(self.lang.col_modified());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(format_modified(props.modified, self.lang));
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label(self.lang.accessed_label());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(format_modified(props.accessed, self.lang));
                            });
                        });
                        if !props.is_dir {
                            let mut ro = props.readonly;
                            if ui.checkbox(&mut ro, self.lang.readonly_label()).changed()
                                && set_file_readonly(&props.path, ro).is_ok()
                            {
                                props.readonly = ro;
                            }
                        }
                        ui.add_space(10.0);
                        if ui.button(self.lang.close_label()).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Escape))
                        {
                            keep_open = false;
                        }
                    });
            }
            ModalDialog::Rename { .. } | ModalDialog::NewFolder { .. } => {
                let title = match &modal {
                    ModalDialog::Rename { .. } => self.lang.rename_title(),
                    _ => self.lang.new_folder_title(),
                };
                egui::Window::new(title)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(300.0);
                        let text = match &mut modal {
                            ModalDialog::Rename { new_name, .. } => new_name,
                            ModalDialog::NewFolder { name } => name,
                            _ => unreachable!(),
                        };
                        let resp = ui.add(
                            egui::TextEdit::singleline(text).desired_width(ui.available_width()),
                        );
                        if !resp.has_focus() {
                            resp.request_focus();
                        }
                        let is_valid = !text.trim().is_empty();
                        ui.add_space(10.0);
                        let submit_enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let cancel_esc = ui.input(|i| i.key_pressed(egui::Key::Escape));

                        ui.horizontal(|ui| {
                            let save_btn = egui::Button::new(
                                RichText::new(self.lang.save()).color(Color32::WHITE),
                            )
                            .fill(self.theme.accent)
                            .stroke(Stroke::NONE);

                            if (ui.add(save_btn).clicked() || submit_enter) && is_valid {
                                let refresh_dir = self.pane().current_path.clone();
                                match &modal {
                                    ModalDialog::Rename { target, new_name } => {
                                        if let Some(parent) = target.parent() {
                                            let to = parent.join(new_name.trim());
                                            self.undo_stack.push(UndoAction::Rename {
                                                from: target.clone(),
                                                to: to.clone(),
                                            });
                                            self.worker.send(WorkerCommand::Rename {
                                                from: target.clone(),
                                                to,
                                                refresh_dir,
                                            });
                                        }
                                    }
                                    ModalDialog::NewFolder { name } => {
                                        self.worker.send(WorkerCommand::CreateFolder {
                                            parent: refresh_dir,
                                            name: name.trim().to_owned(),
                                        });
                                    }
                                    _ => {}
                                }
                                keep_open = false;
                            }
                            if ui.button(self.lang.cancel()).clicked() || cancel_esc {
                                keep_open = false;
                            }
                        });
                    });
            }
        }

        if keep_open && self.modal.is_none() {
            self.modal = Some(modal);
        }
    }

    fn handle_file_view_action(
        &mut self,
        ctx: &egui::Context,
        act: FileViewAction,
        pane_kind: ActivePane,
    ) {
        self.active_pane = pane_kind;
        match act {
            FileViewAction::SelectSingle(idx) => self.select_single(ctx, idx),
            FileViewAction::SelectToggle(idx) => self.select_toggle(ctx, idx),
            FileViewAction::SelectRange(idx) => self.select_range(ctx, idx),
            FileViewAction::QuickLook(idx) => {
                self.select_single(ctx, idx);
                self.modal = Some(ModalDialog::QuickLook);
                self.refresh_preview_for_primary(ctx);
            }
            FileViewAction::Open(p, is_dir) => self.open_item(p, is_dir),
            FileViewAction::OpenInNewTab(p) => self.open_new_tab(p),
            FileViewAction::ChangeSort(col) => {
                let show_hidden = self.config.show_hidden;
                let tab = self.pane_mut();
                if tab.sort.column == col {
                    tab.sort.ascending = !tab.sort.ascending;
                } else {
                    tab.sort = SortState {
                        column: col,
                        ascending: true,
                    };
                }
                sort_entries(&mut tab.entries, tab.sort);
                tab.rebuild_filter(show_hidden);
            }
            FileViewAction::ContextCopy(paths) => {
                self.set_toast(self.lang.copied_toast(&format!("{} item", paths.len())));
                self.clipboard = Some(ClipboardState {
                    paths,
                    is_move: false,
                });
            }
            FileViewAction::ContextCut(paths) => {
                self.set_toast(self.lang.cut_toast(&format!("{} item", paths.len())));
                self.clipboard = Some(ClipboardState {
                    paths,
                    is_move: true,
                });
            }
            FileViewAction::ContextPaste => {
                if let Some(cb) = self.clipboard.clone() {
                    self.worker.send(WorkerCommand::Paste {
                        sources: cb.paths,
                        target_dir: self.pane().current_path.clone(),
                        is_move: cb.is_move,
                    });
                    if cb.is_move {
                        self.clipboard = None;
                    }
                }
            }
            FileViewAction::ContextRename(p, name) => {
                self.modal = Some(ModalDialog::Rename {
                    target: p,
                    new_name: name,
                });
            }
            FileViewAction::ContextBulkRename(targets) => {
                self.modal = Some(ModalDialog::BulkRename {
                    targets,
                    find: String::new(),
                    replace: String::new(),
                    prefix: String::new(),
                    suffix: String::new(),
                    use_counter: false,
                });
            }
            FileViewAction::ContextDelete(paths) => {
                self.worker.send(WorkerCommand::DeleteToTrash {
                    paths,
                    refresh_dir: self.pane().current_path.clone(),
                });
            }
            FileViewAction::ContextNewFolder => {
                self.modal = Some(ModalDialog::NewFolder {
                    name: self.lang.default_new_folder().to_owned(),
                });
            }
            FileViewAction::ContextCopyPath(p) => {
                ctx.copy_text(p.to_string_lossy().into_owned());
                self.set_toast(self.lang.path_copied_toast());
            }
            FileViewAction::ContextSetTag(paths, tag) => {
                for p in paths {
                    match &tag {
                        Some(k) => {
                            self.config.file_tags.insert(p, k.clone());
                        }
                        None => {
                            self.config.file_tags.remove(&p);
                        }
                    }
                }
                self.config.save();
            }
            FileViewAction::ContextProperties(p) => {
                self.open_properties_for(&p);
            }
            FileViewAction::ContextOpenTerminal(p) => {
                self.open_in_terminal(&p);
            }
            FileViewAction::ContextPinSidebar(p, pin) => {
                if pin {
                    if !self.config.custom_pins.contains(&p) {
                        self.config.custom_pins.push(p);
                    }
                } else {
                    self.config.custom_pins.retain(|x| x != &p);
                }
                self.config.save();
            }
            FileViewAction::ContextCompressZip(sources) => {
                let archive_name = if sources.len() == 1 {
                    let stem = sources[0]
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("archive");
                    format!("{stem}.zip")
                } else {
                    "archive.zip".to_owned()
                };
                self.worker.send(WorkerCommand::CompressZip {
                    sources,
                    target_dir: self.pane().current_path.clone(),
                    archive_name,
                });
            }
            FileViewAction::ContextExtractZip(archive) => {
                self.worker.send(WorkerCommand::ExtractZip {
                    archive,
                    target_dir: self.pane().current_path.clone(),
                });
            }
            FileViewAction::DropInto {
                sources,
                target_dir,
            } => {
                let is_copy = ctx.input(|i| i.modifiers.ctrl);
                self.execute_drop_into(sources, target_dir, is_copy);
            }
            FileViewAction::Refresh => {
                let id = self.pane().id;
                self.request_scan_by_id(id);
            }
        }
    }
}

impl eframe::App for ExplorerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_worker_and_watcher(&ctx);
        self.handle_shortcuts(&ctx);

        if let Some((_, ts)) = &self.status_toast {
            if ts.elapsed() >= Duration::from_secs(3) {
                self.status_toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(400));
            }
        }

        let show_hidden = self.config.show_hidden;
        if self.pane().search_query != self.pane().last_search_query {
            self.pane_mut().rebuild_filter(show_hidden);
        }

        // Integrated Borderless Tab Bar + Window Controls
        let tab_frame = Frame::new()
            .fill(self.theme.bg_tab_strip)
            .inner_margin(Margin {
                left: 10,
                right: 8,
                top: 6,
                bottom: 0,
            });
        egui::Panel::top("tabbar_panel")
            .frame(tab_frame)
            .exact_size(40.0)
            .show_separator_line(false)
            .show(ui, |ui| {
                let titles: Vec<(String, bool)> = self
                    .tabs
                    .iter()
                    .map(|t| tab_title_for_path(&t.current_path, self.home_dir.as_deref()))
                    .collect();
                let descriptors: Vec<TabDescriptor<'_>> = titles
                    .iter()
                    .enumerate()
                    .map(|(idx, (title, is_home))| TabDescriptor {
                        title,
                        is_home: *is_home,
                        active: idx == self.active_tab,
                    })
                    .collect();

                if let Some(act) = show_tabbar(ui, &self.theme, self.lang, &descriptors) {
                    match act {
                        TabBarAction::Select(idx) => self.switch_tab(idx),
                        TabBarAction::Close(idx) => self.close_tab(idx),
                        TabBarAction::NewTab => {
                            let home = self.default_home_path();
                            self.open_new_tab(home);
                        }
                    }
                }
            });

        // Navigation & Breadcrumb Topbar
        let top_frame = Frame::new()
            .fill(self.theme.bg_app)
            .inner_margin(Margin::symmetric(14, 10));
        egui::Panel::top("topbar_panel")
            .frame(top_frame)
            .exact_size(54.0)
            .show_separator_line(true)
            .show(ui, |ui| {
                let lang = self.lang;
                let mut focus_search = self.focus_search;
                let (act, pane_id, cur_path) = {
                    let tab = match self.active_pane {
                        ActivePane::Secondary if self.split_pane.is_some() => {
                            self.split_pane.as_mut().expect("checked")
                        }
                        _ => &mut self.tabs[self.active_tab],
                    };
                    let can_back = !tab.history_back.is_empty();
                    let can_forward = !tab.history_forward.is_empty();
                    let can_up = tab.current_path.parent().is_some();
                    let act = show_topbar(
                        ui,
                        &self.theme,
                        lang,
                        &tab.current_path,
                        can_back,
                        can_forward,
                        can_up,
                        tab.editing_path,
                        &mut tab.path_input,
                        &mut tab.search_query,
                        &mut focus_search,
                    );
                    (act, tab.id, tab.current_path.clone())
                };
                self.focus_search = focus_search;

                if let Some(act) = act {
                    match act {
                        TopbarAction::Back => self.go_back(),
                        TopbarAction::Forward => self.go_forward(),
                        TopbarAction::Up => self.go_up(),
                        TopbarAction::Navigate(p) => self.navigate_to(p, true),
                        TopbarAction::StartEditPath => {
                            let tab = self.pane_mut();
                            tab.path_input = tab.current_path.to_string_lossy().into_owned();
                            tab.editing_path = true;
                        }
                        TopbarAction::CommitEditPath(raw) => {
                            self.pane_mut().editing_path = false;
                            let target = PathBuf::from(raw.trim());
                            self.navigate_to(target, true);
                        }
                        TopbarAction::CancelEditPath => {
                            self.pane_mut().editing_path = false;
                        }
                        TopbarAction::DeepSearch(query) => {
                            let tab = self.pane_mut();
                            tab.scan_seq += 1;
                            tab.loading = true;
                            let seq = tab.scan_seq;
                            let trimmed = query.trim();
                            if let Some(needle) = trimmed
                                .strip_prefix("isi:")
                                .or_else(|| trimmed.strip_prefix("content:"))
                            {
                                self.worker.send(WorkerCommand::ContentSearch {
                                    tab_id: pane_id,
                                    request_id: seq,
                                    root: cur_path,
                                    needle: needle.trim().to_owned(),
                                    lang,
                                });
                            } else {
                                self.worker.send(WorkerCommand::DeepSearch {
                                    tab_id: pane_id,
                                    request_id: seq,
                                    root: cur_path,
                                    query,
                                    lang,
                                });
                            }
                        }
                    }
                }
            });

        // Command Bar (Windows 11 Action Toolbar)
        let cmd_frame = Frame::new()
            .fill(self.theme.bg_app)
            .inner_margin(Margin::symmetric(14, 4));
        egui::Panel::top("commandbar_panel")
            .frame(cmd_frame)
            .exact_size(38.0)
            .show_separator_line(true)
            .show(ui, |ui| {
                let has_sel = !self.pane().selected_indices.is_empty();
                let has_cb = self.clipboard.is_some();
                let sort = self.pane().sort;
                let type_filter = self.pane().type_filter;
                if let Some(act) = show_command_bar(
                    ui,
                    &self.theme,
                    self.lang,
                    has_sel,
                    has_cb,
                    sort,
                    self.config.view_mode,
                    self.config.resolved_density(),
                    self.split_pane.is_some(),
                    self.config.show_preview,
                    type_filter,
                    self.config.show_hidden,
                ) {
                    match act {
                        CommandBarAction::NewFolder => {
                            self.modal = Some(ModalDialog::NewFolder {
                                name: self.lang.default_new_folder().to_owned(),
                            });
                        }
                        CommandBarAction::NewTextFile => {
                            let base = match self.lang {
                                Lang::En => "New Text Document.txt",
                                Lang::Id => "Dokumen Teks Baru.txt",
                            };
                            let target = crate::fs_ops::unique_destination(
                                &self.pane().current_path,
                                base,
                            );
                            if let Err(e) = fs::write(&target, "") {
                                self.set_toast(format!("{e}"));
                            } else {
                                let id = self.pane().id;
                                self.request_scan_by_id(id);
                            }
                        }
                        CommandBarAction::Cut => {
                            let paths = self.selected_paths_in_active_pane();
                            if !paths.is_empty() {
                                self.set_toast(self.lang.cut_toast(&format!("{} item", paths.len())));
                                self.clipboard = Some(ClipboardState { paths, is_move: true });
                            }
                        }
                        CommandBarAction::Copy => {
                            let paths = self.selected_paths_in_active_pane();
                            if !paths.is_empty() {
                                self.set_toast(self.lang.copied_toast(&format!("{} item", paths.len())));
                                self.clipboard = Some(ClipboardState { paths, is_move: false });
                            }
                        }
                        CommandBarAction::Paste => {
                            if let Some(cb) = self.clipboard.clone() {
                                self.worker.send(WorkerCommand::Paste {
                                    sources: cb.paths,
                                    target_dir: self.pane().current_path.clone(),
                                    is_move: cb.is_move,
                                });
                                if cb.is_move {
                                    self.clipboard = None;
                                }
                            }
                        }
                        CommandBarAction::Rename => {
                            let paths = self.selected_paths_in_active_pane();
                            if paths.len() > 1 {
                                self.modal = Some(ModalDialog::BulkRename {
                                    targets: paths,
                                    find: String::new(),
                                    replace: String::new(),
                                    prefix: String::new(),
                                    suffix: String::new(),
                                    use_counter: false,
                                });
                            } else if let Some(entry) = self
                                .pane()
                                .primary_idx
                                .and_then(|i| self.pane().entries.get(i))
                                .cloned()
                            {
                                self.modal = Some(ModalDialog::Rename {
                                    target: entry.path,
                                    new_name: entry.name,
                                });
                            }
                        }
                        CommandBarAction::ShareCopyPath => {
                            if let Some(entry) = self
                                .pane()
                                .primary_idx
                                .and_then(|i| self.pane().entries.get(i))
                            {
                                ctx.copy_text(entry.path.to_string_lossy().into_owned());
                                self.set_toast(self.lang.path_copied_toast());
                            }
                        }
                        CommandBarAction::Delete => {
                            let paths = self.selected_paths_in_active_pane();
                            if !paths.is_empty() {
                                self.worker.send(WorkerCommand::DeleteToTrash {
                                    paths,
                                    refresh_dir: self.pane().current_path.clone(),
                                });
                            }
                        }
                        CommandBarAction::SetSort(col, asc) => {
                            let tab = self.pane_mut();
                            tab.sort = SortState {
                                column: col,
                                ascending: asc,
                            };
                            sort_entries(&mut tab.entries, tab.sort);
                            tab.rebuild_filter(show_hidden);
                        }
                        CommandBarAction::SetView(vm) => {
                            if vm == ViewMode::Treemap {
                                self.trigger_folder_sizes();
                            }
                            self.config.view_mode = vm;
                            self.config.save();
                        }
                        CommandBarAction::ToggleDensity => self.toggle_density(),
                        CommandBarAction::ToggleSplitView => self.toggle_split_view(),
                        CommandBarAction::TogglePreview => {
                            self.config.show_preview = !self.config.show_preview;
                            if !self.config.show_preview {
                                self.preview_for_path = None;
                                self.preview_content = PreviewContent::None;
                            }
                            self.config.save();
                        }
                        CommandBarAction::SetFilter(f) => {
                            let tab = self.pane_mut();
                            tab.type_filter = f;
                            tab.rebuild_filter(show_hidden);
                        }
                        CommandBarAction::ToggleHidden => self.toggle_hidden_files(),
                        CommandBarAction::SmartCleanup => self.open_smart_cleanup(),
                        CommandBarAction::FindDuplicates => self.open_duplicate_finder(),
                        CommandBarAction::GlobalSearch => self.open_global_search(),
                        CommandBarAction::FolderSizes => self.trigger_folder_sizes(),
                        CommandBarAction::Undo => self.trigger_undo(),
                        CommandBarAction::CommandPalette => {
                            self.modal = Some(ModalDialog::CommandPalette {
                                query: String::new(),
                                selected: 0,
                            });
                        }
                    }
                }
            });

        // Bottom Statusbar
        let status_frame = Frame::new()
            .fill(self.theme.bg_app)
            .inner_margin(Margin::symmetric(14, 5));
        egui::Panel::bottom("status_panel")
            .frame(status_frame)
            .exact_size(28.0)
            .show_separator_line(true)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let sel_count = self.pane().selected_indices.len();
                    let summary = self
                        .lang
                        .status_summary(self.pane().visible_indices.len(), sel_count);
                    ui.label(
                        RichText::new(summary)
                            .size(12.0)
                            .color(self.theme.text_secondary),
                    );

                    if let Some(branch) = &self.pane().git_branch {
                        ui.label(RichText::new("·").color(self.theme.text_muted));
                        ui.label(
                            RichText::new(format!("git: {branch}"))
                                .size(11.5)
                                .color(self.theme.folder_outline),
                        );
                    }

                    if self.pane().loading {
                        ui.spinner();
                    }

                    if let Some((msg, _)) = &self.status_toast {
                        ui.label(RichText::new("·").color(self.theme.text_muted));
                        ui.label(RichText::new(msg).size(12.0).color(self.theme.accent));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mode_label = match self.theme.mode {
                            crate::ui::theme::ThemeMode::Light => self.lang.dark_mode(),
                            crate::ui::theme::ThemeMode::Dark => self.lang.light_mode(),
                        };
                        if status_btn(ui, &self.theme, mode_label, false) {
                            self.toggle_theme(&ctx);
                        }
                        if status_btn(ui, &self.theme, self.config.accent.name(), false) {
                            self.cycle_accent(&ctx);
                        }
                        if status_btn(ui, &self.theme, self.lang.code(), false) {
                            self.toggle_language();
                        }
                    });
                });
            });

        // Left Sidebar
        let sidebar_frame = Frame::new()
            .fill(self.theme.bg_sidebar)
            .inner_margin(Margin::symmetric(10, 10));
        egui::Panel::left("sidebar_panel")
            .frame(sidebar_frame)
            .resizable(true)
            .default_size(225.0)
            .size_range(180.0..=300.0)
            .show_separator_line(true)
            .show(ui, |ui| {
                let cur_path = self.pane().current_path.clone();
                let active_disk = active_disk_for_path(&self.disks, &cur_path);
                if let Some(act) = show_sidebar(
                    ui,
                    &self.theme,
                    self.lang,
                    &self.sidebar_data,
                    &self.config.custom_pins,
                    &self.disks,
                    active_disk,
                    &cur_path,
                    &mut self.internal_drag,
                ) {
                    match act {
                        SidebarAction::Navigate(target) => self.navigate_to(target, true),
                        SidebarAction::Unpin(target) => {
                            self.config.custom_pins.retain(|x| x != &target);
                            self.config.save();
                        }
                        SidebarAction::FilterTag(key) => self.show_tagged_virtual_view(&key),
                        SidebarAction::DropInto {
                            sources,
                            target_dir,
                        } => {
                            let is_copy = ctx.input(|i| i.modifiers.ctrl);
                            self.execute_drop_into(sources, target_dir, is_copy);
                        }
                    }
                }
            });

        // Right Preview / Inspector Panel
        if self.config.show_preview {
            let preview_frame = Frame::new()
                .fill(self.theme.bg_app)
                .inner_margin(Margin::symmetric(14, 12));
            egui::Panel::right("preview_panel")
                .frame(preview_frame)
                .resizable(true)
                .default_size(270.0)
                .size_range(220.0..=360.0)
                .show_separator_line(true)
                .show(ui, |ui| {
                    let selected_entry = self
                        .pane()
                        .primary_idx
                        .and_then(|i| self.pane().entries.get(i));
                    if let Some(act) = show_preview_panel(
                        ui,
                        &self.theme,
                        self.lang,
                        selected_entry,
                        &self.preview_content,
                    ) {
                        match act {
                            PreviewAction::Collapse => {
                                self.config.show_preview = false;
                                self.preview_for_path = None;
                                self.preview_content = PreviewContent::None;
                                self.config.save();
                            }
                            PreviewAction::Open(p, is_dir) => self.open_item(p, is_dir),
                            PreviewAction::CopyPath(p) => {
                                ctx.copy_text(p.to_string_lossy().into_owned());
                                self.set_toast(self.lang.path_copied_toast());
                            }
                            PreviewAction::RevealInExplorer(p) => {
                                self.reveal_in_os_explorer(&p);
                            }
                            PreviewAction::ComputeSha256(p) => {
                                self.worker.send(WorkerCommand::ComputeSha256 { path: p });
                            }
                        }
                    }
                });
        }

        // Central File View (List / Grid / Treemap, Single or Split)
        let center_frame = Frame::new()
            .fill(self.theme.bg_app)
            .inner_margin(Margin::symmetric(10, 8));
        egui::CentralPanel::default().frame(center_frame).show(ui, |ui| {
            let has_cb = self.clipboard.is_some();
            let view_mode = self.config.view_mode;
            let density = self.config.resolved_density();

            if view_mode == ViewMode::Treemap {
                let tab = self.pane();
                if let Some(TreemapAction::Open(p, is_dir)) =
                    show_treemap(ui, &self.theme, &tab.entries, &tab.visible_indices)
                {
                    self.open_item(p, is_dir);
                }
            } else if self.split_pane.is_some() {
                let total_w = ui.available_width();
                let pane_w = ((total_w - 10.0) * 0.5).max(160.0);
                let pane_h = ui.available_height();

                let mut primary_act = None;
                let mut secondary_act = None;
                let mut clicked_pane = None;

                ui.horizontal(|ui| {
                    let p_stroke = if self.active_pane == ActivePane::Primary {
                        Stroke::new(1.0, self.theme.accent.linear_multiply(0.5))
                    } else {
                        Stroke::new(1.0, self.theme.border)
                    };
                    Frame::new()
                        .stroke(p_stroke)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(4))
                        .show(ui, |ui| {
                            ui.set_width(pane_w - 8.0);
                            ui.set_height(pane_h - 8.0);
                            let tab = &self.tabs[self.active_tab];
                            primary_act = show_file_view(
                                ui,
                                &self.theme,
                                self.lang,
                                view_mode,
                                density,
                                &mut self.col_widths,
                                &tab.entries,
                                &tab.visible_indices,
                                &tab.selected_indices,
                                &self.config.custom_pins,
                                &self.config.file_tags,
                                tab.sort,
                                tab.loading,
                                tab.error_message.as_deref(),
                                has_cb,
                                &mut self.internal_drag,
                            );
                            if let Some(sources) = self.internal_drag.as_ref()
                                && self.active_pane == ActivePane::Secondary
                                && ui.rect_contains_pointer(ui.max_rect())
                                && ui.input(|i| i.pointer.any_released())
                            {
                                let target_dir = tab.current_path.clone();
                                let srcs = sources.clone();
                                self.internal_drag = None;
                                primary_act = Some(FileViewAction::DropInto {
                                    sources: srcs,
                                    target_dir,
                                });
                            }
                            if ui.rect_contains_pointer(ui.max_rect())
                                && ui.input(|i| i.pointer.any_click())
                            {
                                clicked_pane = Some(ActivePane::Primary);
                            }
                        });

                    let s_stroke = if self.active_pane == ActivePane::Secondary {
                        Stroke::new(1.0, self.theme.accent.linear_multiply(0.5))
                    } else {
                        Stroke::new(1.0, self.theme.border)
                    };
                    Frame::new()
                        .stroke(s_stroke)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(4))
                        .show(ui, |ui| {
                            ui.set_width(pane_w - 8.0);
                            ui.set_height(pane_h - 8.0);
                            if let Some(tab) = &self.split_pane {
                                secondary_act = show_file_view(
                                    ui,
                                    &self.theme,
                                    self.lang,
                                    view_mode,
                                    density,
                                    &mut self.col_widths,
                                    &tab.entries,
                                    &tab.visible_indices,
                                    &tab.selected_indices,
                                    &self.config.custom_pins,
                                    &self.config.file_tags,
                                    tab.sort,
                                    tab.loading,
                                    tab.error_message.as_deref(),
                                    has_cb,
                                    &mut self.internal_drag,
                                );
                                if let Some(sources) = self.internal_drag.as_ref()
                                    && self.active_pane == ActivePane::Primary
                                    && ui.rect_contains_pointer(ui.max_rect())
                                    && ui.input(|i| i.pointer.any_released())
                                {
                                    let target_dir = tab.current_path.clone();
                                    let srcs = sources.clone();
                                    self.internal_drag = None;
                                    secondary_act = Some(FileViewAction::DropInto {
                                        sources: srcs,
                                        target_dir,
                                    });
                                }
                            }
                            if ui.rect_contains_pointer(ui.max_rect())
                                && ui.input(|i| i.pointer.any_click())
                            {
                                clicked_pane = Some(ActivePane::Secondary);
                            }
                        });
                });

                if let Some(p) = clicked_pane {
                    self.active_pane = p;
                }
                if let Some(act) = primary_act {
                    self.handle_file_view_action(&ctx, act, ActivePane::Primary);
                }
                if let Some(act) = secondary_act {
                    self.handle_file_view_action(&ctx, act, ActivePane::Secondary);
                }
            } else {
                let tab = &self.tabs[self.active_tab];
                let is_home_dashboard = self.home_dir.as_deref() == Some(tab.current_path.as_path())
                    && tab.search_query.trim().is_empty()
                    && view_mode == ViewMode::List;

                if is_home_dashboard {
                    if let Some(act) = show_home_view(
                        ui,
                        &self.theme,
                        self.lang,
                        &self.username,
                        &tab.current_path,
                        &tab.entries,
                        &tab.visible_indices,
                        &tab.selected_indices,
                        &self.disks,
                    ) {
                        match act {
                            HomeAction::Navigate(p) => self.navigate_to(p, true),
                            HomeAction::SelectEntry(idx) => self.select_single(&ctx, idx),
                            HomeAction::OpenEntry(p, is_dir) => self.open_item(p, is_dir),
                        }
                    }
                } else {
                    let act = show_file_view(
                        ui,
                        &self.theme,
                        self.lang,
                        view_mode,
                        density,
                        &mut self.col_widths,
                        &tab.entries,
                        &tab.visible_indices,
                        &tab.selected_indices,
                        &self.config.custom_pins,
                        &self.config.file_tags,
                        tab.sort,
                        tab.loading,
                        tab.error_message.as_deref(),
                        has_cb,
                        &mut self.internal_drag,
                    );
                    if let Some(act) = act {
                        self.handle_file_view_action(&ctx, act, ActivePane::Primary);
                    }
                }
            }
        });

        self.handle_drag_and_drop(&ctx);

        // Floating badge for internal Drag & Drop + release cleanup
        if let Some(sources) = &self.internal_drag {
            if let Some(pos) = ctx.pointer_latest_pos() {
                let is_copy = ctx.input(|i| i.modifiers.ctrl);
                let verb = if is_copy { "Copy" } else { "Move" };
                let painter = ctx.layer_painter(LayerId::new(
                    Order::Tooltip,
                    Id::unique("internal_drag_badge"),
                ));
                let badge = egui::Rect::from_min_size(
                    pos + egui::vec2(14.0, 14.0),
                    Vec2::new(110.0, 24.0),
                );
                painter.rect_filled(badge, CornerRadius::same(6), self.theme.accent);
                painter.text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    format!("{verb} {} item(s)", sources.len()),
                    egui::FontId::proportional(11.5),
                    Color32::WHITE,
                );
            }
            if ctx.input(|i| i.pointer.any_released()) {
                self.internal_drag = None;
            }
        }

        self.show_modal(&ctx);
    }
}

fn status_btn(ui: &mut egui::Ui, theme: &AppTheme, label: &str, active: bool) -> bool {
    let color = if active {
        theme.accent
    } else {
        theme.text_secondary
    };
    ui.add(egui::Button::new(RichText::new(label).size(11.5).color(color)).frame(false))
        .clicked()
}
