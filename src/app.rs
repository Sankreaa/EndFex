use crate::config::{AppConfig, ConflictMode, ViewMode};
use crate::downloads_sorter::{DownloadsAutoSorter, sort_directory_now};
use crate::fs_ops::{
    ConflictPolicy, DateGroup, DiskInfo, DuplicateGroup, FileConflict, FileEntry, FileHashes,
    FileProperties, IndexedItem, SortState, active_disk_for_path, build_file_entry,
    convert_image_format, create_hardlink, create_symlink, detect_conflicts, detect_git_branch,
    detect_git_statuses, detect_onedrive_dir, filter_entry_by_operators, format_modified, format_size, fuzzy_score,
    global_index_mtime, is_heavy_auto_skip_folder, list_disks, load_global_index,
    organize_screenshots_by_month, plan_smart_cleanup, read_file_properties, reformat_entries,
    save_global_index, set_file_readonly, sort_entries, unique_destination,
};
use crate::fs_worker::{FsWorker, PreviewPayload, WorkerCommand, WorkerEvent};
use crate::i18n::Lang;
use crate::ntfs_usn::{
    is_process_elevated, relaunch_as_admin, run_elevated_write_file, spawn_elevated_index_rebuild,
};
use crate::ole_drag::{
    get_clipboard_files, get_clipboard_sequence_number, has_clipboard_files, set_clipboard_files,
    start_external_file_drag,
};
use crate::shell_new::{
    NewTemplate, builtin_templates, create_from_template, create_windows_shortcut,
    discover_templates, is_explorer_context_registered, is_startup_registered,
    set_explorer_context_registered, set_startup_registered,
};
use crate::thumbnails::{ThumbnailLoader, clear_disk_thumb_cache};
use crate::tray::{SystemTray, TrayEvent};
use crate::ui::commandbar::{CommandBarAction, TypeFilter, show_command_bar};
use crate::ui::file_view::{FileViewAction, show_file_view};
use crate::ui::home_view::{HomeAction, show_home_view};
use crate::ui::preview::{PreviewAction, PreviewContent, show_preview_panel};
use crate::ui::settings_modal::{SettingsAction, SettingsTab, show_settings_modal};
use crate::ui::sidebar::{SidebarAction, SidebarData, show_sidebar};
use crate::ui::tabbar::{TabBarAction, TabDescriptor, show_tabbar, tab_title_for_path};
use crate::ui::theme::{AppTheme, ThemePreset};
use crate::ui::topbar::{TopbarAction, show_topbar};
use crate::ui::tree_miller::{TreeMillerAction, show_miller_view, show_tree_view};
use crate::ui::treemap::{TreemapAction, show_treemap};
use crate::watcher::DirWatcher;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Frame, Id, LayerId, Margin, Order, RichText, Stroke, Vec2,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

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
    Copies { paths: Vec<PathBuf> },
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
    NewCustomFile {
        name: String,
    },
    NewShortcut {
        target: String,
        name: String,
    },
    DownloadRules {
        ext_input: String,
        folder_input: String,
    },
    NewPinGroup {
        path: PathBuf,
        group: String,
    },
    RenamePinGroup {
        old_name: String,
        new_name: String,
    },
    Settings,
    FolderDiff {
        left_label: String,
        right_label: String,
        only_left: Vec<String>,
        only_right: Vec<String>,
        diff_size: Vec<String>,
    },
    CommandPalette {
        query: String,
        selected: usize,
    },
    Properties(FileProperties),
    ConfirmDelete {
        paths: Vec<PathBuf>,
        refresh_dir: PathBuf,
    },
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
    Conflict {
        sources: Vec<PathBuf>,
        target_dir: PathBuf,
        is_move: bool,
        conflicts: Vec<FileConflict>,
    },
    Checksums {
        path: PathBuf,
        hashes: Option<FileHashes>,
        compare_input: String,
    },
    CreateLink {
        target: PathBuf,
        link_name: String,
        is_symlink: bool,
    },
    SaveWorkspace {
        name: String,
    },
    Workspaces,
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
    group_by_date: bool,
    collapsed_groups: BTreeSet<DateGroup>,
    search_query: String,
    last_search_query: String,
    editing_path: bool,
    path_input: String,
    loading: bool,
    error_message: Option<String>,
    scan_seq: u64,
    git_branch: Option<String>,
    virtual_zip: Option<PathBuf>,
}

impl TabState {
    fn new(id: u64, path: PathBuf) -> Self {
        let git_branch = detect_git_branch(&path);
        let is_downloads = dirs::download_dir().as_deref() == Some(path.as_path());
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
            group_by_date: is_downloads,
            collapsed_groups: BTreeSet::new(),
            search_query: String::new(),
            last_search_query: String::new(),
            editing_path: false,
            loading: false,
            error_message: None,
            scan_seq: 0,
            git_branch,
            virtual_zip: None,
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
                .filter_map(|(idx, e)| {
                    let (ok, rest) = filter_entry_by_operators(e, &q);
                    if !ok {
                        return None;
                    }
                    if rest.is_empty() {
                        Some((100, idx))
                    } else {
                        fuzzy_score(&e.name_lower, &rest).map(|s| (s, idx))
                    }
                })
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
    clipboard_seq: u32,
    internal_drag: Option<Vec<PathBuf>>,
    marquee_start: Option<egui::Pos2>,
    inline_rename: Option<(PathBuf, String)>,
    inline_rename_just_opened: bool,
    pending_inline_rename: Option<PathBuf>,
    pending_select_paths: Vec<PathBuf>,
    closed_tabs: Vec<PathBuf>,
    type_ahead_buf: String,
    type_ahead_at: Instant,
    git_statuses: HashMap<PathBuf, char>,
    git_status_rx: Option<crossbeam_channel::Receiver<(PathBuf, HashMap<PathBuf, char>)>>,
    show_terminal: bool,
    terminal_input: String,
    terminal_output: String,
    tray: SystemTray,
    undo_stack: Vec<UndoAction>,
    redo_stack: Vec<UndoAction>,
    expanded_dirs: BTreeSet<PathBuf>,
    tree_cache: BTreeMap<PathBuf, Vec<FileEntry>>,
    new_templates: Vec<NewTemplate>,
    new_templates_rx: Option<crossbeam_channel::Receiver<Vec<NewTemplate>>>,
    downloads_sorter: DownloadsAutoSorter,
    thumb_loader: ThumbnailLoader,
    thumb_textures: HashMap<PathBuf, egui::TextureHandle>,
    thumb_requested: HashSet<PathBuf>,
    thumb_order: VecDeque<PathBuf>,
    folder_size_cache: HashMap<PathBuf, (u64, Instant)>,
    grid_cols: usize,
    global_index_mtime: Option<SystemTime>,
    explorer_ctx_registered: bool,
    startup_registered: bool,
    is_admin: bool,
    force_quit: bool,
    loaded_cjk_lang: Option<Lang>,
    settings_tab: SettingsTab,
    settings_search: String,
    modal: Option<ModalDialog>,
}

impl ExplorerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_dir: Option<PathBuf>) -> Self {
        let config = AppConfig::load();
        let theme = AppTheme::from_config(
            config.resolved_theme_preset(),
            config.accent,
            config.custom_accent,
        );
        theme.apply(&cc.egui_ctx);

        let lang = config.resolved_lang();
        let initial_col_widths = [
            config.list_col_widths[0].clamp(75.0, 260.0),
            config.list_col_widths[1].clamp(65.0, 220.0),
            config.list_col_widths[2].clamp(65.0, 200.0),
        ];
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
        if !config.downloads_group_by_date {
            for t in &mut tabs {
                t.group_by_date = false;
            }
        }
        let mut active_tab = config.saved_active_tab.min(tabs.len() - 1);
        if let Some(dir) = initial_dir.filter(|p| p.is_dir()) {
            if let Some(existing) = tabs.iter().position(|t| t.current_path == dir) {
                active_tab = existing;
            } else {
                tabs.push(TabState::new(next_id, dir));
                next_id += 1;
                active_tab = tabs.len() - 1;
            }
        }
        let active_tab_id = tabs[active_tab].id;

        let mut split_pane = None;
        let mut split_id = None;
        if let Some(sp_path) = &config.saved_split_path
            && sp_path.is_dir()
        {
            split_pane = Some(TabState::new(next_id, sp_path.clone()));
            split_id = Some(next_id);
            next_id += 1;
        }

        let downloads_sorter = DownloadsAutoSorter::spawn(
            cc.egui_ctx.clone(),
            dirs::download_dir(),
            config.auto_sort_downloads,
            lang,
            config.download_custom_rules.clone(),
        );
        let thumb_loader = ThumbnailLoader::spawn(cc.egui_ctx.clone());
        let tray = SystemTray::spawn(cc.egui_ctx.clone());

        let (tmpl_tx, tmpl_rx) = crossbeam_channel::bounded(1);
        let ctx_clone = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            let discovered = discover_templates();
            let _ = tmpl_tx.send(discovered);
            ctx_clone.request_repaint();
        });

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
            split_pane,
            active_pane: ActivePane::Primary,
            next_tab_id: next_id,
            focus_search: false,
            status_toast: None,
            preview_seq: 0,
            col_widths: initial_col_widths,
            preview_for_path: None,
            preview_content: PreviewContent::None,
            global_index: Vec::new(),
            indexing_global: false,
            clipboard: None,
            clipboard_seq: 0,
            internal_drag: None,
            marquee_start: None,
            inline_rename: None,
            inline_rename_just_opened: false,
            pending_inline_rename: None,
            pending_select_paths: Vec::new(),
            closed_tabs: Vec::new(),
            type_ahead_buf: String::new(),
            type_ahead_at: Instant::now(),
            git_statuses: HashMap::new(),
            git_status_rx: None,
            show_terminal: false,
            terminal_input: String::new(),
            terminal_output: String::new(),
            tray,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            expanded_dirs: BTreeSet::new(),
            tree_cache: BTreeMap::new(),
            new_templates: builtin_templates(),
            new_templates_rx: Some(tmpl_rx),
            downloads_sorter,
            thumb_loader,
            thumb_textures: HashMap::new(),
            thumb_requested: HashSet::new(),
            thumb_order: VecDeque::new(),
            folder_size_cache: HashMap::new(),
            grid_cols: 4,
            global_index_mtime: None,
            explorer_ctx_registered: is_explorer_context_registered(),
            startup_registered: is_startup_registered(),
            is_admin: is_process_elevated(),
            force_quit: false,
            loaded_cjk_lang: None,
            settings_tab: SettingsTab::General,
            settings_search: String::new(),
            modal: None,
        };
        app.ensure_cjk_fonts_loaded(&cc.egui_ctx);
        app.request_scan_by_id(active_tab_id);
        if let Some(sid) = split_id {
            app.request_scan_by_id(sid);
        }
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
        self.config.saved_split_path = self.split_pane.as_ref().map(|s| s.current_path.clone());
        self.config.save();
    }

    fn start_paste_or_conflict(&mut self, sources: Vec<PathBuf>, target_dir: PathBuf, is_move: bool) {
        let filtered: Vec<PathBuf> = sources
            .into_iter()
            .filter(|s| s != &target_dir && (!is_move || s.parent() != Some(target_dir.as_path())))
            .collect();
        if filtered.is_empty() {
            return;
        }
        let conflicts = detect_conflicts(&filtered, &target_dir);
        if conflicts.is_empty() {
            let expected: Vec<PathBuf> = filtered
                .iter()
                .filter_map(|s| {
                    s.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| target_dir.join(n))
                })
                .collect();
            self.pending_select_paths = expected.clone();
            if !is_move && !expected.is_empty() {
                self.undo_stack.push(UndoAction::Copies { paths: expected });
            }
            self.worker.send(WorkerCommand::Paste {
                sources: filtered,
                target_dir,
                is_move,
            });
        } else {
            match self.config.conflict_mode {
                ConflictMode::AlwaysAsk => {
                    self.modal = Some(ModalDialog::Conflict {
                        sources: filtered,
                        target_dir,
                        is_move,
                        conflicts,
                    });
                }
                ConflictMode::KeepBoth => {
                    self.pending_select_paths = filtered
                        .iter()
                        .filter_map(|s| {
                            s.file_name()
                                .and_then(|n| n.to_str())
                                .map(|n| unique_destination(&target_dir, n))
                        })
                        .collect();
                    self.worker.send(WorkerCommand::PasteWithPolicy {
                        sources: filtered,
                        target_dir,
                        is_move,
                        policy: ConflictPolicy::KeepBoth,
                    });
                }
                ConflictMode::Overwrite => {
                    self.pending_select_paths = filtered
                        .iter()
                        .filter_map(|s| s.file_name().map(|n| target_dir.join(n)))
                        .collect();
                    self.worker.send(WorkerCommand::PasteWithPolicy {
                        sources: filtered,
                        target_dir,
                        is_move,
                        policy: ConflictPolicy::Overwrite,
                    });
                }
            }
        }
    }

    fn execute_drop_into(&mut self, sources: Vec<PathBuf>, target_dir: PathBuf, is_copy: bool) {
        self.start_paste_or_conflict(sources, target_dir, !is_copy);
    }

    fn set_clipboard(&mut self, paths: Vec<PathBuf>, is_move: bool, toast: String) {
        if !is_move {
            set_clipboard_files(&paths);
            self.clipboard_seq = get_clipboard_sequence_number();
        }
        self.set_toast(toast);
        self.clipboard = Some(ClipboardState { paths, is_move });
    }

    fn paste_from_clipboard(&mut self) {
        let target_dir = self.pane().current_path.clone();
        let seq = get_clipboard_sequence_number();
        if seq != self.clipboard_seq && has_clipboard_files() {
            let ext_paths = get_clipboard_files();
            if !ext_paths.is_empty() {
                self.start_paste_or_conflict(ext_paths, target_dir, false);
                return;
            }
        }
        if let Some(cb) = self.clipboard.clone() {
            self.start_paste_or_conflict(cb.paths, target_dir, cb.is_move);
            if cb.is_move {
                self.clipboard = None;
            }
            return;
        }
        if has_clipboard_files() {
            let ext_paths = get_clipboard_files();
            if !ext_paths.is_empty() {
                self.start_paste_or_conflict(ext_paths, target_dir, false);
            }
        }
    }

    fn create_template_in_active_dir(&mut self, idx: usize) {
        if let Some(tmpl) = self.new_templates.get(idx).cloned() {
            let dir = self.pane().current_path.clone();
            match create_from_template(&dir, &tmpl, self.lang) {
                Ok(dest) => {
                    let created_name = dest
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| tmpl.label.clone());
                    self.pending_inline_rename = Some(dest);
                    self.set_toast(self.lang.created_toast(&created_name));
                    let id = self.pane().id;
                    self.request_scan_by_id(id);
                }
                Err(e) => self.set_toast(format!("{e}")),
            }
        }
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
        // Trim large inactive tab entry lists to keep RAM low when many tabs are open.
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if i != idx && t.entries.len() > 1500 {
                t.entries.clear();
                t.visible_indices.clear();
                t.selected_indices.clear();
                t.primary_idx = None;
            }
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
        let removed = self.tabs.remove(idx);
        self.closed_tabs.push(removed.current_path);
        if self.closed_tabs.len() > 20 {
            self.closed_tabs.remove(0);
        }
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
        self.save_tab_session();
    }

    fn navigate_to(&mut self, target: PathBuf, record_history: bool) {
        if !target.is_dir() {
            self.set_toast(self.lang.folder_not_found(&target));
            return;
        }
        if let Some(&vm) = self.config.folder_view_modes.get(&target) {
            self.config.view_mode = vm;
        }
        let saved_sort = self.config.folder_sorts.get(&target).copied();
        let group_dl = self.config.downloads_group_by_date;
        let id = {
            let tab = self.pane_mut();
            if let Some(s) = saved_sort {
                tab.sort = s;
            }
            if record_history && target != tab.current_path {
                tab.history_back.push(tab.current_path.clone());
                tab.history_forward.clear();
            }
            tab.current_path = target.clone();
            tab.virtual_zip = None;
            tab.group_by_date =
                group_dl && dirs::download_dir().as_deref() == Some(target.as_path());
            tab.collapsed_groups.clear();
            tab.path_input = target.to_string_lossy().into_owned();
            tab.editing_path = false;
            tab.selected_indices.clear();
            tab.primary_idx = None;
            tab.search_query.clear();
            tab.last_search_query.clear();
            tab.git_branch = detect_git_branch(&target);
            tab.id
        };
        self.tree_cache.clear();
        self.preview_for_path = None;
        self.preview_content = PreviewContent::None;
        self.request_scan_by_id(id);
        self.save_tab_session();
    }

    fn open_virtual_zip(&mut self, zip_path: PathBuf) {
        let lang = self.lang;
        let id = {
            let tab = self.pane_mut();
            tab.virtual_zip = Some(zip_path.clone());
            tab.scan_seq += 1;
            tab.loading = true;
            tab.selected_indices.clear();
            tab.primary_idx = None;
            tab.path_input = zip_path.to_string_lossy().into_owned();
            tab.id
        };
        let seq = self.pane().scan_seq;
        self.worker.send(WorkerCommand::ScanZip {
            tab_id: id,
            request_id: seq,
            zip_path,
            lang,
        });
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
        if self.pane().virtual_zip.is_some() {
            let parent = self.pane().current_path.clone();
            self.navigate_to(parent, false);
            return;
        }
        if let Some(parent) = self.pane().current_path.parent().map(Path::to_path_buf) {
            self.navigate_to(parent, true);
        }
    }

    fn jump_back_to(&mut self, idx: usize) {
        let cur = self.pane().current_path.clone();
        let target = {
            let back = &mut self.pane_mut().history_back;
            if idx >= back.len() {
                return;
            }
            let target = back.remove(idx);
            let tail: Vec<PathBuf> = back.drain(idx..).collect();
            self.pane_mut().history_forward.push(cur);
            self.pane_mut().history_forward.extend(tail.into_iter().rev());
            target
        };
        self.navigate_to(target, false);
    }

    fn jump_forward_to(&mut self, idx: usize) {
        let cur = self.pane().current_path.clone();
        let target = {
            let fwd = &mut self.pane_mut().history_forward;
            if idx >= fwd.len() {
                return;
            }
            let target = fwd.remove(idx);
            let tail: Vec<PathBuf> = fwd.drain(idx..).collect();
            self.pane_mut().history_back.push(cur);
            self.pane_mut().history_back.extend(tail.into_iter().rev());
            target
        };
        self.navigate_to(target, false);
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
        if self.pane().virtual_zip.is_some() {
            return;
        }
        if is_dir {
            self.navigate_to(path, true);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
        {
            self.open_virtual_zip(path);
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

    fn ensure_cjk_fonts_loaded(&mut self, ctx: &egui::Context) {
        if !matches!(self.lang, Lang::Ja | Lang::Ko | Lang::Zh)
            || self.loaded_cjk_lang == Some(self.lang)
        {
            return;
        }
        self.loaded_cjk_lang = Some(self.lang);
        #[cfg(windows)]
        {
            let mut fonts = egui::FontDefinitions::default();
            let win_fonts = std::env::var("WINDIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from(r"C:\Windows"))
                .join("Fonts");
            let files: &[&str] = match self.lang {
                Lang::Ja => &["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc"],
                Lang::Ko => &["malgun.ttf", "gulim.ttc"],
                Lang::Zh => &["msyh.ttc", "simsun.ttc"],
                _ => &[],
            };
            for file in files {
                let p = win_fonts.join(file);
                if let Ok(bytes) = fs::read(&p) {
                    fonts
                        .font_data
                        .insert((*file).to_owned(), egui::FontData::from_owned(bytes).into());
                    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                        fam.push((*file).to_owned());
                    }
                    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                        fam.push((*file).to_owned());
                    }
                    break;
                }
            }
            ctx.set_fonts(fonts);
        }
        let _ = ctx;
    }

    fn set_language(&mut self, ctx: &egui::Context, new_lang: Lang) {
        self.lang = new_lang;
        self.config.lang_override = Some(new_lang.config_key().to_owned());
        self.config.save();
        self.ensure_cjk_fonts_loaded(ctx);
        self.downloads_sorter.set_lang(self.lang);
        self.sidebar_data = SidebarData::detect(detect_onedrive_dir(), self.lang);
        for tab in &mut self.tabs {
            reformat_entries(&mut tab.entries, self.lang);
        }
        if let Some(sp) = self.split_pane.as_mut() {
            reformat_entries(&mut sp.entries, self.lang);
        }
    }

    fn toggle_language(&mut self, ctx: &egui::Context) {
        let next = self.lang.toggle();
        self.set_language(ctx, next);
    }

    fn apply_current_theme(&mut self, ctx: &egui::Context) {
        self.theme = AppTheme::from_config(
            self.config.resolved_theme_preset(),
            self.config.accent,
            self.config.custom_accent,
        );
        self.theme.apply(ctx);
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.config.dark_mode = !self.config.dark_mode;
        self.config.theme_preset = if self.config.dark_mode {
            ThemePreset::Dark
        } else {
            ThemePreset::Light
        };
        self.config.save();
        self.apply_current_theme(ctx);
    }

    fn cycle_accent(&mut self, ctx: &egui::Context) {
        self.config.accent = self.config.accent.next();
        self.config.custom_accent = None;
        self.config.save();
        self.apply_current_theme(ctx);
    }

    fn restart_as_admin(&mut self, ctx: &egui::Context) {
        if self.is_admin {
            self.set_toast("Already running as Administrator");
            return;
        }
        self.config.saved_tabs = self.tabs.iter().map(|t| t.current_path.clone()).collect();
        self.config.saved_active_tab = self.active_tab;
        self.config.saved_split_path = self.split_pane.as_ref().map(|p| p.current_path.clone());
        self.config.save();
        let cur = self.pane().current_path.clone();
        match relaunch_as_admin(Some(&cur)) {
            Ok(()) => {
                self.force_quit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => self.set_toast(format!("{e}")),
        }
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
            ViewMode::Grid => ViewMode::Tree,
            ViewMode::Tree => ViewMode::Miller,
            ViewMode::Miller => {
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
        for f in &folders {
            self.folder_size_cache.remove(f);
        }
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
        let disk_mtime = global_index_mtime();
        if self.global_index.is_empty()
            || (disk_mtime.is_some() && disk_mtime != self.global_index_mtime)
        {
            let disk_index = load_global_index();
            if !disk_index.is_empty() {
                self.global_index = disk_index;
                self.global_index_mtime = disk_mtime;
            }
        }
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
            Ok(mut props) => {
                if props.is_dir {
                    if let Some((sz, _)) = self.folder_size_cache.get(&props.path) {
                        props.size_bytes = *sz;
                    } else {
                        let tab = self.pane();
                        let dir = props
                            .path
                            .parent()
                            .map(Path::to_path_buf)
                            .unwrap_or_else(|| tab.current_path.clone());
                        self.worker.send(WorkerCommand::ComputeFolderSizes {
                            tab_id: tab.id,
                            request_id: tab.scan_seq,
                            dir,
                            folders: vec![props.path.clone()],
                        });
                    }
                }
                self.modal = Some(ModalDialog::Properties(props));
            }
            Err(e) => self.set_toast(format!("{e}")),
        }
    }

    fn request_delete_paths(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let refresh_dir = self.pane().current_path.clone();
        if self.config.confirm_delete {
            self.modal = Some(ModalDialog::ConfirmDelete { paths, refresh_dir });
        } else {
            self.worker.send(WorkerCommand::DeleteToTrash {
                paths,
                refresh_dir,
            });
        }
    }

    fn handle_tree_miller_action(&mut self, ctx: &egui::Context, act: TreeMillerAction) {
        match act {
            TreeMillerAction::SelectEntry(idx) => self.select_single(ctx, idx),
            TreeMillerAction::OpenPath(p, is_dir) => self.open_item(p, is_dir),
            TreeMillerAction::OpenInNewTab(p) => self.open_new_tab(p),
            TreeMillerAction::OpenTerminal(p) => self.open_in_terminal(&p),
            TreeMillerAction::CopyPath(p) => {
                ctx.copy_text(p.to_string_lossy().into_owned());
                self.set_toast(self.lang.path_copied_toast());
            }
            TreeMillerAction::Properties(p) => self.open_properties_for(&p),
            TreeMillerAction::Delete(p) => self.request_delete_paths(vec![p]),
        }
    }

    fn trigger_undo(&mut self) {
        let Some(act) = self.undo_stack.pop() else {
            self.set_toast(self.lang.nothing_to_undo());
            return;
        };
        let refresh_dir = self.pane().current_path.clone();
        self.redo_stack.push(act.clone());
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
            UndoAction::Copies { paths } => {
                self.worker.send(WorkerCommand::DeleteToTrash {
                    paths,
                    refresh_dir,
                });
                self.set_toast("Undid copy (moved to Recycle Bin)");
            }
        }
    }

    fn trigger_redo(&mut self) {
        let Some(act) = self.redo_stack.pop() else {
            self.set_toast("Nothing to redo");
            return;
        };
        let refresh_dir = self.pane().current_path.clone();
        self.undo_stack.push(act.clone());
        match act {
            UndoAction::Rename { from, to } => {
                self.worker.send(WorkerCommand::Rename {
                    from,
                    to,
                    refresh_dir,
                });
            }
            UndoAction::BulkRename { pairs } => {
                self.worker.send(WorkerCommand::BulkRename { pairs, refresh_dir });
            }
            UndoAction::Moves { moves } => {
                self.worker.send(WorkerCommand::ExecuteMoves { moves, refresh_dir });
            }
            UndoAction::Copies { .. } => {
                self.set_toast("Redo copy not available");
            }
        }
    }

    fn open_checksums_for(&mut self, path: PathBuf) {
        self.modal = Some(ModalDialog::Checksums {
            path: path.clone(),
            hashes: None,
            compare_input: String::new(),
        });
        self.worker.send(WorkerCommand::ComputeAllHashes { path });
    }

    fn apply_workspace(&mut self, name: &str) {
        let Some(paths) = self.config.workspaces.get(name).cloned() else {
            return;
        };
        let valid: Vec<PathBuf> = paths.into_iter().filter(|p| p.is_dir()).collect();
        if valid.is_empty() {
            return;
        }
        self.tabs.clear();
        for p in valid {
            let id = self.next_tab_id;
            self.next_tab_id += 1;
            self.tabs.push(TabState::new(id, p));
        }
        self.active_tab = 0;
        self.active_pane = ActivePane::Primary;
        let id = self.tabs[0].id;
        self.request_scan_by_id(id);
        self.save_tab_session();
        self.set_toast(format!("Workspace: {name}"));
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
                    let pending_rename = self.pending_inline_rename.clone();
                    let pending_select = std::mem::take(&mut self.pending_select_paths);
                    let Some(tab) = self.find_tab_by_id_mut(tab_id) else {
                        continue;
                    };
                    if request_id != tab.scan_seq
                        || (path != tab.current_path && tab.virtual_zip.as_ref() != Some(&path))
                    {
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
                            let found_pending = pending_rename.and_then(|pending| {
                                tab.entries.iter().position(|e| e.path == pending).map(|idx| {
                                    tab.selected_indices.clear();
                                    tab.selected_indices.insert(idx);
                                    tab.primary_idx = Some(idx);
                                    (tab.entries[idx].path.clone(), tab.entries[idx].name.clone())
                                })
                            });

                            // Apply cached folder sizes immediately and only compute missing/non-heavy folders.
                            let folder_plan = if tab.virtual_zip.is_none() {
                                let seq = tab.scan_seq;
                                let dir = tab.current_path.clone();
                                let dir_entries: Vec<(usize, PathBuf, bool, String)> = tab
                                    .entries
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, e)| e.is_dir)
                                    .map(|(i, e)| (i, e.path.clone(), e.is_hidden, e.name.clone()))
                                    .collect();
                                Some((seq, dir, dir_entries))
                            } else {
                                None
                            };
                            if let Some((p_path, p_name)) = found_pending {
                                self.pending_inline_rename = None;
                                if matches!(self.config.view_mode, ViewMode::List | ViewMode::Grid)
                                {
                                    self.inline_rename = Some((p_path, p_name));
                                    self.inline_rename_just_opened = true;
                                }
                            } else if !pending_select.is_empty() {
                                let tab = self.find_tab_by_id_mut(tab_id).expect("checked");
                                let mut matched_indices = Vec::new();
                                for p in &pending_select {
                                    if let Some(idx) = tab.entries.iter().position(|e| &e.path == p) {
                                        matched_indices.push(idx);
                                    }
                                }
                                if !matched_indices.is_empty() {
                                    tab.selected_indices.clear();
                                    for idx in matched_indices {
                                        tab.selected_indices.insert(idx);
                                    }
                                    tab.primary_idx = tab.selected_indices.iter().next().copied();
                                }
                            }
                            if let Some((_, ref scan_dir, _)) = folder_plan {
                                if self.pane().git_branch.is_some() {
                                    let dir_bg = scan_dir.clone();
                                    let (tx, rx) = crossbeam_channel::bounded(1);
                                    let ctx_bg = ctx.clone();
                                    std::thread::spawn(move || {
                                        let map = detect_git_statuses(&dir_bg);
                                        let _ = tx.send((dir_bg, map));
                                        ctx_bg.request_repaint();
                                    });
                                    self.git_status_rx = Some(rx);
                                } else {
                                    self.git_statuses.clear();
                                    self.git_status_rx = None;
                                }
                            }
                            if let Some((seq, dir, dir_entries)) = folder_plan {
                                let lang = self.lang;
                                let now = Instant::now();
                                let cache_ttl = Duration::from_secs(90);
                                let mut cached_updates = Vec::new();
                                let mut folders = Vec::new();
                                for (idx, fpath, is_hidden, fname) in dir_entries {
                                    if let Some(&(bytes, ts)) = self.folder_size_cache.get(&fpath)
                                        && now.duration_since(ts) < cache_ttl
                                    {
                                        cached_updates.push((idx, bytes));
                                    } else if (!is_hidden || show_hidden)
                                        && !is_heavy_auto_skip_folder(&fname)
                                    {
                                        folders.push(fpath);
                                    }
                                }
                                if !cached_updates.is_empty()
                                    && let Some(tab) = self.find_tab_by_id_mut(tab_id)
                                {
                                    for (idx, bytes) in cached_updates {
                                        if let Some(entry) = tab.entries.get_mut(idx) {
                                            entry.size_bytes = bytes;
                                            entry.size_label = format_size(bytes, lang);
                                        }
                                    }
                                }
                                if !folders.is_empty() {
                                    self.worker.send(WorkerCommand::ComputeFolderSizes {
                                        tab_id,
                                        request_id: seq,
                                        dir,
                                        folders,
                                    });
                                }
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
                    let now = Instant::now();
                    if self.folder_size_cache.len() > 1000 {
                        self.folder_size_cache.clear();
                    }
                    for (folder_path, bytes) in &sizes {
                        self.folder_size_cache.insert(folder_path.clone(), (*bytes, now));
                    }
                    if let Some(ModalDialog::Properties(props)) = &mut self.modal
                        && props.is_dir
                    {
                        if let Some((_, bytes)) = sizes.iter().find(|(p, _)| *p == props.path) {
                            props.size_bytes = *bytes;
                        }
                    }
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
                    save_global_index(&items);
                    self.global_index_mtime = global_index_mtime();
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
                WorkerEvent::AllHashesComputed { path, result } => {
                    match result {
                        Ok(hashes) => {
                            if let Some(ModalDialog::Checksums {
                                path: mp,
                                hashes: mh,
                                ..
                            }) = &mut self.modal
                                && *mp == path
                            {
                                *mh = Some(hashes);
                            }
                        }
                        Err(e) => self.set_toast(e),
                    }
                }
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

        if let Some(changed_paths) = self.watcher.poll_changes()
            && !self.pane().loading
        {
            if !changed_paths.is_empty() {
                self.invalidate_thumbnail_paths(&changed_paths);
            }
            let id = self.pane().id;
            self.request_scan_by_id(id);
        }

        if let Some(rx) = &self.git_status_rx
            && let Ok((dir, map)) = rx.try_recv()
        {
            if self.pane().current_path == dir {
                self.git_statuses = map;
            }
            self.git_status_rx = None;
        }

        while let Some(ev) = self.tray.try_recv() {
            match ev {
                TrayEvent::ShowWindow => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayEvent::ExitApp => {
                    self.force_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        while let Some(ev) = self.downloads_sorter.try_recv() {
            self.set_toast(self.lang.download_sorted_toast(&ev.file_name, &ev.bucket));
            if let Some(dl_dir) = self.downloads_sorter.downloads_dir().cloned() {
                self.invalidate_thumbnails_in(&dl_dir);
                self.refresh_tabs_at(&dl_dir);
            }
        }

        while let Some(res) = self.thumb_loader.try_recv() {
            if let Some((w, h, rgba)) = res.rgba {
                let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                let name = format!("thumb_{}", res.path.display());
                let tex = ctx.load_texture(name, img, egui::TextureOptions::LINEAR);
                if self.thumb_textures.insert(res.path.clone(), tex).is_none() {
                    self.thumb_order.push_back(res.path);
                }
                while self.thumb_textures.len() > 256 {
                    let Some(oldest) = self.thumb_order.pop_front() else {
                        break;
                    };
                    if self.thumb_textures.remove(&oldest).is_some() {
                        self.thumb_requested.remove(&oldest);
                    }
                }
            }
        }
    }

    fn invalidate_thumbnails_in(&mut self, dir: &Path) {
        self.thumb_textures.retain(|p, _| p.parent() != Some(dir));
        self.thumb_requested.retain(|p| p.parent() != Some(dir));
        self.thumb_order.retain(|p| p.parent() != Some(dir));
    }

    fn invalidate_thumbnail_paths(&mut self, paths: &[PathBuf]) {
        for p in paths {
            self.thumb_textures.remove(p);
            self.thumb_requested.remove(p);
        }
        self.thumb_order.retain(|p| !paths.contains(p));
    }

    fn refresh_tabs_at(&mut self, dir: &Path) {
        let mut ids: Vec<u64> = self
            .tabs
            .iter()
            .filter(|t| t.current_path == dir)
            .map(|t| t.id)
            .collect();
        if let Some(sp) = &self.split_pane
            && sp.current_path == dir
        {
            ids.push(sp.id);
        }
        for id in ids {
            self.request_scan_by_id(id);
        }
    }

    fn queue_needed_thumbnails(&mut self, paths: Vec<PathBuf>) {
        for p in paths {
            if self.thumb_requested.contains(&p) {
                continue;
            }
            if self.thumb_loader.request(p.clone()) {
                self.thumb_requested.insert(p);
            } else {
                break;
            }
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
            let target_dir = self.pane().current_path.clone();
            self.start_paste_or_conflict(dropped, target_dir, false);
        }
    }

    fn move_selection_by(&mut self, ctx: &egui::Context, delta: isize) {
        if self.pane().visible_indices.is_empty() {
            return;
        }
        let len = self.pane().visible_indices.len();
        let next_pos = match self
            .pane()
            .primary_idx
            .and_then(|sel| self.pane().visible_indices.iter().position(|&v| v == sel))
        {
            Some(pos) => (pos as isize + delta).clamp(0, (len - 1) as isize) as usize,
            None => 0,
        };
        let next_idx = self.pane().visible_indices[next_pos];
        self.select_single(ctx, next_idx);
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
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Comma)) {
            self.modal = Some(ModalDialog::Settings);
            return;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::F)) {
            self.open_global_search();
            return;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(egui::Key::T)) {
            if let Some(prev) = self.closed_tabs.pop()
                && prev.is_dir()
            {
                self.open_new_tab(prev);
            }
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

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Backtick)) {
            self.show_terminal = !self.show_terminal;
            return;
        }
        if wants_kb || self.modal.is_some() || self.inline_rename.is_some() {
            return;
        }

        if self.config.vim_mode && !ctx.input(|i| i.modifiers.ctrl || i.modifiers.alt) {
            if ctx.input(|i| i.key_pressed(egui::Key::J)) {
                self.move_selection_by(ctx, 1);
                return;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::K)) {
                self.move_selection_by(ctx, -1);
                return;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::H)) {
                self.go_up();
                return;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::L))
                && let Some(e) = self
                    .pane()
                    .primary_idx
                    .and_then(|i| self.pane().entries.get(i))
                    .cloned()
            {
                self.open_item(e.path, e.is_dir);
                return;
            }
        }

        // Quick type-ahead jump when typing bare printable characters in the file view
        let has_cmd_mod = ctx.input(|i| i.modifiers.ctrl || i.modifiers.alt || i.modifiers.command);
        if !has_cmd_mod {
            let typed: String = ctx.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Text(s) if s.chars().all(|c| c.is_alphanumeric() || c == '_') => {
                            Some(s.as_str())
                        }
                        _ => None,
                    })
                    .collect()
            });
            if !typed.is_empty() {
                if self.type_ahead_at.elapsed() > Duration::from_millis(750) {
                    self.type_ahead_buf.clear();
                }
                self.type_ahead_buf.push_str(&typed.to_lowercase());
                self.type_ahead_at = Instant::now();
                let prefix = self.type_ahead_buf.clone();
                let found = {
                    let tab = self.pane();
                    tab.visible_indices
                        .iter()
                        .copied()
                        .find(|&idx| tab.entries[idx].name_lower.starts_with(&prefix))
                };
                if let Some(idx) = found {
                    self.select_single(ctx, idx);
                }
            }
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
            if ctx.input(|i| i.modifiers.shift) {
                self.trigger_redo();
            } else {
                self.trigger_undo();
            }
            return;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Y)) {
            self.trigger_redo();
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

        let step = if self.config.view_mode == ViewMode::Grid {
            self.grid_cols.max(1) as isize
        } else {
            1
        };
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            self.move_selection_by(ctx, step);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            self.move_selection_by(ctx, -step);
        }
        if self.config.view_mode == ViewMode::Grid {
            if ctx.input(|i| !i.modifiers.alt && !i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowRight))
            {
                self.move_selection_by(ctx, 1);
            }
            if ctx.input(|i| !i.modifiers.alt && !i.modifiers.ctrl && i.key_pressed(egui::Key::ArrowLeft))
            {
                self.move_selection_by(ctx, -1);
            }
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
                if matches!(self.config.view_mode, ViewMode::List | ViewMode::Grid) {
                    self.inline_rename = Some((entry.path, entry.name));
                    self.inline_rename_just_opened = true;
                } else {
                    self.modal = Some(ModalDialog::Rename {
                        target: entry.path,
                        new_name: entry.name,
                    });
                }
            }
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
            let paths = self.selected_paths_in_active_pane();
            self.request_delete_paths(paths);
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
                let toast = self.lang.copied_toast(&label);
                self.set_clipboard(paths, false, toast);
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
                let toast = self.lang.cut_toast(&label);
                self.set_clipboard(paths, true, toast);
            }
        }

        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::V)) {
            self.paste_from_clipboard();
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
            ModalDialog::Conflict {
                sources,
                target_dir,
                is_move,
                conflicts,
            } => {
                let card_frame = Frame::new()
                    .fill(self.theme.bg_app)
                    .stroke(Stroke::new(1.0, self.theme.border))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(22))
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(70),
                    });
                egui::Window::new("file_conflict_modal")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(card_frame)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_width(470.0);
                        let heading = self.lang.conflict_title(conflicts.len());
                        ui.label(
                            RichText::new(heading)
                                .size(18.0)
                                .strong()
                                .color(self.theme.text_primary),
                        );
                        ui.add_space(10.0);

                        if conflicts.len() == 1 {
                            let c = &conflicts[0];
                            let name = c.dest.file_name().unwrap_or_default().to_string_lossy();
                            let src_sz = format_size(c.src_size, self.lang);
                            let dst_sz = format_size(c.dst_size, self.lang);
                            let src_dt = format_modified(c.src_modified, self.lang);
                            let dst_dt = format_modified(c.dst_modified, self.lang);
                            let tail = if src_sz == dst_sz && src_dt == dst_dt {
                                self.lang.conflict_same_desc(&src_sz, &src_dt)
                            } else {
                                self.lang
                                    .conflict_diff_desc(&src_sz, &src_dt, &dst_sz, &dst_dt)
                            };
                            let mut job = egui::text::LayoutJob::default();
                            job.append(
                                name.as_ref(),
                                0.0,
                                egui::TextFormat {
                                    font_id: egui::FontId::proportional(13.5),
                                    color: self.theme.text_primary,
                                    ..Default::default()
                                },
                            );
                            job.append(
                                &tail,
                                0.0,
                                egui::TextFormat {
                                    font_id: egui::FontId::proportional(13.5),
                                    color: self.theme.text_secondary,
                                    ..Default::default()
                                },
                            );
                            ui.label(job);
                        } else {
                            ui.label(
                                RichText::new(self.lang.conflict_multi_desc(conflicts.len()))
                                .size(13.5)
                                .color(self.theme.text_secondary),
                            );
                            ui.add_space(6.0);
                            egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                                for c in conflicts.iter().take(12) {
                                    let name =
                                        c.dest.file_name().unwrap_or_default().to_string_lossy();
                                    ui.label(
                                        RichText::new(format!(
                                            "• {name}  ({} · {})",
                                            format_size(c.src_size, self.lang),
                                            format_modified(c.src_modified, self.lang),
                                        ))
                                        .size(12.0)
                                        .color(self.theme.text_primary),
                                    );
                                }
                            });
                        }

                        ui.add_space(20.0);
                        let acc = self.theme.accent;
                        let acc_luma =
                            0.299 * acc.r() as f32 + 0.587 * acc.g() as f32 + 0.114 * acc.b() as f32;
                        let primary_txt = if acc_luma > 165.0 {
                            Color32::from_rgb(0x14, 0x16, 0x1c)
                        } else {
                            Color32::WHITE
                        };

                        let mut chosen: Option<ConflictPolicy> = None;
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 36.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let keep_btn = egui::Button::new(
                                RichText::new(self.lang.conflict_keep_both())
                                    .size(13.0)
                                    .strong()
                                    .color(primary_txt),
                            )
                            .fill(acc)
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(96.0, 34.0));
                            if ui.add(keep_btn).clicked() {
                                chosen = Some(ConflictPolicy::KeepBoth);
                            }

                            let overwrite_btn = egui::Button::new(
                                RichText::new(self.lang.conflict_overwrite())
                                    .size(13.0)
                                    .strong()
                                    .color(self.theme.text_primary),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, self.theme.border))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(92.0, 34.0));
                            if ui.add(overwrite_btn).clicked() {
                                chosen = Some(ConflictPolicy::Overwrite);
                            }

                            let newer_btn = egui::Button::new(
                                RichText::new(self.lang.conflict_if_newer())
                                    .size(13.0)
                                    .strong()
                                    .color(self.theme.text_primary),
                            )
                            .frame(false)
                            .min_size(Vec2::new(66.0, 34.0));
                            if ui.add(newer_btn).clicked() {
                                chosen = Some(ConflictPolicy::OverwriteIfNewer);
                            }

                            let skip_btn = egui::Button::new(
                                RichText::new(self.lang.conflict_skip())
                                    .size(13.0)
                                    .strong()
                                    .color(self.theme.text_primary),
                            )
                            .frame(false)
                            .min_size(Vec2::new(48.0, 34.0));
                            if ui.add(skip_btn).clicked() {
                                chosen = Some(ConflictPolicy::Skip);
                            }

                            let cancel_btn = egui::Button::new(
                                RichText::new(self.lang.cancel())
                                    .size(13.0)
                                    .color(self.theme.text_secondary),
                            )
                            .frame(false)
                            .min_size(Vec2::new(58.0, 34.0));
                            if ui.add(cancel_btn).clicked()
                                || ui.input(|i| i.key_pressed(egui::Key::Escape))
                            {
                                keep_open = false;
                            }
                        });

                        if let Some(pol) = chosen {
                            self.worker.send(WorkerCommand::PasteWithPolicy {
                                sources: sources.clone(),
                                target_dir: target_dir.clone(),
                                is_move: *is_move,
                                policy: pol,
                            });
                            keep_open = false;
                        }
                    });
            }
            ModalDialog::NewShortcut { target, name } => {
                egui::Window::new(self.lang.new_shortcut_title())
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(360.0);
                        ui.horizontal(|ui| {
                            ui.label("Target:");
                            ui.add(
                                egui::TextEdit::singleline(target)
                                    .hint_text("C:\\path\\to\\app.exe")
                                    .desired_width(ui.available_width()),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("Name:");
                            ui.add(
                                egui::TextEdit::singleline(name)
                                    .desired_width(ui.available_width()),
                            );
                        });
                        ui.add_space(8.0);
                        let valid = !target.trim().is_empty() && !name.trim().is_empty();
                        ui.horizontal(|ui| {
                            if (ui.button(self.lang.save()).clicked()
                                || ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                && valid
                            {
                                let dir = self.pane().current_path.clone();
                                match create_windows_shortcut(&dir, name, target) {
                                    Ok(dest) => {
                                        let created = dest
                                            .file_name()
                                            .map(|n| n.to_string_lossy().into_owned())
                                            .unwrap_or_else(|| name.clone());
                                        self.set_toast(self.lang.created_toast(&created));
                                        let id = self.pane().id;
                                        self.request_scan_by_id(id);
                                    }
                                    Err(e) => self.set_toast(format!("{e}")),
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
            ModalDialog::DownloadRules {
                ext_input,
                folder_input,
            } => {
                egui::Window::new(self.lang.download_rules_menu())
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(360.0);
                        let mut remove_ext = None;
                        for (ext, folder) in &self.config.download_custom_rules {
                            ui.horizontal(|ui| {
                                ui.label(format!(".{ext}  ->  {folder}"));
                                if ui.small_button("×").clicked() {
                                    remove_ext = Some(ext.clone());
                                }
                            });
                        }
                        if let Some(ext) = remove_ext {
                            self.config.download_custom_rules.remove(&ext);
                            self.config.save();
                            self.downloads_sorter
                                .set_custom_rules(self.config.download_custom_rules.clone());
                        }
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(ext_input)
                                    .hint_text("ext (e.g. pdf)")
                                    .desired_width(110.0),
                            );
                            ui.label("->");
                            ui.add(
                                egui::TextEdit::singleline(folder_input)
                                    .hint_text("Subfolder (e.g. PDFs)")
                                    .desired_width(160.0),
                            );
                            let clean_ext = ext_input.trim().trim_start_matches('.').to_ascii_lowercase();
                            let clean_folder = folder_input.trim().trim_matches(['/', '\\']).to_owned();
                            if ui.button("+").clicked()
                                && !clean_ext.is_empty()
                                && !clean_folder.is_empty()
                            {
                                self.config
                                    .download_custom_rules
                                    .insert(clean_ext, clean_folder);
                                self.config.save();
                                self.downloads_sorter
                                    .set_custom_rules(self.config.download_custom_rules.clone());
                                ext_input.clear();
                                folder_input.clear();
                            }
                        });
                        ui.add_space(8.0);
                        if ui.button(self.lang.cancel()).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Escape))
                        {
                            keep_open = false;
                        }
                    });
            }
            ModalDialog::FolderDiff {
                left_label,
                right_label,
                only_left,
                only_right,
                diff_size,
            } => {
                egui::Window::new("Folder Diff (Split View)")
                    .collapsible(false)
                    .resizable(true)
                    .default_width(520.0)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.label(format!("Left:  {left_label}"));
                        ui.label(format!("Right: {right_label}"));
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .max_height(320.0)
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("Only in Left ({}):", only_left.len()))
                                        .strong(),
                                );
                                for n in only_left.iter().take(60) {
                                    ui.label(format!("  - {n}"));
                                }
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(format!("Only in Right ({}):", only_right.len()))
                                        .strong(),
                                );
                                for n in only_right.iter().take(60) {
                                    ui.label(format!("  + {n}"));
                                }
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(format!("Different Size ({}):", diff_size.len()))
                                        .strong(),
                                );
                                for n in diff_size.iter().take(60) {
                                    ui.label(format!("  ~ {n}"));
                                }
                            });
                        ui.add_space(8.0);
                        if ui.button(self.lang.cancel()).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Escape))
                        {
                            keep_open = false;
                        }
                    });
            }
            ModalDialog::NewPinGroup { path, group } => {
                egui::Window::new("New Pinned Group")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(300.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(group)
                                .hint_text("e.g. Work, AE Plugins, Projects")
                                .desired_width(ui.available_width()),
                        );
                        if !resp.has_focus() {
                            resp.request_focus();
                        }
                        let valid = !group.trim().is_empty();
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if (ui.button(self.lang.save()).clicked()
                                || ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                && valid
                            {
                                self.config
                                    .pin_groups
                                    .insert(path.clone(), group.trim().to_owned());
                                self.config.save();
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
            ModalDialog::RenamePinGroup { old_name, new_name } => {
                egui::Window::new("Rename Pinned Group")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(300.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(new_name).desired_width(ui.available_width()),
                        );
                        if !resp.has_focus() {
                            resp.request_focus();
                        }
                        let trimmed = new_name.trim().to_owned();
                        let valid = !trimmed.is_empty();
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if (ui.button(self.lang.save()).clicked()
                                || ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                && valid
                            {
                                for grp in self.config.pin_groups.values_mut() {
                                    if grp == old_name {
                                        *grp = trimmed.clone();
                                    }
                                }
                                if self.config.collapsed_pin_groups.remove(old_name.as_str()) {
                                    self.config.collapsed_pin_groups.insert(trimmed);
                                }
                                self.config.save();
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
            ModalDialog::Settings => {
                let (open, act) = show_settings_modal(
                    ctx,
                    &self.theme,
                    self.lang,
                    &self.config,
                    self.is_admin,
                    self.explorer_ctx_registered,
                    self.startup_registered,
                    &mut self.settings_tab,
                    &mut self.settings_search,
                );
                if !open {
                    keep_open = false;
                    self.settings_search.clear();
                }
                if let Some(act) = act {
                    match act {
                        SettingsAction::SetThemePreset(preset) => {
                            self.config.theme_preset = preset;
                            self.config.dark_mode =
                                preset.mode() == crate::ui::theme::ThemeMode::Dark;
                            self.config.save();
                            self.apply_current_theme(ctx);
                        }
                        SettingsAction::SetAccent(acc) => {
                            self.config.accent = acc;
                            self.config.custom_accent = None;
                            self.config.save();
                            self.apply_current_theme(ctx);
                        }
                        SettingsAction::SetCustomAccent(rgb) => {
                            self.config.custom_accent = Some(rgb);
                            self.config.save();
                            self.apply_current_theme(ctx);
                        }
                        SettingsAction::SetLanguage(new_lang) => {
                            self.set_language(ctx, new_lang);
                        }
                        SettingsAction::SetCompactDensity(compact) => {
                            if self.config.compact_density != compact {
                                self.toggle_density();
                            }
                        }
                        SettingsAction::SetDefaultView(vm) => {
                            self.config.view_mode = vm;
                            self.config.save();
                        }
                        SettingsAction::SetShowHidden(show) => {
                            if self.config.show_hidden != show {
                                self.toggle_hidden_files();
                            }
                        }
                        SettingsAction::SetShowPreview(show) => {
                            self.config.show_preview = show;
                            self.config.save();
                        }
                        SettingsAction::SetDownloadsGroupByDate(group) => {
                            self.config.downloads_group_by_date = group;
                            self.config.save();
                            let dl = dirs::download_dir();
                            for tab in &mut self.tabs {
                                if dl.as_deref() == Some(tab.current_path.as_path()) {
                                    tab.group_by_date = group;
                                }
                            }
                        }
                        SettingsAction::SetVimMode(vim) => {
                            self.config.vim_mode = vim;
                            self.config.save();
                        }
                        SettingsAction::SetSingleClickOpen(enabled) => {
                            self.config.single_click_open = enabled;
                            self.config.save();
                        }
                        SettingsAction::SetConfirmDelete(enabled) => {
                            self.config.confirm_delete = enabled;
                            self.config.save();
                        }
                        SettingsAction::SetConflictMode(mode) => {
                            self.config.conflict_mode = mode;
                            self.config.save();
                        }
                        SettingsAction::SetAutoSortDownloads(enabled) => {
                            self.config.auto_sort_downloads = enabled;
                            self.config.save();
                            self.downloads_sorter.set_enabled(enabled);
                        }
                        SettingsAction::SortDownloadsNow => {
                            if let Some(dl_dir) = self.downloads_sorter.downloads_dir().cloned() {
                                let moved = sort_directory_now(
                                    &dl_dir,
                                    self.lang,
                                    &self.config.download_custom_rules,
                                );
                                self.set_toast(self.lang.downloads_sorted_count_toast(moved.len()));
                                self.invalidate_thumbnails_in(&dl_dir);
                                self.refresh_tabs_at(&dl_dir);
                            }
                        }
                        SettingsAction::OpenDownloadRules => {
                            self.modal = Some(ModalDialog::DownloadRules {
                                ext_input: String::new(),
                                folder_input: String::new(),
                            });
                            return;
                        }
                        SettingsAction::SetExplorerContextMenu(enable) => {
                            match set_explorer_context_registered(enable) {
                                Ok(()) => {
                                    self.explorer_ctx_registered = enable;
                                    self.set_toast(if enable {
                                        "Added \"Open with Endfex\" to Explorer menu"
                                    } else {
                                        "Removed \"Open with Endfex\" from Explorer menu"
                                    });
                                }
                                Err(e) => self.set_toast(format!("{e}")),
                            }
                        }
                        SettingsAction::SetCloseToTray(enable) => {
                            self.config.close_to_tray = enable;
                            self.config.save();
                        }
                        SettingsAction::SetWindowsStartup(enable) => {
                            match set_startup_registered(enable) {
                                Ok(()) => self.startup_registered = enable,
                                Err(e) => self.set_toast(format!("{e}")),
                            }
                        }
                        SettingsAction::RestartAsAdmin => {
                            self.restart_as_admin(ctx);
                        }
                        SettingsAction::RebuildUsnIndex => {
                            match spawn_elevated_index_rebuild() {
                                Ok(()) => {
                                    self.set_toast("Building NTFS USN index in background...")
                                }
                                Err(e) => self.set_toast(format!("{e}")),
                            }
                        }
                        SettingsAction::ClearThumbCache => {
                            let n = clear_disk_thumb_cache();
                            self.thumb_textures.clear();
                            self.thumb_requested.clear();
                            self.thumb_order.clear();
                            self.set_toast(format!("Cleared {n} cached thumbnail(s)"));
                        }
                        SettingsAction::ResetDefaults => {
                            self.config = AppConfig::default();
                            self.config.save();
                            self.apply_current_theme(ctx);
                            self.lang = self.config.resolved_lang();
                            self.set_toast("Settings reset to defaults");
                        }
                    }
                }
            }
            ModalDialog::Checksums {
                path,
                hashes,
                compare_input,
            } => {
                egui::Window::new("File Checksums")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(480.0);
                        ui.label(
                            RichText::new(path.file_name().unwrap_or_default().to_string_lossy())
                                .strong(),
                        );
                        ui.separator();
                        if let Some(h) = hashes {
                            for (lbl, val) in [
                                ("MD5", &h.md5),
                                ("SHA-256", &h.sha256),
                                ("BLAKE3", &h.blake3),
                            ] {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(lbl).strong().size(12.0));
                                    ui.label(RichText::new(val).monospace().size(11.0));
                                    if ui.small_button("Copy").clicked() {
                                        ctx.copy_text(val.clone());
                                        self.set_toast(format!("{lbl} copied"));
                                    }
                                });
                            }
                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label("Compare:");
                                ui.text_edit_singleline(compare_input);
                            });
                            let cmp = compare_input.trim().to_ascii_lowercase();
                            if !cmp.is_empty() {
                                let matched = cmp == h.md5 || cmp == h.sha256 || cmp == h.blake3;
                                if matched {
                                    ui.label(
                                        RichText::new("MATCH")
                                            .strong()
                                            .color(Color32::from_rgb(0x22, 0xc5, 0x5e)),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new("MISMATCH")
                                            .strong()
                                            .color(self.theme.danger),
                                    );
                                }
                            }
                        } else {
                            ui.spinner();
                            ui.label("Computing MD5 / SHA-256 / BLAKE3...");
                        }
                        ui.add_space(8.0);
                        if ui.button(self.lang.close_label()).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Escape))
                        {
                            keep_open = false;
                        }
                    });
            }
            ModalDialog::CreateLink {
                target,
                link_name,
                is_symlink,
            } => {
                egui::Window::new("Create Symlink / Hardlink")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(360.0);
                        ui.label(format!("Target: {}", target.display()));
                        ui.horizontal(|ui| {
                            ui.label("Link name:");
                            ui.text_edit_singleline(link_name);
                        });
                        ui.horizontal(|ui| {
                            ui.radio_value(is_symlink, true, "Symbolic Link");
                            ui.radio_value(is_symlink, false, "Hard Link (files)");
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button(self.lang.save()).clicked()
                                && !link_name.trim().is_empty()
                            {
                                let link_path =
                                    self.pane().current_path.join(link_name.trim());
                                let res = if *is_symlink {
                                    create_symlink(target, &link_path)
                                } else {
                                    create_hardlink(target, &link_path)
                                };
                                match res {
                                    Ok(()) => {
                                        self.set_toast("Link created");
                                        let id = self.pane().id;
                                        self.request_scan_by_id(id);
                                    }
                                    Err(e) => self.set_toast(format!("Link error: {e}")),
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
            ModalDialog::SaveWorkspace { name } => {
                egui::Window::new("Save Workspace")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(300.0);
                        ui.horizontal(|ui| {
                            ui.label("Name:");
                            ui.text_edit_singleline(name);
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button(self.lang.save()).clicked() && !name.trim().is_empty() {
                                let paths: Vec<PathBuf> =
                                    self.tabs.iter().map(|t| t.current_path.clone()).collect();
                                self.config
                                    .workspaces
                                    .insert(name.trim().to_owned(), paths);
                                self.config.save();
                                self.set_toast(format!("Saved workspace '{}'", name.trim()));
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
            ModalDialog::Workspaces => {
                egui::Window::new("Workspaces / Profiles")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_min_width(340.0);
                        if self.config.workspaces.is_empty() {
                            ui.label("No saved workspaces yet.");
                        } else {
                            let names: Vec<String> =
                                self.config.workspaces.keys().cloned().collect();
                            for ws in names {
                                let count = self
                                    .config
                                    .workspaces
                                    .get(&ws)
                                    .map(|v| v.len())
                                    .unwrap_or(0);
                                ui.horizontal(|ui| {
                                    if ui
                                        .button(format!("{ws} ({count} tabs)"))
                                        .clicked()
                                    {
                                        self.apply_workspace(&ws);
                                        keep_open = false;
                                    }
                                    if ui.small_button("Delete").clicked() {
                                        self.config.workspaces.remove(&ws);
                                        self.config.save();
                                    }
                                });
                            }
                        }
                        ui.add_space(8.0);
                        if ui.button(self.lang.close_label()).clicked()
                            || ui.input(|i| i.key_pressed(egui::Key::Escape))
                        {
                            keep_open = false;
                        }
                    });
            }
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
                            ("open_settings", "Settings (Ctrl+,)".to_owned()),
                            ("restart_admin", "Restart as Administrator (Auto-Admin)".to_owned()),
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
                                "toggle_lang" => self.toggle_language(ctx),
                                "open_settings" => {
                                    self.modal = Some(ModalDialog::Settings);
                                    return;
                                }
                                "restart_admin" => self.restart_as_admin(ctx),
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
                                self.request_delete_paths(vec![p]);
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
                    .unwrap_or(self.lang.properties_title())
                    .to_owned();
                let card_frame = Frame::new()
                    .fill(self.theme.bg_app)
                    .stroke(Stroke::new(1.0, self.theme.border))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(22))
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(70),
                    });
                egui::Window::new("file_properties_modal")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(card_frame)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_width(390.0);
                        ui.label(
                            RichText::new(title)
                                .size(17.5)
                                .strong()
                                .color(self.theme.text_primary),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(props.path.to_string_lossy().as_ref())
                                .size(11.5)
                                .color(self.theme.text_muted),
                        );
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);

                        let size_text = if props.is_dir && props.size_bytes == 0 {
                            self.lang.folder_size_computing().to_owned()
                        } else {
                            format!(
                                "{} ({} B)",
                                format_size(props.size_bytes, self.lang),
                                props.size_bytes
                            )
                        };
                        let rows = [
                            (self.lang.col_size(), size_text),
                            (self.lang.created_label(), format_modified(props.created, self.lang)),
                            (self.lang.col_modified(), format_modified(props.modified, self.lang)),
                            (self.lang.accessed_label(), format_modified(props.accessed, self.lang)),
                        ];
                        for (lbl, val) in rows {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(lbl)
                                        .size(12.5)
                                        .color(self.theme.text_secondary),
                                );
                                ui.allocate_ui_with_layout(
                                    Vec2::new(ui.available_width(), 22.0),
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(val)
                                                .size(12.5)
                                                .color(self.theme.text_primary),
                                        );
                                    },
                                );
                            });
                            ui.add_space(4.0);
                        }

                        if !props.is_dir {
                            ui.add_space(4.0);
                            let mut ro = props.readonly;
                            if ui.checkbox(&mut ro, self.lang.readonly_label()).changed()
                                && set_file_readonly(&props.path, ro).is_ok()
                            {
                                props.readonly = ro;
                            }
                        }

                        ui.add_space(16.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 34.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                let close_btn = egui::Button::new(
                                    RichText::new(self.lang.close_label())
                                        .size(13.0)
                                        .strong()
                                        .color(self.theme.text_primary),
                                )
                                .fill(self.theme.bg_surface)
                                .stroke(Stroke::new(1.0, self.theme.border))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(82.0, 32.0));
                                if ui.add(close_btn).clicked()
                                    || ui.input(|i| i.key_pressed(egui::Key::Escape))
                                {
                                    keep_open = false;
                                }
                            },
                        );
                    });
            }
            ModalDialog::ConfirmDelete { paths, refresh_dir } => {
                let card_frame = Frame::new()
                    .fill(self.theme.bg_app)
                    .stroke(Stroke::new(1.0, self.theme.border))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(Margin::same(22))
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 24,
                        spread: 0,
                        color: Color32::from_black_alpha(70),
                    });
                egui::Window::new("confirm_delete_modal")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .frame(card_frame)
                    .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        ui.set_width(410.0);
                        let count = paths.len();
                        let first_name = paths
                            .first()
                            .and_then(|p| p.file_name())
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        ui.label(
                            RichText::new(self.lang.confirm_delete_title(count))
                                .size(17.5)
                                .strong()
                                .color(self.theme.text_primary),
                        );
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(self.lang.confirm_delete_desc(&first_name, count))
                                .size(13.0)
                                .color(self.theme.text_secondary),
                        );
                        ui.add_space(18.0);
                        let acc = self.theme.accent;
                        let acc_luma =
                            0.299 * acc.r() as f32 + 0.587 * acc.g() as f32 + 0.114 * acc.b() as f32;
                        let primary_txt = if acc_luma > 165.0 {
                            Color32::from_rgb(0x14, 0x16, 0x1c)
                        } else {
                            Color32::WHITE
                        };
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), 34.0),
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let del_btn = egui::Button::new(
                                    RichText::new(self.lang.delete_label())
                                        .size(13.0)
                                        .strong()
                                        .color(primary_txt),
                                )
                                .fill(acc)
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(88.0, 32.0));
                                if ui.add(del_btn).clicked()
                                    || ui.input(|i| i.key_pressed(egui::Key::Enter))
                                {
                                    self.worker.send(WorkerCommand::DeleteToTrash {
                                        paths: paths.clone(),
                                        refresh_dir: refresh_dir.clone(),
                                    });
                                    keep_open = false;
                                }

                                let cancel_btn = egui::Button::new(
                                    RichText::new(self.lang.cancel())
                                        .size(13.0)
                                        .color(self.theme.text_secondary),
                                )
                                .frame(false)
                                .min_size(Vec2::new(64.0, 32.0));
                                if ui.add(cancel_btn).clicked()
                                    || ui.input(|i| i.key_pressed(egui::Key::Escape))
                                {
                                    keep_open = false;
                                }
                            },
                        );
                    });
            }
            ModalDialog::Rename { .. }
            | ModalDialog::NewFolder { .. }
            | ModalDialog::NewCustomFile { .. } => {
                let title = match &modal {
                    ModalDialog::Rename { .. } => self.lang.rename_title(),
                    ModalDialog::NewCustomFile { .. } => self.lang.new_custom_file_title(),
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
                            ModalDialog::NewFolder { name }
                            | ModalDialog::NewCustomFile { name } => name,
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
                                        let expected =
                                            unique_destination(&refresh_dir, name.trim());
                                        self.pending_inline_rename = Some(expected);
                                        self.worker.send(WorkerCommand::CreateFolder {
                                            parent: refresh_dir,
                                            name: name.trim().to_owned(),
                                        });
                                    }
                                    ModalDialog::NewCustomFile { name } => {
                                        let trimmed = name.trim();
                                        let file_only = Path::new(trimmed)
                                            .file_name()
                                            .and_then(|n| n.to_str())
                                            .unwrap_or(trimmed);
                                        let target = crate::fs_ops::unique_destination(
                                            &refresh_dir,
                                            file_only,
                                        );
                                        let res = match fs::write(&target, "") {
                                            Err(e)
                                                if e.kind() == std::io::ErrorKind::PermissionDenied =>
                                            {
                                                run_elevated_write_file(&target, b"")
                                            }
                                            other => other,
                                        };
                                        if let Err(e) = res {
                                            self.set_toast(format!("{e}"));
                                        } else {
                                            let created_name = target
                                                .file_name()
                                                .map(|n| n.to_string_lossy().into_owned())
                                                .unwrap_or_else(|| file_only.to_owned());
                                            self.pending_select_paths = vec![target];
                                            self.set_toast(self.lang.created_toast(&created_name));
                                            let id = self.pane().id;
                                            self.request_scan_by_id(id);
                                        }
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
            FileViewAction::MarqueeSelect(indices) => {
                let tab = self.pane_mut();
                tab.selected_indices = indices.into_iter().collect();
                tab.primary_idx = tab.selected_indices.iter().next().copied();
            }
            FileViewAction::ClearSelection => {
                let tab = self.pane_mut();
                tab.selected_indices.clear();
                tab.primary_idx = None;
                self.refresh_preview_for_primary(ctx);
            }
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
                    let default_asc = matches!(
                        col,
                        crate::fs_ops::SortColumn::Name | crate::fs_ops::SortColumn::Kind
                    );
                    tab.sort = SortState {
                        column: col,
                        ascending: default_asc,
                    };
                }
                let s = tab.sort;
                let cur = tab.current_path.clone();
                sort_entries(&mut tab.entries, s);
                tab.rebuild_filter(show_hidden);
                self.config.folder_sorts.insert(cur, s);
                self.config.save();
            }
            FileViewAction::ContextCopy(paths) => {
                let toast = self.lang.copied_toast(&format!("{} item", paths.len()));
                self.set_clipboard(paths, false, toast);
            }
            FileViewAction::ContextCut(paths) => {
                let toast = self.lang.cut_toast(&format!("{} item", paths.len()));
                self.set_clipboard(paths, true, toast);
            }
            FileViewAction::ContextPaste => {
                self.paste_from_clipboard();
            }
            FileViewAction::ContextRename(p, name) => {
                if matches!(self.config.view_mode, ViewMode::List | ViewMode::Grid) {
                    self.inline_rename = Some((p, name));
                    self.inline_rename_just_opened = true;
                } else {
                    self.modal = Some(ModalDialog::Rename {
                        target: p,
                        new_name: name,
                    });
                }
            }
            FileViewAction::CommitInlineRename(target, new_name) => {
                self.inline_rename = None;
                if let Some(parent) = target.parent() {
                    let to = parent.join(new_name.trim());
                    if to != target {
                        let refresh_dir = self.pane().current_path.clone();
                        self.undo_stack.push(UndoAction::Rename {
                            from: target.clone(),
                            to: to.clone(),
                        });
                        self.worker.send(WorkerCommand::Rename {
                            from: target,
                            to,
                            refresh_dir,
                        });
                    }
                }
            }
            FileViewAction::CancelInlineRename => {
                self.inline_rename = None;
            }
            FileViewAction::ContextOpenWith(p) => {
                #[cfg(windows)]
                {
                    let _ = std::process::Command::new("rundll32.exe")
                        .args(["shell32.dll,OpenAs_RunDLL", &p.to_string_lossy()])
                        .spawn();
                }
                #[cfg(not(windows))]
                {
                    let _ = opener::open(&p);
                }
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
                self.request_delete_paths(paths);
            }
            FileViewAction::ContextNewFolder => {
                self.modal = Some(ModalDialog::NewFolder {
                    name: self.lang.default_new_folder().to_owned(),
                });
            }
            FileViewAction::ContextNewShortcut => {
                self.modal = Some(ModalDialog::NewShortcut {
                    target: String::new(),
                    name: "New Shortcut".to_owned(),
                });
            }
            FileViewAction::ContextNewFromTemplate(idx) => {
                self.create_template_in_active_dir(idx);
            }
            FileViewAction::ContextNewCustomFile => {
                self.modal = Some(ModalDialog::NewCustomFile {
                    name: self.lang.default_new_custom_file().to_owned(),
                });
            }
            FileViewAction::ContextOpenCurrentTerminal => {
                let p = self.pane().current_path.clone();
                self.open_in_terminal(&p);
            }
            FileViewAction::ContextCurrentProperties => {
                let p = self.pane().current_path.clone();
                self.open_properties_for(&p);
            }
            FileViewAction::ContextCopyPath(p) => {
                ctx.copy_text(p.to_string_lossy().into_owned());
                self.set_toast(self.lang.path_copied_toast());
            }
            FileViewAction::ContextCopyName(name) => {
                ctx.copy_text(name);
                self.set_toast("Name copied");
            }
            FileViewAction::ContextConvertImages(paths, fmt) => {
                let mut ok = 0usize;
                for p in paths {
                    if convert_image_format(&p, fmt).is_ok() {
                        ok += 1;
                    }
                }
                self.set_toast(format!("Converted {ok} image(s) to {}", fmt.to_uppercase()));
                let id = self.pane().id;
                self.request_scan_by_id(id);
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
            FileViewAction::ContextSetFolderColor(paths, col) => {
                for p in paths {
                    match &col {
                        Some(k) => {
                            self.config.folder_colors.insert(p, k.clone());
                        }
                        None => {
                            self.config.folder_colors.remove(&p);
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
            FileViewAction::ContextExtractSingleZip(entry_name) => {
                if let Some(zip_path) = self.pane().virtual_zip.clone() {
                    let target_dir = zip_path
                        .parent()
                        .unwrap_or(&self.pane().current_path)
                        .to_path_buf();
                    self.worker.send(WorkerCommand::ExtractZipEntry {
                        zip_path,
                        entry_name,
                        target_dir,
                    });
                }
            }
            FileViewAction::ContextComputeHashes(p) => {
                self.open_checksums_for(p);
            }
            FileViewAction::ContextCreateLink(p) => {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("link")
                    .to_owned();
                self.modal = Some(ModalDialog::CreateLink {
                    target: p,
                    link_name: format!("{name}_link"),
                    is_symlink: true,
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
        if self.config.close_to_tray
            && !self.force_quit
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        let cur_win = ctx.content_rect().size();
        if cur_win.x >= 760.0
            && cur_win.y >= 480.0
            && ((cur_win.x - self.config.window_width).abs() > 16.0
                || (cur_win.y - self.config.window_height).abs() > 16.0)
        {
            self.config.window_width = cur_win.x;
            self.config.window_height = cur_win.y;
            self.config.save();
        }
        if let Some(rx) = &self.new_templates_rx
            && let Ok(list) = rx.try_recv()
        {
            self.new_templates = list;
            self.new_templates_rx = None;
        }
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
                        TabBarAction::Duplicate(idx) => {
                            if let Some(path) = self.tabs.get(idx).map(|t| t.current_path.clone()) {
                                self.open_new_tab(path);
                            }
                        }
                        TabBarAction::Reorder(from, to) => {
                            if from < self.tabs.len() && to < self.tabs.len() && from != to {
                                let moved = self.tabs.remove(from);
                                self.tabs.insert(to, moved);
                                if self.active_tab == from {
                                    self.active_tab = to;
                                } else if from < self.active_tab && self.active_tab <= to {
                                    self.active_tab -= 1;
                                } else if to <= self.active_tab && self.active_tab < from {
                                    self.active_tab += 1;
                                }
                                self.save_tab_session();
                            }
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
                    let can_up = tab.virtual_zip.is_some() || tab.current_path.parent().is_some();
                    let act = show_topbar(
                        ui,
                        &self.theme,
                        lang,
                        tab.virtual_zip.as_deref().unwrap_or(&tab.current_path),
                        &tab.history_back,
                        &tab.history_forward,
                        can_up,
                        tab.editing_path,
                        &mut tab.path_input,
                        &mut tab.search_query,
                        &mut focus_search,
                        &mut self.internal_drag,
                    );
                    (act, tab.id, tab.current_path.clone())
                };
                self.focus_search = focus_search;

                if let Some(act) = act {
                    match act {
                        TopbarAction::DropInto {
                            sources,
                            target_dir,
                        } => {
                            let is_copy = ctx.input(|i| i.modifiers.ctrl);
                            self.execute_drop_into(sources, target_dir, is_copy);
                        }
                        TopbarAction::Back => self.go_back(),
                        TopbarAction::Forward => self.go_forward(),
                        TopbarAction::JumpBack(i) => self.jump_back_to(i),
                        TopbarAction::JumpForward(i) => self.jump_forward_to(i),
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
                let has_cb = self.clipboard.is_some() || has_clipboard_files();
                let sort = self.pane().sort;
                let group_by_date = self.pane().group_by_date;
                let type_filter = self.pane().type_filter;
                let is_project_dir = self.pane().entries.iter().any(|e| {
                    e.name.eq_ignore_ascii_case("Cargo.toml")
                        || e.name.eq_ignore_ascii_case("package.json")
                        || e.name.to_ascii_lowercase().ends_with(".aep")
                });
                if let Some(act) = show_command_bar(
                    ui,
                    &self.theme,
                    self.lang,
                    has_sel,
                    has_cb,
                    sort,
                    group_by_date,
                    self.config.view_mode,
                    self.config.resolved_density(),
                    self.split_pane.is_some(),
                    self.config.show_preview,
                    type_filter,
                    self.config.show_hidden,
                    is_project_dir,
                    &self.new_templates,
                ) {
                    match act {
                        CommandBarAction::NewFolder => {
                            self.modal = Some(ModalDialog::NewFolder {
                                name: self.lang.default_new_folder().to_owned(),
                            });
                        }
                        CommandBarAction::NewShortcut => {
                            self.modal = Some(ModalDialog::NewShortcut {
                                target: String::new(),
                                name: "New Shortcut".to_owned(),
                            });
                        }
                        CommandBarAction::NewFromTemplate(idx) => {
                            self.create_template_in_active_dir(idx);
                        }
                        CommandBarAction::NewCustomFile => {
                            self.modal = Some(ModalDialog::NewCustomFile {
                                name: self.lang.default_new_custom_file().to_owned(),
                            });
                        }
                        CommandBarAction::Cut => {
                            let paths = self.selected_paths_in_active_pane();
                            if !paths.is_empty() {
                                let toast = self.lang.cut_toast(&format!("{} item", paths.len()));
                                self.set_clipboard(paths, true, toast);
                            }
                        }
                        CommandBarAction::Copy => {
                            let paths = self.selected_paths_in_active_pane();
                            if !paths.is_empty() {
                                let toast = self.lang.copied_toast(&format!("{} item", paths.len()));
                                self.set_clipboard(paths, false, toast);
                            }
                        }
                        CommandBarAction::Paste => {
                            self.paste_from_clipboard();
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
                                if matches!(self.config.view_mode, ViewMode::List | ViewMode::Grid) {
                                    self.inline_rename = Some((entry.path, entry.name));
                                    self.inline_rename_just_opened = true;
                                } else {
                                    self.modal = Some(ModalDialog::Rename {
                                        target: entry.path,
                                        new_name: entry.name,
                                    });
                                }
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
                            self.request_delete_paths(paths);
                        }
                        CommandBarAction::SetSort(col, asc) => {
                            let tab = self.pane_mut();
                            tab.sort = SortState {
                                column: col,
                                ascending: asc,
                            };
                            let s = tab.sort;
                            let cur = tab.current_path.clone();
                            sort_entries(&mut tab.entries, s);
                            tab.rebuild_filter(show_hidden);
                            self.config.folder_sorts.insert(cur, s);
                            self.config.save();
                        }
                        CommandBarAction::ToggleGroupByDate => {
                            let tab = self.pane_mut();
                            tab.group_by_date = !tab.group_by_date;
                        }
                        CommandBarAction::SetView(vm) => {
                            if vm == ViewMode::Treemap {
                                self.trigger_folder_sizes();
                            }
                            let cur = self.pane().current_path.clone();
                            self.config.folder_view_modes.insert(cur, vm);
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
                        CommandBarAction::Redo => self.trigger_redo(),
                        CommandBarAction::SaveWorkspace => {
                            self.modal = Some(ModalDialog::SaveWorkspace {
                                name: "Workspace 1".to_owned(),
                            });
                        }
                        CommandBarAction::ManageWorkspaces => {
                            self.modal = Some(ModalDialog::Workspaces);
                        }
                        CommandBarAction::CreateLink => {
                            if let Some(entry) = self
                                .pane()
                                .primary_idx
                                .and_then(|i| self.pane().entries.get(i))
                                .cloned()
                            {
                                self.modal = Some(ModalDialog::CreateLink {
                                    target: entry.path,
                                    link_name: format!("{}_link", entry.name),
                                    is_symlink: true,
                                });
                            }
                        }
                        CommandBarAction::CommandPalette => {
                            self.modal = Some(ModalDialog::CommandPalette {
                                query: String::new(),
                                selected: 0,
                            });
                        }
                        CommandBarAction::OpenSettings => {
                            self.modal = Some(ModalDialog::Settings);
                        }
                        CommandBarAction::RestartAsAdmin => {
                            self.restart_as_admin(&ctx);
                        }
                        CommandBarAction::MinimizeToTray => {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                        }
                        CommandBarAction::ToggleTerminalPanel => {
                            self.show_terminal = !self.show_terminal;
                        }
                        CommandBarAction::ToggleVimMode => {
                            self.config.vim_mode = !self.config.vim_mode;
                            self.config.save();
                            let msg = if self.config.vim_mode {
                                "Vim navigation: ON (j/k/h/l)"
                            } else {
                                "Vim navigation: OFF"
                            };
                            self.set_toast(msg);
                        }
                        CommandBarAction::RebuildUsnIndex => {
                            match spawn_elevated_index_rebuild() {
                                Ok(()) => self.set_toast("Building NTFS USN index in background..."),
                                Err(e) => self.set_toast(format!("{e}")),
                            }
                        }
                        CommandBarAction::SaveCurrentSearch => {
                            let q = self.pane().search_query.trim().to_owned();
                            if q.is_empty() {
                                self.set_toast("Type a search query first");
                            } else {
                                self.config.saved_searches.push((q.clone(), q));
                                self.config.save();
                                self.set_toast("Saved search to sidebar");
                            }
                        }
                        CommandBarAction::OrganizeScreenshots => {
                            if let Some(pic) = dirs::picture_dir() {
                                let ss_dir = pic.join("Screenshots");
                                let target = if ss_dir.is_dir() { ss_dir } else { pic };
                                let count = organize_screenshots_by_month(&target);
                                self.set_toast(format!("Organized {count} screenshot(s)"));
                                self.refresh_tabs_at(&target);
                            }
                        }
                        CommandBarAction::OpenProjectCode => {
                            let dir = self.pane().current_path.clone();
                            #[cfg(windows)]
                            {
                                let _ = std::process::Command::new("cmd")
                                    .args(["/C", "code", "."])
                                    .current_dir(&dir)
                                    .spawn();
                            }
                            #[cfg(not(windows))]
                            {
                                let _ = std::process::Command::new("code").arg(&dir).spawn();
                            }
                        }
                        CommandBarAction::CompareSplitPanes => {
                            if let Some(right) = &self.split_pane {
                                let left = &self.tabs[self.active_tab];
                                let lmap: HashMap<&str, u64> = left
                                    .entries
                                    .iter()
                                    .map(|e| (e.name.as_str(), e.size_bytes))
                                    .collect();
                                let rmap: HashMap<&str, u64> = right
                                    .entries
                                    .iter()
                                    .map(|e| (e.name.as_str(), e.size_bytes))
                                    .collect();
                                let mut only_left: Vec<String> = lmap
                                    .keys()
                                    .filter(|k| !rmap.contains_key(**k))
                                    .map(|s| (*s).to_owned())
                                    .collect();
                                let mut only_right: Vec<String> = rmap
                                    .keys()
                                    .filter(|k| !lmap.contains_key(**k))
                                    .map(|s| (*s).to_owned())
                                    .collect();
                                let mut diff_size: Vec<String> = lmap
                                    .iter()
                                    .filter_map(|(k, lv)| {
                                        rmap.get(k)
                                            .filter(|rv| *rv != lv)
                                            .map(|_| (*k).to_owned())
                                    })
                                    .collect();
                                only_left.sort();
                                only_right.sort();
                                diff_size.sort();
                                self.modal = Some(ModalDialog::FolderDiff {
                                    left_label: left.current_path.to_string_lossy().into_owned(),
                                    right_label: right.current_path.to_string_lossy().into_owned(),
                                    only_left,
                                    only_right,
                                    diff_size,
                                });
                            } else {
                                self.set_toast("Open Split View (Ctrl+Shift+S) first");
                            }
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
                    &self.config.pin_groups,
                    &self.config.collapsed_pin_groups,
                    &self.disks,
                    active_disk,
                    &cur_path,
                    self.config.auto_sort_downloads,
                    &self.config.saved_searches,
                    &mut self.internal_drag,
                ) {
                    match act {
                        SidebarAction::ApplySavedSearch(q) => {
                            let show_hidden = self.config.show_hidden;
                            let tab = self.pane_mut();
                            tab.search_query = q;
                            tab.rebuild_filter(show_hidden);
                        }
                        SidebarAction::RemoveSavedSearch(idx) => {
                            if idx < self.config.saved_searches.len() {
                                self.config.saved_searches.remove(idx);
                                self.config.save();
                            }
                        }
                        SidebarAction::Navigate(target) => self.navigate_to(target, true),
                        SidebarAction::Unpin(target) => {
                            self.config.custom_pins.retain(|x| x != &target);
                            self.config.pin_groups.remove(&target);
                            self.config.save();
                        }
                        SidebarAction::TogglePinGroup(grp) => {
                            if !self.config.collapsed_pin_groups.remove(&grp) {
                                self.config.collapsed_pin_groups.insert(grp);
                            }
                            self.config.save();
                        }
                        SidebarAction::SetPinGroup(path, grp) => {
                            match grp {
                                Some(g) => {
                                    self.config.pin_groups.insert(path, g);
                                }
                                None => {
                                    self.config.pin_groups.remove(&path);
                                }
                            }
                            self.config.save();
                        }
                        SidebarAction::PromptNewPinGroup(path) => {
                            self.modal = Some(ModalDialog::NewPinGroup {
                                path,
                                group: String::new(),
                            });
                        }
                        SidebarAction::PromptRenamePinGroup(old_name) => {
                            self.modal = Some(ModalDialog::RenamePinGroup {
                                new_name: old_name.clone(),
                                old_name,
                            });
                        }
                        SidebarAction::UngroupPinGroup(grp_name) => {
                            self.config.pin_groups.retain(|_, v| v != &grp_name);
                            self.config.collapsed_pin_groups.remove(&grp_name);
                            self.config.save();
                        }
                        SidebarAction::MovePin(path, delta) => {
                            if let Some(pos) = self.config.custom_pins.iter().position(|p| p == &path) {
                                let new_pos = (pos as isize + delta)
                                    .clamp(0, self.config.custom_pins.len().saturating_sub(1) as isize)
                                    as usize;
                                if new_pos != pos {
                                    self.config.custom_pins.swap(pos, new_pos);
                                    self.config.save();
                                }
                            }
                        }
                        SidebarAction::FilterTag(key) => self.show_tagged_virtual_view(&key),
                        SidebarAction::ToggleAutoSortDownloads => {
                            self.config.auto_sort_downloads = !self.config.auto_sort_downloads;
                            self.config.save();
                            self.downloads_sorter
                                .set_enabled(self.config.auto_sort_downloads);
                            self.set_toast(
                                self.lang
                                    .auto_sort_downloads_label(self.config.auto_sort_downloads),
                            );
                        }
                        SidebarAction::SortDownloadsNow => {
                            if let Some(dl_dir) = self.downloads_sorter.downloads_dir().cloned() {
                                let moved = sort_directory_now(
                                    &dl_dir,
                                    self.lang,
                                    &self.config.download_custom_rules,
                                );
                                self.set_toast(self.lang.downloads_sorted_count_toast(moved.len()));
                                self.invalidate_thumbnails_in(&dl_dir);
                                self.refresh_tabs_at(&dl_dir);
                            }
                        }
                        SidebarAction::EditDownloadRules => {
                            self.modal = Some(ModalDialog::DownloadRules {
                                ext_input: String::new(),
                                folder_input: String::new(),
                            });
                        }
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
                            PreviewAction::ComputeAllHashes(p) => {
                                self.open_checksums_for(p);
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
            let has_cb = self.clipboard.is_some() || has_clipboard_files();
            let view_mode = self.config.view_mode;
            let density = self.config.resolved_density();

            if view_mode == ViewMode::Treemap {
                let tab = self.pane();
                if let Some(TreemapAction::Open(p, is_dir)) =
                    show_treemap(ui, &self.theme, &tab.entries, &tab.visible_indices)
                {
                    self.open_item(p, is_dir);
                }
            } else if view_mode == ViewMode::Tree {
                let tab = match self.active_pane {
                    ActivePane::Secondary if self.split_pane.is_some() => {
                        self.split_pane.as_ref().expect("checked")
                    }
                    _ => &self.tabs[self.active_tab],
                };
                if let Some(act) = show_tree_view(
                    ui,
                    &self.theme,
                    self.lang,
                    &tab.entries,
                    &tab.visible_indices,
                    &tab.selected_indices,
                    &mut self.expanded_dirs,
                    &mut self.tree_cache,
                    tab.sort,
                    show_hidden,
                ) {
                    self.handle_tree_miller_action(&ctx, act);
                }
            } else if view_mode == ViewMode::Miller {
                let tab = match self.active_pane {
                    ActivePane::Secondary if self.split_pane.is_some() => {
                        self.split_pane.as_ref().expect("checked")
                    }
                    _ => &self.tabs[self.active_tab],
                };
                if let Some(act) = show_miller_view(
                    ui,
                    &self.theme,
                    self.lang,
                    &tab.current_path,
                    &tab.entries,
                    &tab.visible_indices,
                    tab.primary_idx,
                    &mut self.tree_cache,
                    tab.sort,
                    show_hidden,
                ) {
                    self.handle_tree_miller_action(&ctx, act);
                }
            } else {
                let mut needed_thumbs = Vec::new();
                if self.split_pane.is_some() {
                let total_w = ui.available_width();
                let pane_w = ((total_w - 10.0) * 0.5).max(160.0);
                let pane_h = ui.available_height();

                let mut primary_act = None;
                let mut secondary_act = None;
                let mut clicked_pane = None;

                ui.horizontal_top(|ui| {
                    let p_stroke = if self.active_pane == ActivePane::Primary {
                        Stroke::new(1.0, self.theme.accent.linear_multiply(0.5))
                    } else {
                        Stroke::new(1.0, self.theme.border)
                    };
                    ui.allocate_ui_with_layout(
                        Vec2::new(pane_w, pane_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            Frame::new()
                                .stroke(p_stroke)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(4))
                                .show(ui, |ui| {
                                    ui.set_width(pane_w - 10.0);
                                    ui.set_height(pane_h - 10.0);
                                    let tab = &mut self.tabs[self.active_tab];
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
                                        &self.config.folder_colors,
                                        tab.sort,
                                        tab.loading,
                                        tab.error_message.as_deref(),
                                        has_cb,
                                        tab.virtual_zip.is_some(),
                                        tab.group_by_date,
                                        &mut tab.collapsed_groups,
                                        &mut self.internal_drag,
                                        &mut self.marquee_start,
                                        &mut self.inline_rename,
                                        &mut self.inline_rename_just_opened,
                                        &self.new_templates,
                                        &self.thumb_textures,
                                        &self.thumb_requested,
                                        &mut needed_thumbs,
                                        &self.git_statuses,
                                        self.config.single_click_open,
                                        &mut self.grid_cols,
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
                        },
                    );

                    let s_stroke = if self.active_pane == ActivePane::Secondary {
                        Stroke::new(1.0, self.theme.accent.linear_multiply(0.5))
                    } else {
                        Stroke::new(1.0, self.theme.border)
                    };
                    ui.allocate_ui_with_layout(
                        Vec2::new(pane_w, pane_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            Frame::new()
                                .stroke(s_stroke)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(4))
                                .show(ui, |ui| {
                                    ui.set_width(pane_w - 10.0);
                                    ui.set_height(pane_h - 10.0);
                                    if let Some(tab) = &mut self.split_pane {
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
                                            &self.config.folder_colors,
                                            tab.sort,
                                            tab.loading,
                                            tab.error_message.as_deref(),
                                            has_cb,
                                            tab.virtual_zip.is_some(),
                                            tab.group_by_date,
                                            &mut tab.collapsed_groups,
                                            &mut self.internal_drag,
                                            &mut self.marquee_start,
                                            &mut self.inline_rename,
                                            &mut self.inline_rename_just_opened,
                                            &self.new_templates,
                                            &self.thumb_textures,
                                            &self.thumb_requested,
                                            &mut needed_thumbs,
                                            &self.git_statuses,
                                            self.config.single_click_open,
                                            &mut self.grid_cols,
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
                        },
                    );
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
                let tab = &mut self.tabs[self.active_tab];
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
                        &self.config.folder_colors,
                        tab.sort,
                        tab.loading,
                        tab.error_message.as_deref(),
                        has_cb,
                        tab.virtual_zip.is_some(),
                        tab.group_by_date,
                        &mut tab.collapsed_groups,
                        &mut self.internal_drag,
                        &mut self.marquee_start,
                        &mut self.inline_rename,
                        &mut self.inline_rename_just_opened,
                        &self.new_templates,
                        &self.thumb_textures,
                        &self.thumb_requested,
                        &mut needed_thumbs,
                        &self.git_statuses,
                        self.config.single_click_open,
                        &mut self.grid_cols,
                    );
                    if let Some(act) = act {
                        self.handle_file_view_action(&ctx, act, ActivePane::Primary);
                    }
                }
                if !needed_thumbs.is_empty() {
                    self.queue_needed_thumbnails(needed_thumbs);
                }
            }
            }
        });

        if self.config.list_col_widths != self.col_widths && !ctx.input(|i| i.pointer.primary_down()) {
            self.config.list_col_widths = self.col_widths;
            self.config.save();
        }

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
            if ctx.input(|i| i.pointer.primary_down())
                && let Some(pos) = ctx.pointer_latest_pos()
                && !ctx.content_rect().contains(pos)
            {
                if let Some(srcs) = self.internal_drag.take() {
                    start_external_file_drag(&srcs);
                }
            } else if ctx.input(|i| i.pointer.any_released()) {
                self.internal_drag = None;
            }
        }

        let tp = self.worker.transfer_progress();
        if tp.active {
            egui::Window::new(if tp.is_move { "Moving..." } else { "Copying..." })
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::RIGHT_BOTTOM, [-16.0, -32.0])
                .show(&ctx, |ui| {
                    ui.set_min_width(280.0);
                    ui.label(
                        RichText::new(format!(
                            "{} ({}/{})",
                            tp.current_file, tp.done_items, tp.total_items
                        ))
                        .size(12.0),
                    );
                    let frac = if tp.total_bytes > 0 {
                        (tp.done_bytes as f32 / tp.total_bytes as f32).clamp(0.0, 1.0)
                    } else if tp.total_items > 0 {
                        (tp.done_items as f32 / tp.total_items as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let elapsed = tp.started_at.elapsed().as_secs_f64().max(0.1);
                    let mb_s = (tp.done_bytes as f64 / (1024.0 * 1024.0)) / elapsed;
                    ui.add(egui::ProgressBar::new(frac).text(format!("{mb_s:.1} MB/s")));
                    ui.add_space(4.0);
                    if ui.button(self.lang.cancel()).clicked() {
                        self.worker.cancel_transfer();
                    }
                });
        }

        if self.show_terminal {
            let term_frame = Frame::new()
                .fill(self.theme.bg_surface)
                .inner_margin(Margin::symmetric(10, 6));
            egui::Panel::bottom("inline_terminal_panel")
                .frame(term_frame)
                .resizable(true)
                .default_size(140.0)
                .size_range(90.0..=320.0)
                .show_separator_line(true)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Shell ({})", self.pane().current_path.display()))
                                .size(11.5)
                                .strong(),
                        );
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.terminal_input)
                                .hint_text("Enter command and press Enter...")
                                .desired_width((ui.available_width() - 60.0).max(120.0)),
                        );
                        if resp.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            && !self.terminal_input.trim().is_empty()
                        {
                            let cmd_text = self.terminal_input.trim().to_owned();
                            let cwd = self.pane().current_path.clone();
                            let mut cmd = std::process::Command::new("powershell");
                            cmd.args(["-NoProfile", "-Command", &cmd_text])
                                .current_dir(&cwd);
                            #[cfg(windows)]
                            {
                                use std::os::windows::process::CommandExt;
                                cmd.creation_flags(0x0800_0000);
                            }
                            match cmd.output() {
                                Ok(out) => {
                                    let stdout = String::from_utf8_lossy(&out.stdout);
                                    let stderr = String::from_utf8_lossy(&out.stderr);
                                    self.terminal_output = format!("> {cmd_text}\n{stdout}{stderr}");
                                }
                                Err(e) => {
                                    self.terminal_output = format!("> {cmd_text}\nError: {e}");
                                }
                            }
                            self.terminal_input.clear();
                            resp.request_focus();
                        }
                        if ui.small_button("×").clicked() {
                            self.show_terminal = false;
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("inline_terminal_out")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&self.terminal_output)
                                    .monospace()
                                    .size(11.0)
                                    .color(self.theme.text_secondary),
                            );
                        });
                });
        }

        self.show_modal(&ctx);
    }
}
