use crate::config::{Density, ViewMode};
use crate::fs_ops::{DateGroup, FileEntry, SortColumn, SortState, classify_date_group};
use crate::i18n::Lang;
use crate::shell_new::NewTemplate;
use crate::ui::icons::{draw_file_kind_icon, draw_folder_outline};
use crate::ui::sidebar::tag_color;
use crate::ui::theme::AppTheme;
use eframe::egui::{self, Color32, CornerRadius, FontId, RichText, Sense, Stroke, StrokeKind, Vec2, pos2};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

pub enum FileViewAction {
    SelectSingle(usize),
    SelectToggle(usize),
    SelectRange(usize),
    MarqueeSelect(Vec<usize>),
    ClearSelection,
    Open(PathBuf, bool),
    OpenInNewTab(PathBuf),
    ChangeSort(SortColumn),
    ContextCopy(Vec<PathBuf>),
    ContextCut(Vec<PathBuf>),
    ContextPaste,
    ContextRename(PathBuf, String),
    CommitInlineRename(PathBuf, String),
    CancelInlineRename,
    ContextOpenWith(PathBuf),
    ContextBulkRename(Vec<PathBuf>),
    ContextDelete(Vec<PathBuf>),
    ContextNewFolder,
    ContextNewShortcut,
    ContextNewFromTemplate(usize),
    ContextNewCustomFile,
    ContextOpenCurrentTerminal,
    ContextCurrentProperties,
    ContextCopyPath(PathBuf),
    ContextCopyName(String),
    ContextConvertImages(Vec<PathBuf>, &'static str),
    ContextOpenTerminal(PathBuf),
    ContextPinSidebar(PathBuf, bool),
    ContextCompressZip(Vec<PathBuf>),
    ContextExtractZip(PathBuf),
    ContextExtractSingleZip(String),
    ContextComputeHashes(PathBuf),
    ContextCreateLink(PathBuf),
    ContextProperties(PathBuf),
    ContextSetTag(Vec<PathBuf>, Option<String>),
    ContextSetFolderColor(Vec<PathBuf>, Option<String>),
    QuickLook(usize),
    DropInto {
        sources: Vec<PathBuf>,
        target_dir: PathBuf,
    },
    Refresh,
}

#[allow(clippy::too_many_arguments)]
pub fn show_file_view(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    view_mode: ViewMode,
    density: Density,
    col_widths: &mut [f32; 3],
    entries: &[FileEntry],
    visible_indices: &[usize],
    selected_indices: &BTreeSet<usize>,
    custom_pins: &[PathBuf],
    file_tags: &BTreeMap<PathBuf, String>,
    folder_colors: &BTreeMap<PathBuf, String>,
    sort: SortState,
    loading: bool,
    error: Option<&str>,
    has_clipboard: bool,
    in_virtual_zip: bool,
    group_by_date: bool,
    collapsed_groups: &mut BTreeSet<DateGroup>,
    internal_drag: &mut Option<Vec<PathBuf>>,
    marquee_start: &mut Option<egui::Pos2>,
    inline_rename: &mut Option<(PathBuf, String)>,
    inline_rename_just_opened: &mut bool,
    new_templates: &[NewTemplate],
    thumbnails: &HashMap<PathBuf, egui::TextureHandle>,
    thumb_requested: &HashSet<PathBuf>,
    needed_thumbs: &mut Vec<PathBuf>,
    git_statuses: &HashMap<PathBuf, char>,
    single_click_open: bool,
    grid_cols: &mut usize,
) -> Option<FileViewAction> {
    let mut action = None;
    let avail_w = ui.available_width();

    if view_mode == ViewMode::List {
        let col_mod_w = col_widths[0];
        let col_size_w = col_widths[1];
        let col_kind_w = col_widths[2];
        let col_name_w = (avail_w - col_kind_w - col_size_w - col_mod_w - 38.0).max(140.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(12.0);
            if header_cell(ui, theme, lang.col_name(), col_name_w, SortColumn::Name, sort) {
                action = Some(FileViewAction::ChangeSort(SortColumn::Name));
            }
            col_divider(ui, theme, &mut col_widths[0], -1.0, 75.0..=260.0);
            if header_cell(ui, theme, lang.col_modified(), col_mod_w, SortColumn::Modified, sort) {
                action = Some(FileViewAction::ChangeSort(SortColumn::Modified));
            }
            col_pair_divider(ui, theme, col_widths, 0, 1, 75.0..=260.0, 65.0..=220.0);
            if header_cell(ui, theme, lang.col_size(), col_size_w, SortColumn::Size, sort) {
                action = Some(FileViewAction::ChangeSort(SortColumn::Size));
            }
            col_pair_divider(ui, theme, col_widths, 1, 2, 65.0..=220.0, 65.0..=200.0);
            if header_cell(ui, theme, lang.col_kind(), col_kind_w, SortColumn::Kind, sort) {
                action = Some(FileViewAction::ChangeSort(SortColumn::Kind));
            }
        });
        ui.add_space(2.0);
        ui.separator();
    }

    if let Some(err) = error {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(err).color(theme.danger).size(13.5));
            ui.add_space(8.0);
            if ui.button(lang.reload()).clicked() {
                action = Some(FileViewAction::Refresh);
            }
        });
        return action;
    }

    if loading && entries.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.spinner();
            ui.add_space(6.0);
            ui.label(RichText::new(lang.loading_folder()).color(theme.text_secondary));
        });
        return action;
    }

    let pane_rect = ui.available_rect_before_wrap();
    let bg_interact_rect = egui::Rect::from_min_max(
        pane_rect.min,
        pos2((pane_rect.right() - 14.0).max(pane_rect.left() + 10.0), pane_rect.bottom()),
    );

    if visible_indices.is_empty() {
        ui.add_space(32.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(lang.empty_folder())
                    .color(theme.text_muted)
                    .size(13.5),
            );
        });
        let bg_resp = ui.interact(
            bg_interact_rect,
            ui.scope_id().with("empty_folder_bg_ctx"),
            Sense::click(),
        );
        if !in_virtual_zip {
            show_empty_space_context_menu(
                &bg_resp,
                theme,
                lang,
                has_clipboard,
                new_templates,
                &mut action,
            );
        }
        return action;
    }

    let mut any_item_hovered = false;
    let track_rects = marquee_start.is_some();
    let mut item_rects: Vec<(usize, egui::Rect)> = Vec::new();

    match view_mode {
        ViewMode::List => {
            show_list_rows(
                ui,
                theme,
                lang,
                density,
                col_widths,
                entries,
                visible_indices,
                selected_indices,
                custom_pins,
                file_tags,
                folder_colors,
                has_clipboard,
                in_virtual_zip,
                sort,
                group_by_date,
                collapsed_groups,
                internal_drag,
                avail_w,
                inline_rename,
                inline_rename_just_opened,
                thumbnails,
                thumb_requested,
                needed_thumbs,
                git_statuses,
                &mut any_item_hovered,
                &mut item_rects,
                track_rects,
                single_click_open,
                &mut action,
            );
        }
        ViewMode::Grid => {
            show_grid_rows(
                ui,
                theme,
                lang,
                entries,
                visible_indices,
                selected_indices,
                custom_pins,
                file_tags,
                folder_colors,
                has_clipboard,
                in_virtual_zip,
                internal_drag,
                avail_w,
                inline_rename,
                inline_rename_just_opened,
                thumbnails,
                thumb_requested,
                needed_thumbs,
                git_statuses,
                &mut any_item_hovered,
                &mut item_rects,
                track_rects,
                single_click_open,
                grid_cols,
                &mut action,
            );
        }
        ViewMode::Tree | ViewMode::Miller | ViewMode::Treemap => {}
    }

    // Marquee (rubber-band) selection & empty-space context menu
    if matches!(view_mode, ViewMode::List | ViewMode::Grid) {
        let pointer_pos = ui.input(|i| i.pointer.interact_pos());
        let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
        let primary_down = ui.input(|i| i.pointer.primary_down());

        if primary_pressed
            && !any_item_hovered
            && internal_drag.is_none()
            && let Some(pos) = pointer_pos
            && bg_interact_rect.contains(pos)
        {
            *marquee_start = Some(pos);
        }

        if let Some(start) = *marquee_start {
            if primary_down {
                if let Some(cur) = pointer_pos {
                    if start.distance(cur) > 4.0 {
                        let sel_rect = egui::Rect::from_two_pos(start, cur);
                        ui.painter().with_clip_rect(bg_interact_rect).rect_filled(
                            sel_rect,
                            CornerRadius::same(3),
                            theme.accent.linear_multiply(0.18),
                        );
                        ui.painter().with_clip_rect(bg_interact_rect).rect_stroke(
                            sel_rect,
                            CornerRadius::same(3),
                            Stroke::new(1.2, theme.accent),
                            StrokeKind::Inside,
                        );
                        let hits: Vec<usize> = item_rects
                            .iter()
                            .filter(|(_, r)| r.intersects(sel_rect))
                            .map(|(idx, _)| *idx)
                            .collect();
                        action = Some(FileViewAction::MarqueeSelect(hits));
                    }
                }
            } else {
                if let Some(cur) = pointer_pos
                    && start.distance(cur) <= 4.0
                    && !ui.input(|i| i.modifiers.ctrl || i.modifiers.shift)
                    && action.is_none()
                {
                    action = Some(FileViewAction::ClearSelection);
                }
                *marquee_start = None;
            }
        }

        if !any_item_hovered && !in_virtual_zip {
            let bg_resp = ui.interact(
                bg_interact_rect,
                ui.scope_id().with("pane_empty_bg_ctx"),
                Sense::click(),
            );
            show_empty_space_context_menu(
                &bg_resp,
                theme,
                lang,
                has_clipboard,
                new_templates,
                &mut action,
            );
        }
    }

    action
}

#[derive(Clone, Copy)]
enum ListRow {
    GroupHeader(DateGroup, usize),
    Item(usize),
}

#[allow(clippy::too_many_arguments)]
fn show_list_rows(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    density: Density,
    col_widths: &[f32; 3],
    entries: &[FileEntry],
    visible_indices: &[usize],
    selected_indices: &BTreeSet<usize>,
    custom_pins: &[PathBuf],
    file_tags: &BTreeMap<PathBuf, String>,
    folder_colors: &BTreeMap<PathBuf, String>,
    has_clipboard: bool,
    in_virtual_zip: bool,
    sort: SortState,
    group_by_date: bool,
    collapsed_groups: &mut BTreeSet<DateGroup>,
    internal_drag: &mut Option<Vec<PathBuf>>,
    avail_w: f32,
    inline_rename: &mut Option<(PathBuf, String)>,
    inline_rename_just_opened: &mut bool,
    thumbnails: &HashMap<PathBuf, egui::TextureHandle>,
    thumb_requested: &HashSet<PathBuf>,
    needed_thumbs: &mut Vec<PathBuf>,
    git_statuses: &HashMap<PathBuf, char>,
    any_item_hovered: &mut bool,
    item_rects: &mut Vec<(usize, egui::Rect)>,
    track_rects: bool,
    single_click_open: bool,
    action: &mut Option<FileViewAction>,
) {
    let col_mod_w = col_widths[0];
    let col_size_w = col_widths[1];
    let col_kind_w = col_widths[2];
    let col_name_w = (avail_w - col_kind_w - col_size_w - col_mod_w - 38.0).max(140.0);
    let max_size = visible_indices
        .iter()
        .map(|&i| entries[i].size_bytes)
        .max()
        .unwrap_or(0);

    let grouped_rows: Option<Vec<ListRow>> = if group_by_date {
        const GROUPS: [DateGroup; 6] = [
            DateGroup::Today,
            DateGroup::Yesterday,
            DateGroup::EarlierThisWeek,
            DateGroup::EarlierThisMonth,
            DateGroup::LastMonth,
            DateGroup::Older,
        ];
        let mut buckets: [Vec<usize>; 6] = Default::default();
        for &idx in visible_indices {
            let b_idx = match classify_date_group(entries[idx].modified) {
                DateGroup::Today => 0,
                DateGroup::Yesterday => 1,
                DateGroup::EarlierThisWeek => 2,
                DateGroup::EarlierThisMonth => 3,
                DateGroup::LastMonth => 4,
                DateGroup::Older => 5,
            };
            buckets[b_idx].push(idx);
        }
        let mut out = Vec::with_capacity(visible_indices.len() + 6);
        let reverse_groups = sort.column == SortColumn::Modified && sort.ascending;
        for step in 0..6 {
            let i = if reverse_groups { 5 - step } else { step };
            if buckets[i].is_empty() {
                continue;
            }
            let grp = GROUPS[i];
            let count = buckets[i].len();
            out.push(ListRow::GroupHeader(grp, count));
            if !collapsed_groups.contains(&grp) {
                for &idx in &buckets[i] {
                    out.push(ListRow::Item(idx));
                }
            }
        }
        Some(out)
    } else {
        None
    };

    let total_rows = grouped_rows
        .as_ref()
        .map_or(visible_indices.len(), Vec::len);
    let row_height = match density {
        Density::Compact => 26.0,
        Density::Comfortable => 36.0,
    };
    egui::ScrollArea::vertical()
        .id_salt("file_table_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_height, total_rows, |ui, row_range| {
            for row_pos in row_range {
                let row = match &grouped_rows {
                    Some(r) => r[row_pos],
                    None => ListRow::Item(visible_indices[row_pos]),
                };
                let entry_idx = match row {
                    ListRow::GroupHeader(grp, count) => {
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), row_height),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(6), theme.bg_hover);
                        }
                        let collapsed = collapsed_groups.contains(&grp);
                        let chev = if collapsed { "▸" } else { "▾" };
                        let title = format!("{chev}  {} ({count})", grp.label(lang));
                        let galley = ui.painter().layout_no_wrap(
                            title,
                            FontId::proportional(13.0),
                            theme.text_primary,
                        );
                        let tw = galley.size().x;
                        ui.painter().galley(
                            pos2(rect.left() + 10.0, rect.center().y - galley.size().y * 0.5),
                            galley,
                            theme.text_primary,
                        );
                        let line_start = rect.left() + 20.0 + tw;
                        if line_start < rect.right() - 12.0 {
                            ui.painter().line_segment(
                                [
                                    pos2(line_start, rect.center().y),
                                    pos2(rect.right() - 10.0, rect.center().y),
                                ],
                                egui::Stroke::new(0.8, theme.border),
                            );
                        }
                        if resp.clicked() {
                            if collapsed {
                                collapsed_groups.remove(&grp);
                            } else {
                                collapsed_groups.insert(grp);
                            }
                        }
                        continue;
                    }
                    ListRow::Item(idx) => idx,
                };
                let entry = &entries[entry_idx];
                let is_selected = selected_indices.contains(&entry_idx);

                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), row_height),
                    Sense::click_and_drag(),
                );
                if track_rects {
                    item_rects.push((entry_idx, rect));
                }
                if resp.hovered() {
                    *any_item_hovered = true;
                }

                if is_selected {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), theme.bg_selected);
                } else if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), theme.bg_hover);
                }

                let thumb_sz = if matches!(density, Density::Compact) {
                    20.0
                } else {
                    26.0
                };
                let thumb_rect = egui::Rect::from_center_size(
                    pos2(rect.left() + 24.0, rect.center().y),
                    Vec2::splat(thumb_sz),
                );
                let icon_rect = egui::Rect::from_center_size(
                    pos2(rect.left() + 24.0, rect.center().y),
                    Vec2::splat(17.0),
                );
                draw_thumbnail_or_icon(
                    ui,
                    thumb_rect,
                    icon_rect,
                    entry,
                    theme,
                    1.4,
                    thumbnails,
                    thumb_requested,
                    needed_thumbs,
                    folder_colors,
                );

                let font = FontId::proportional(13.0);
                let mut name_x = rect.left() + 44.0;
                if let Some(tag) = file_tags.get(&entry.path) {
                    ui.painter().circle_filled(
                        pos2(name_x + 4.0, rect.center().y),
                        3.5,
                        tag_color(tag),
                    );
                    name_x += 12.0;
                }
                let max_name = (col_name_w - (name_x - rect.left()) - 6.0).max(40.0);
                let name_color = if entry.is_broken_symlink {
                    theme.danger
                } else if entry.is_hidden {
                    theme.text_muted
                } else {
                    theme.text_primary
                };
                let display_name = if entry.is_broken_symlink {
                    format!("{} [Broken Link]", entry.name)
                } else if entry.is_symlink {
                    format!("{} ->", entry.name)
                } else {
                    entry.name.clone()
                };
                let is_inline_editing = inline_rename
                    .as_ref()
                    .is_some_and(|(p, _)| p == &entry.path);
                if is_inline_editing {
                    if let Some((target_path, edit_buf)) = inline_rename.as_mut() {
                        let edit_rect = egui::Rect::from_min_size(
                            pos2(name_x, rect.center().y - 10.0),
                            Vec2::new(max_name, 20.0),
                        );
                        let resp_edit = ui.put(
                            edit_rect,
                            egui::TextEdit::singleline(edit_buf).desired_width(max_name),
                        );
                        if *inline_rename_just_opened {
                            resp_edit.request_focus();
                            *inline_rename_just_opened = false;
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !edit_buf.trim().is_empty()
                        {
                            *action = Some(FileViewAction::CommitInlineRename(
                                target_path.clone(),
                                edit_buf.trim().to_owned(),
                            ));
                        } else if ui.input(|i| i.key_pressed(egui::Key::Escape))
                            || resp_edit.lost_focus()
                        {
                            *action = Some(FileViewAction::CancelInlineRename);
                        }
                    }
                } else {
                    let mut job = egui::text::LayoutJob::simple_singleline(
                        display_name,
                        font.clone(),
                        name_color,
                    );
                    job.wrap = egui::text::TextWrapping::truncate_at_width(max_name);
                    let name_galley = ui.painter().layout_job(job);
                    let nw = name_galley.size().x;
                    let name_clip = egui::Rect::from_min_max(
                        pos2(name_x, rect.top()),
                        pos2(rect.left() + col_name_w - 4.0, rect.bottom()),
                    );
                    ui.painter().with_clip_rect(name_clip).galley(
                        pos2(name_x, rect.center().y - name_galley.size().y * 0.5),
                        name_galley,
                        name_color,
                    );
                    if let Some(&st) = git_statuses.get(&entry.path) {
                        let col = match st {
                            '?' => theme.folder_outline,
                            'A' => theme.accent,
                            'D' => theme.danger,
                            _ => theme.text_muted,
                        };
                        ui.painter().text(
                            pos2((name_x + nw + 10.0).min(rect.left() + col_name_w - 8.0), rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            st.to_string(),
                            FontId::monospace(10.5),
                            col,
                        );
                    }
                }

                let mut x = rect.left() + 12.0 + col_name_w;
                draw_cell_text(
                    ui,
                    &entry.modified_label,
                    x,
                    col_mod_w,
                    rect.center().y,
                    theme.text_secondary,
                    &font,
                );
                x += col_mod_w;
                if max_size > 0 && entry.size_bytes > 0 {
                    let ratio = (entry.size_bytes as f64 / max_size as f64).clamp(0.03, 1.0) as f32;
                    let bar_rect = egui::Rect::from_min_size(
                        pos2(x + 4.0, rect.center().y - 9.0),
                        Vec2::new((col_size_w - 10.0).max(8.0) * ratio, 18.0),
                    );
                    ui.painter().rect_filled(
                        bar_rect,
                        CornerRadius::same(4),
                        theme.accent.linear_multiply(0.16),
                    );
                }
                draw_cell_text(
                    ui,
                    &entry.size_label,
                    x,
                    col_size_w,
                    rect.center().y,
                    theme.text_secondary,
                    &font,
                );
                x += col_size_w;
                draw_cell_text(
                    ui,
                    entry.kind.label(lang),
                    x,
                    col_kind_w,
                    rect.center().y,
                    theme.text_secondary,
                    &font,
                );

                // Hover Quick-Actions on the right edge of the row
                if resp.hovered() {
                    let ql_rect = egui::Rect::from_center_size(
                        pos2(rect.right() - 42.0, rect.center().y),
                        Vec2::new(22.0, 20.0),
                    );
                    let cp_rect = egui::Rect::from_center_size(
                        pos2(rect.right() - 18.0, rect.center().y),
                        Vec2::new(22.0, 20.0),
                    );
                    let ql_hov = ui.rect_contains_pointer(ql_rect);
                    let cp_hov = ui.rect_contains_pointer(cp_rect);
                    ui.painter().rect_filled(
                        ql_rect,
                        CornerRadius::same(4),
                        if ql_hov { theme.bg_selected } else { theme.bg_surface },
                    );
                    ui.painter().rect_filled(
                        cp_rect,
                        CornerRadius::same(4),
                        if cp_hov { theme.bg_selected } else { theme.bg_surface },
                    );
                    ui.painter().text(
                        ql_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Q",
                        FontId::proportional(10.5),
                        theme.text_primary,
                    );
                    ui.painter().text(
                        cp_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "C",
                        FontId::proportional(10.5),
                        theme.text_primary,
                    );
                    if resp.clicked() && ql_hov {
                        *action = Some(FileViewAction::QuickLook(entry_idx));
                        continue;
                    }
                    if resp.clicked() && cp_hov {
                        *action = Some(FileViewAction::ContextCopyPath(entry.path.clone()));
                        continue;
                    }
                }

                if !is_selected {
                    ui.painter().line_segment(
                        [
                            pos2(rect.left() + 10.0, rect.bottom()),
                            pos2(rect.right() - 10.0, rect.bottom()),
                        ],
                        egui::Stroke::new(0.5, theme.border.linear_multiply(0.45)),
                    );
                }

                handle_item_interaction(
                    ui,
                    &resp,
                    rect,
                    entry_idx,
                    entry,
                    entries,
                    selected_indices,
                    custom_pins,
                    file_tags,
                    has_clipboard,
                    in_virtual_zip,
                    internal_drag,
                    single_click_open,
                    lang,
                    theme,
                    action,
                );
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn show_grid_rows(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    entries: &[FileEntry],
    visible_indices: &[usize],
    selected_indices: &BTreeSet<usize>,
    custom_pins: &[PathBuf],
    file_tags: &BTreeMap<PathBuf, String>,
    folder_colors: &BTreeMap<PathBuf, String>,
    has_clipboard: bool,
    in_virtual_zip: bool,
    internal_drag: &mut Option<Vec<PathBuf>>,
    avail_w: f32,
    inline_rename: &mut Option<(PathBuf, String)>,
    inline_rename_just_opened: &mut bool,
    thumbnails: &HashMap<PathBuf, egui::TextureHandle>,
    thumb_requested: &HashSet<PathBuf>,
    needed_thumbs: &mut Vec<PathBuf>,
    _git_statuses: &HashMap<PathBuf, char>,
    any_item_hovered: &mut bool,
    item_rects: &mut Vec<(usize, egui::Rect)>,
    track_rects: bool,
    single_click_open: bool,
    grid_cols: &mut usize,
    action: &mut Option<FileViewAction>,
) {
    let cell_w = 114.0;
    let cell_h = 108.0;
    let cols = ((avail_w / (cell_w + 8.0)).floor() as usize).max(2);
    *grid_cols = cols;
    let num_rows = visible_indices.len().div_ceil(cols);

    egui::ScrollArea::vertical()
        .id_salt("file_grid_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, cell_h, num_rows, |ui, row_range| {
            for row in row_range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let start = row * cols;
                    let end = (start + cols).min(visible_indices.len());
                    for &entry_idx in &visible_indices[start..end] {
                        let entry = &entries[entry_idx];
                        let is_selected = selected_indices.contains(&entry_idx);
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(cell_w, cell_h),
                            Sense::click_and_drag(),
                        );
                        if track_rects {
                            item_rects.push((entry_idx, rect));
                        }
                        if resp.hovered() {
                            *any_item_hovered = true;
                        }
                        if is_selected {
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(10), theme.bg_selected);
                        } else if resp.hovered() {
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(10), theme.bg_hover);
                        }

                        let thumb_rect = egui::Rect::from_center_size(
                            pos2(rect.center().x, rect.top() + 36.0),
                            Vec2::new(84.0, 52.0),
                        );
                        let icon_rect = egui::Rect::from_center_size(
                            pos2(rect.center().x, rect.top() + 38.0),
                            Vec2::splat(42.0),
                        );
                        draw_thumbnail_or_icon(
                            ui,
                            thumb_rect,
                            icon_rect,
                            entry,
                            theme,
                            1.8,
                            thumbnails,
                            thumb_requested,
                            needed_thumbs,
                            folder_colors,
                        );

                        let name_color = if entry.is_hidden {
                            theme.text_muted
                        } else {
                            theme.text_primary
                        };
                        let is_inline_editing = inline_rename
                            .as_ref()
                            .is_some_and(|(p, _)| p == &entry.path);
                        if is_inline_editing {
                            if let Some((target_path, edit_buf)) = inline_rename.as_mut() {
                                let edit_rect = egui::Rect::from_min_size(
                                    pos2(rect.left() + 6.0, rect.top() + 66.0),
                                    Vec2::new(cell_w - 12.0, 22.0),
                                );
                                let resp_edit = ui.put(
                                    edit_rect,
                                    egui::TextEdit::singleline(edit_buf)
                                        .desired_width(cell_w - 12.0),
                                );
                                if *inline_rename_just_opened {
                                    resp_edit.request_focus();
                                    *inline_rename_just_opened = false;
                                }
                                if ui.input(|i| i.key_pressed(egui::Key::Enter))
                                    && !edit_buf.trim().is_empty()
                                {
                                    *action = Some(FileViewAction::CommitInlineRename(
                                        target_path.clone(),
                                        edit_buf.trim().to_owned(),
                                    ));
                                } else if ui.input(|i| i.key_pressed(egui::Key::Escape))
                                    || resp_edit.lost_focus()
                                {
                                    *action = Some(FileViewAction::CancelInlineRename);
                                }
                            }
                        } else {
                            let galley = ui.painter().layout(
                                entry.name.clone(),
                                FontId::proportional(12.0),
                                name_color,
                                cell_w - 14.0,
                            );
                            let gx = (rect.center().x - galley.size().x * 0.5)
                                .max(rect.left() + 7.0);
                            let clip = rect.shrink2(egui::vec2(5.0, 4.0));
                            ui.painter().with_clip_rect(clip).galley(
                                pos2(gx, rect.top() + 68.0),
                                galley,
                                name_color,
                            );
                        }

                        handle_item_interaction(
                            ui,
                            &resp,
                            rect,
                            entry_idx,
                            entry,
                            entries,
                            selected_indices,
                            custom_pins,
                            file_tags,
                            has_clipboard,
                            in_virtual_zip,
                            internal_drag,
                            single_click_open,
                            lang,
                            theme,
                            action,
                        );
                    }
                });
            }
        });
}

fn show_empty_space_context_menu(
    resp: &egui::Response,
    theme: &AppTheme,
    lang: Lang,
    has_clipboard: bool,
    new_templates: &[NewTemplate],
    action: &mut Option<FileViewAction>,
) {
    resp.context_menu(|ui| {
        ui.set_min_width(240.0);
        if ctx_menu_row(
            ui,
            theme,
            CtxIcon::NewFolder,
            lang.new_folder_ctx(),
            Some("Ctrl+Shift+N"),
            true,
            false,
            false,
        )
        .clicked()
        {
            *action = Some(FileViewAction::ContextNewFolder);
            ui.close();
        }
        let new_lbl = match lang {
            Lang::Id => "  +   File / Pintasan Baru",
            Lang::Ja => "  +   新規ファイル / ショートカット",
            Lang::Ko => "  +   새 파일 / 바로 가기",
            Lang::Zh => "  +   新建文件 / 快捷方式",
            Lang::Es => "  +   Nuevo archivo / Acceso",
            Lang::Fr => "  +   Nouveau fichier / Raccourci",
            Lang::De => "  +   Neue Datei / Verknüpfung",
            _ => "  +   New File / Shortcut",
        };
        ui.menu_button(new_lbl, |ui| {
            if ui.button(lang.new_shortcut_menu()).clicked() {
                *action = Some(FileViewAction::ContextNewShortcut);
                ui.close();
            }
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("ctx_new_templates_scroll")
                .max_height(320.0)
                .show(ui, |ui| {
                    for (idx, tmpl) in new_templates.iter().enumerate() {
                        if ui.button(&tmpl.label).clicked() {
                            *action = Some(FileViewAction::ContextNewFromTemplate(idx));
                            ui.close();
                        }
                    }
                });
            ui.separator();
            if ui.button(lang.new_custom_file_menu()).clicked() {
                *action = Some(FileViewAction::ContextNewCustomFile);
                ui.close();
            }
        });

        ui.separator();
        let paste_clicked = ui
            .add_enabled_ui(has_clipboard, |ui| {
                ctx_menu_row(
                    ui,
                    theme,
                    CtxIcon::Paste,
                    lang.paste_ctx(),
                    Some("Ctrl+V"),
                    false,
                    false,
                    false,
                )
            })
            .inner
            .clicked();
        if paste_clicked && has_clipboard {
            *action = Some(FileViewAction::ContextPaste);
            ui.close();
        }
        let refresh_lbl = match lang {
            Lang::Id => "Muat Ulang",
            Lang::Ja => "最新の情報に更新",
            Lang::Ko => "새로 고침",
            Lang::Zh => "刷新",
            Lang::Es => "Actualizar",
            Lang::Fr => "Actualiser",
            Lang::De => "Aktualisieren",
            _ => "Refresh",
        };
        if ctx_menu_row(
            ui,
            theme,
            CtxIcon::Open,
            refresh_lbl,
            Some("F5"),
            false,
            false,
            false,
        )
        .clicked()
        {
            *action = Some(FileViewAction::Refresh);
            ui.close();
        }
        let sort_lbl = match lang {
            Lang::Id => "  ↕   Urutkan",
            Lang::Ja => "  ↕   並べ替え",
            Lang::Ko => "  ↕   정렬 기준",
            Lang::Zh => "  ↕   排序方式",
            Lang::Es => "  ↕   Ordenar por",
            Lang::Fr => "  ↕   Trier par",
            Lang::De => "  ↕   Sortieren nach",
            _ => "  ↕   Sort by",
        };
        ui.menu_button(sort_lbl, |ui| {
            for (col, label) in [
                (SortColumn::Name, lang.col_name()),
                (SortColumn::Modified, lang.col_modified()),
                (SortColumn::Size, lang.col_size()),
                (SortColumn::Kind, lang.col_kind()),
            ] {
                if ui.button(label).clicked() {
                    *action = Some(FileViewAction::ChangeSort(col));
                    ui.close();
                }
            }
        });
        ui.separator();
        if ctx_menu_row(
            ui,
            theme,
            CtxIcon::Terminal,
            lang.open_in_terminal(),
            None,
            false,
            false,
            false,
        )
        .clicked()
        {
            *action = Some(FileViewAction::ContextOpenCurrentTerminal);
            ui.close();
        }
        if ctx_menu_row(
            ui,
            theme,
            CtxIcon::Info,
            lang.properties_label(),
            Some("Alt+Enter"),
            false,
            false,
            false,
        )
        .clicked()
        {
            *action = Some(FileViewAction::ContextCurrentProperties);
            ui.close();
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_thumbnail_or_icon(
    ui: &egui::Ui,
    thumb_rect: egui::Rect,
    icon_rect: egui::Rect,
    entry: &FileEntry,
    theme: &AppTheme,
    stroke_width: f32,
    thumbnails: &HashMap<PathBuf, egui::TextureHandle>,
    thumb_requested: &HashSet<PathBuf>,
    needed_thumbs: &mut Vec<PathBuf>,
    folder_colors: &BTreeMap<PathBuf, String>,
) {
    if entry.is_dir
        && let Some(col_key) = folder_colors.get(&entry.path)
    {
        let col = match col_key.as_str() {
            "blue" => crate::ui::theme::pastel::SKY_BLUE.stroke,
            "pink" => crate::ui::theme::pastel::PINK.stroke,
            "teal" => crate::ui::theme::pastel::TEAL.stroke,
            "peach" => crate::ui::theme::pastel::PEACH.stroke,
            "lavender" => crate::ui::theme::pastel::LAVENDER.stroke,
            _ => theme.folder_outline,
        };
        draw_folder_outline(ui.painter(), icon_rect, col);
        return;
    }
    if let Some(tex) = thumbnails.get(&entry.path) {
        let tex_size = tex.resolution_vec2();
        if tex_size.x > 0.0 && tex_size.y > 0.0 {
            let scale = (thumb_rect.width() / tex_size.x).min(thumb_rect.height() / tex_size.y);
            let fit = egui::Rect::from_center_size(thumb_rect.center(), tex_size * scale);
            ui.painter().image(
                tex.id(),
                fit,
                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            ui.painter().rect_stroke(
                fit,
                CornerRadius::same(3),
                Stroke::new(0.6, theme.border),
                StrokeKind::Inside,
            );
            return;
        }
    } else if !entry.is_dir && !thumb_requested.contains(&entry.path) {
        needed_thumbs.push(entry.path.clone());
    }
    draw_file_kind_icon(ui.painter(), icon_rect, entry.kind, theme, stroke_width);
}

#[allow(clippy::too_many_arguments)]
fn handle_item_interaction(
    ui: &egui::Ui,
    resp: &egui::Response,
    rect: egui::Rect,
    entry_idx: usize,
    entry: &FileEntry,
    entries: &[FileEntry],
    selected_indices: &BTreeSet<usize>,
    custom_pins: &[PathBuf],
    file_tags: &BTreeMap<PathBuf, String>,
    has_clipboard: bool,
    in_virtual_zip: bool,
    internal_drag: &mut Option<Vec<PathBuf>>,
    single_click_open: bool,
    lang: Lang,
    theme: &AppTheme,
    action: &mut Option<FileViewAction>,
) {
    let collect_targets = || -> Vec<PathBuf> {
        if selected_indices.contains(&entry_idx) && selected_indices.len() > 1 {
            selected_indices
                .iter()
                .filter_map(|&i| entries.get(i).map(|e| e.path.clone()))
                .collect()
        } else {
            vec![entry.path.clone()]
        }
    };

    if resp.drag_started_by(egui::PointerButton::Primary) {
        *internal_drag = Some(collect_targets());
    }

    if let Some(drag_sources) = internal_drag.as_ref()
        && entry.is_dir
        && !drag_sources.contains(&entry.path)
        && ui.rect_contains_pointer(rect)
    {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(8),
            Stroke::new(1.5, theme.accent),
            StrokeKind::Inside,
        );
        if ui.input(|i| i.pointer.any_released()) {
            *action = Some(FileViewAction::DropInto {
                sources: drag_sources.clone(),
                target_dir: entry.path.clone(),
            });
            *internal_drag = None;
        }
    }

    if resp.clicked() {
        let (ctrl, shift) = ui.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
        if shift {
            *action = Some(FileViewAction::SelectRange(entry_idx));
        } else if ctrl {
            *action = Some(FileViewAction::SelectToggle(entry_idx));
        } else if single_click_open {
            *action = Some(FileViewAction::Open(entry.path.clone(), entry.is_dir));
        } else {
            *action = Some(FileViewAction::SelectSingle(entry_idx));
        }
    }
    if resp.double_clicked() && !single_click_open {
        *action = Some(FileViewAction::Open(entry.path.clone(), entry.is_dir));
    }
    if resp.middle_clicked() && entry.is_dir {
        *action = Some(FileViewAction::OpenInNewTab(entry.path.clone()));
    }

    let is_archive = !entry.is_dir
        && entry
            .path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| {
                matches!(
                    e.to_ascii_lowercase().as_str(),
                    "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "7z" | "rar"
                )
            });
    let is_pinned = custom_pins.contains(&entry.path);

    resp.context_menu(|ui| {
        if in_virtual_zip {
            if !entry.is_dir && ui.button("Extract This File").clicked() {
                *action = Some(FileViewAction::ContextExtractSingleZip(entry.name.clone()));
                ui.close();
            }
            return;
        }
        let targets = collect_targets();
        ui.set_min_width(276.0);
        ui.set_max_width(276.0);
        ui.spacing_mut().item_spacing.y = 3.0;

        // 1. Header card: extension/folder badge + filename + metadata
        ui.horizontal(|ui| {
            let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
            ui.painter()
                .rect_filled(badge_rect, CornerRadius::same(8), theme.bg_hover);
            if entry.is_dir {
                let ic = egui::Rect::from_center_size(badge_rect.center(), Vec2::splat(18.0));
                draw_folder_outline(ui.painter(), ic, theme.folder_outline);
            } else {
                let ext_lbl = entry
                    .path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| format!(".{}", e.to_ascii_lowercase()))
                    .unwrap_or_else(|| "file".to_owned());
                ui.painter().text(
                    badge_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    ext_lbl,
                    FontId::proportional(10.5),
                    theme.accent,
                );
            }
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let title = if targets.len() > 1 {
                    format!("{} items selected", targets.len())
                } else {
                    entry.name.clone()
                };
                let mut job = egui::text::LayoutJob::simple_singleline(
                    title,
                    FontId::proportional(13.0),
                    theme.text_primary,
                );
                job.wrap = egui::text::TextWrapping::truncate_at_width(214.0);
                let g = ui.painter().layout_job(job);
                let (t_rect, _) = ui.allocate_exact_size(Vec2::new(214.0, 17.0), Sense::hover());
                ui.painter()
                    .galley(pos2(t_rect.left(), t_rect.top()), g, theme.text_primary);
                let sub = format!(
                    "{} · {} · {}",
                    entry.kind.label(lang),
                    entry.size_label,
                    entry.modified_label
                );
                ui.label(
                    RichText::new(sub)
                        .size(11.0)
                        .color(theme.text_secondary),
                );
            });
        });

        ui.add_space(4.0);

        // 2. Quick-action tile row: Copy, Cut, Paste, Rename
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let tile_w = 64.5;
            if ctx_quick_tile(ui, theme, CtxIcon::Copy, "Copy", true, tile_w).clicked() {
                *action = Some(FileViewAction::ContextCopy(targets.clone()));
                ui.close();
            }
            if ctx_quick_tile(ui, theme, CtxIcon::Cut, "Cut", true, tile_w).clicked() {
                *action = Some(FileViewAction::ContextCut(targets.clone()));
                ui.close();
            }
            if ctx_quick_tile(ui, theme, CtxIcon::Paste, "Paste", has_clipboard, tile_w).clicked()
                && has_clipboard
            {
                *action = Some(FileViewAction::ContextPaste);
                ui.close();
            }
            let ren_lbl = if targets.len() > 1 { "Bulk" } else { "Rename" };
            if ctx_quick_tile(ui, theme, CtxIcon::Rename, ren_lbl, true, tile_w).clicked() {
                if targets.len() > 1 {
                    *action = Some(FileViewAction::ContextBulkRename(targets.clone()));
                } else {
                    *action = Some(FileViewAction::ContextRename(
                        entry.path.clone(),
                        entry.name.clone(),
                    ));
                }
                ui.close();
            }
        });

        ui.add_space(2.0);

        // 3. Primary actions
        if ctx_menu_row(ui, theme, CtxIcon::Open, lang.open(), Some("Enter"), true, false, false).clicked() {
            *action = Some(FileViewAction::Open(entry.path.clone(), entry.is_dir));
            ui.close();
        }
        if entry.is_dir
            && ctx_menu_row(ui, theme, CtxIcon::NewTab, lang.open_in_new_tab(), None, false, false, false)
                .clicked()
        {
            *action = Some(FileViewAction::OpenInNewTab(entry.path.clone()));
            ui.close();
        }
        if ctx_menu_row(ui, theme, CtxIcon::Terminal, lang.open_in_terminal(), None, false, false, false)
            .clicked()
        {
            let dir = if entry.is_dir {
                entry.path.clone()
            } else {
                entry.path.parent().unwrap_or(&entry.path).to_path_buf()
            };
            *action = Some(FileViewAction::ContextOpenTerminal(dir));
            ui.close();
        }
        if !entry.is_dir
            && ctx_menu_row(ui, theme, CtxIcon::OpenWith, lang.open_with(), None, false, false, true)
                .clicked()
        {
            *action = Some(FileViewAction::ContextOpenWith(entry.path.clone()));
            ui.close();
        }

        ui.separator();

        // 4. Inline Tags row with 4 colored circles
        let active_tag = file_tags.get(&entry.path).map(String::as_str);
        ui.horizontal(|ui| {
            let row_w = ui.available_width();
            let (t_rect, _) = ui.allocate_exact_size(Vec2::new(row_w, 28.0), Sense::hover());
            let ic_rect = egui::Rect::from_center_size(pos2(t_rect.left() + 14.0, t_rect.center().y), Vec2::splat(14.0));
            draw_ctx_icon(ui.painter(), ic_rect, CtxIcon::Tag, theme.text_secondary);
            let g = ui.painter().layout_no_wrap(
                lang.tags_section().to_owned(),
                FontId::proportional(12.5),
                theme.text_primary,
            );
            ui.painter().galley(
                pos2(t_rect.left() + 30.0, t_rect.center().y - g.size().y * 0.5),
                g,
                theme.text_primary,
            );
            let keys = ["important", "work", "review", "done"];
            for (i, key) in keys.iter().enumerate() {
                let cx = t_rect.right() - 14.0 - (3 - i) as f32 * 24.0;
                let dot_rect = egui::Rect::from_center_size(pos2(cx, t_rect.center().y), Vec2::splat(18.0));
                let dot_resp = ui.interact(dot_rect, ui.scope_id().with(("tag_dot", key)), Sense::click());
                let col = tag_color(key);
                let is_active = active_tag == Some(*key);
                if is_active || dot_resp.hovered() {
                    ui.painter().circle_stroke(
                        dot_rect.center(),
                        9.0,
                        Stroke::new(1.5, if is_active { theme.text_primary } else { theme.text_muted }),
                    );
                }
                ui.painter().circle_filled(dot_rect.center(), 6.5, col);
                if dot_resp.clicked() {
                    let next = if is_active { None } else { Some((*key).to_owned()) };
                    *action = Some(FileViewAction::ContextSetTag(targets.clone(), next));
                    ui.close();
                }
            }
        });

        ui.separator();

        // 5. Secondary actions
        if ctx_menu_row(ui, theme, CtxIcon::Zip, lang.compress_zip(), None, false, false, false)
            .clicked()
        {
            *action = Some(FileViewAction::ContextCompressZip(targets.clone()));
            ui.close();
        }
        if is_archive
            && ctx_menu_row(ui, theme, CtxIcon::Zip, lang.extract_here(), None, false, false, false)
                .clicked()
        {
            *action = Some(FileViewAction::ContextExtractZip(entry.path.clone()));
            ui.close();
        }
        if ctx_menu_row(
            ui,
            theme,
            CtxIcon::NewFolder,
            lang.new_folder_ctx(),
            Some("Ctrl+Shift+N"),
            false,
            false,
            false,
        )
        .clicked()
        {
            *action = Some(FileViewAction::ContextNewFolder);
            ui.close();
        }
        if ctx_menu_row(ui, theme, CtxIcon::Link, lang.copy_path(), None, false, false, false)
            .clicked()
        {
            *action = Some(FileViewAction::ContextCopyPath(entry.path.clone()));
            ui.close();
        }
        if ctx_menu_row(
            ui,
            theme,
            CtxIcon::Info,
            lang.properties_label(),
            Some("Alt+Enter"),
            false,
            false,
            false,
        )
        .clicked()
        {
            *action = Some(FileViewAction::ContextProperties(entry.path.clone()));
            ui.close();
        }

        ui.menu_button("  •••   More", |ui| {
            if ui.button("Copy Name").clicked() {
                *action = Some(FileViewAction::ContextCopyName(entry.name.clone()));
                ui.close();
            }
            if entry.kind == crate::fs_ops::FileKind::Image {
                ui.menu_button("Convert Image", |ui| {
                    for fmt in ["png", "jpg", "webp"] {
                        if ui.button(fmt.to_uppercase()).clicked() {
                            *action = Some(FileViewAction::ContextConvertImages(targets.clone(), fmt));
                            ui.close();
                        }
                    }
                });
            }
            if entry.is_dir {
                ui.menu_button("Folder Color", |ui| {
                    for (key, lbl) in [
                        ("blue", "Blue"),
                        ("pink", "Pink"),
                        ("teal", "Teal"),
                        ("peach", "Peach"),
                        ("lavender", "Lavender"),
                    ] {
                        if ui.button(lbl).clicked() {
                            *action = Some(FileViewAction::ContextSetFolderColor(
                                targets.clone(),
                                Some(key.to_owned()),
                            ));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button("Default").clicked() {
                        *action = Some(FileViewAction::ContextSetFolderColor(targets.clone(), None));
                        ui.close();
                    }
                });
                let pin_lbl = if is_pinned {
                    lang.unpin_from_sidebar()
                } else {
                    lang.pin_to_sidebar()
                };
                if ui.button(pin_lbl).clicked() {
                    *action = Some(FileViewAction::ContextPinSidebar(
                        entry.path.clone(),
                        !is_pinned,
                    ));
                    ui.close();
                }
            }
            if !entry.is_dir && ui.button("Checksums (MD5 / SHA256 / BLAKE3)").clicked() {
                *action = Some(FileViewAction::ContextComputeHashes(entry.path.clone()));
                ui.close();
            }
            if ui.button("Create Symlink / Hardlink").clicked() {
                *action = Some(FileViewAction::ContextCreateLink(entry.path.clone()));
                ui.close();
            }
        });

        ui.separator();

        // 6. Danger action
        if ctx_menu_row(
            ui,
            theme,
            CtxIcon::Trash,
            "Move to Recycle Bin",
            Some("Del"),
            false,
            true,
            false,
        )
        .clicked()
        {
            *action = Some(FileViewAction::ContextDelete(targets));
            ui.close();
        }
    });
}

#[derive(Clone, Copy)]
enum CtxIcon {
    Copy,
    Cut,
    Paste,
    Rename,
    Open,
    NewTab,
    Terminal,
    OpenWith,
    Tag,
    Zip,
    NewFolder,
    Link,
    Info,
    Trash,
}

fn ctx_quick_tile(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    icon: CtxIcon,
    label: &str,
    enabled: bool,
    width: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::click());
    let bg = if enabled && resp.hovered() {
        theme.bg_hover
    } else {
        theme.bg_app.linear_multiply(0.7)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(8),
        Stroke::new(0.8, theme.border),
        StrokeKind::Inside,
    );
    let col = if enabled {
        theme.text_primary
    } else {
        theme.text_muted.linear_multiply(0.55)
    };
    let ic_rect = egui::Rect::from_center_size(pos2(rect.center().x, rect.top() + 17.0), Vec2::splat(14.0));
    draw_ctx_icon(ui.painter(), ic_rect, icon, col);
    let g = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(11.0), col);
    ui.painter().galley(
        pos2(rect.center().x - g.size().x * 0.5, rect.bottom() - 17.0),
        g,
        col,
    );
    resp
}

#[allow(clippy::too_many_arguments)]
fn ctx_menu_row(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    icon: CtxIcon,
    label: &str,
    shortcut: Option<&str>,
    accent_bg: bool,
    danger: bool,
    chevron: bool,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(7), theme.bg_hover);
    } else if accent_bg {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(7),
            theme.accent.linear_multiply(0.16),
        );
    }
    let col = if danger {
        theme.danger
    } else if accent_bg {
        theme.text_primary
    } else {
        theme.text_primary
    };
    let ic_col = if danger {
        theme.danger
    } else if accent_bg {
        theme.accent
    } else {
        theme.text_secondary
    };
    let ic_rect = egui::Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), Vec2::splat(14.0));
    draw_ctx_icon(ui.painter(), ic_rect, icon, ic_col);
    let g = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(12.5), col);
    ui.painter().galley(
        pos2(rect.left() + 30.0, rect.center().y - g.size().y * 0.5),
        g,
        col,
    );
    if chevron {
        let g_ch = ui
            .painter()
            .layout_no_wrap(">".to_owned(), FontId::proportional(12.0), theme.text_muted);
        ui.painter().galley(
            pos2(rect.right() - 14.0, rect.center().y - g_ch.size().y * 0.5),
            g_ch,
            theme.text_muted,
        );
    } else if let Some(sc) = shortcut {
        let sg = ui
            .painter()
            .layout_no_wrap(sc.to_owned(), FontId::proportional(10.0), theme.text_muted);
        let pill_w = sg.size().x + 12.0;
        let pill_r = egui::Rect::from_center_size(
            pos2(rect.right() - pill_w * 0.5 - 6.0, rect.center().y),
            Vec2::new(pill_w, 18.0),
        );
        ui.painter()
            .rect_filled(pill_r, CornerRadius::same(5), theme.bg_hover);
        ui.painter().galley(
            pos2(pill_r.center().x - sg.size().x * 0.5, pill_r.center().y - sg.size().y * 0.5),
            sg,
            theme.text_muted,
        );
    }
    resp
}

fn draw_ctx_icon(painter: &egui::Painter, rect: egui::Rect, icon: CtxIcon, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.44;
    let stroke = Stroke::new(1.25, color);
    match icon {
        CtxIcon::Copy => {
            let b = egui::Rect::from_min_size(pos2(c.x - r * 0.7, c.y - r * 0.7), Vec2::splat(r * 1.05));
            let f = egui::Rect::from_min_size(pos2(c.x - r * 0.2, c.y - r * 0.2), Vec2::splat(r * 1.05));
            painter.rect_stroke(b, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.rect_stroke(f, CornerRadius::same(2), stroke, StrokeKind::Inside);
        }
        CtxIcon::Cut => {
            painter.circle_stroke(pos2(c.x - r * 0.45, c.y + r * 0.45), r * 0.26, stroke);
            painter.circle_stroke(pos2(c.x + r * 0.45, c.y + r * 0.45), r * 0.26, stroke);
            painter.line_segment([pos2(c.x - r * 0.25, c.y + r * 0.25), pos2(c.x + r * 0.5, c.y - r * 0.7)], stroke);
            painter.line_segment([pos2(c.x + r * 0.25, c.y + r * 0.25), pos2(c.x - r * 0.5, c.y - r * 0.7)], stroke);
        }
        CtxIcon::Paste => {
            let b = egui::Rect::from_center_size(pos2(c.x, c.y + r * 0.1), Vec2::new(r * 1.3, r * 1.5));
            painter.rect_stroke(b, CornerRadius::same(2), stroke, StrokeKind::Inside);
        }
        CtxIcon::Rename => {
            painter.line_segment([pos2(c.x - r * 0.6, c.y + r * 0.6), pos2(c.x + r * 0.6, c.y - r * 0.6)], stroke);
            painter.line_segment([pos2(c.x - r * 0.6, c.y + r * 0.75), pos2(c.x + r * 0.7, c.y + r * 0.75)], stroke);
        }
        CtxIcon::Open => {
            let b = egui::Rect::from_center_size(c, Vec2::splat(r * 1.4));
            painter.rect_stroke(b, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment([pos2(c.x, c.y), pos2(c.x + r * 0.75, c.y - r * 0.75)], stroke);
        }
        CtxIcon::NewTab => {
            let b = egui::Rect::from_center_size(c, Vec2::new(r * 1.5, r * 1.2));
            painter.rect_stroke(b, CornerRadius::same(2), stroke, StrokeKind::Inside);
            painter.line_segment([pos2(c.x - r * 0.3, c.y), pos2(c.x + r * 0.3, c.y)], stroke);
            painter.line_segment([pos2(c.x, c.y - r * 0.3), pos2(c.x, c.y + r * 0.3)], stroke);
        }
        CtxIcon::Terminal => {
            painter.line_segment([pos2(c.x - r * 0.6, c.y - r * 0.4), pos2(c.x - r * 0.1, c.y)], stroke);
            painter.line_segment([pos2(c.x - r * 0.1, c.y), pos2(c.x - r * 0.6, c.y + r * 0.4)], stroke);
            painter.line_segment([pos2(c.x + r * 0.1, c.y + r * 0.4), pos2(c.x + r * 0.65, c.y + r * 0.4)], stroke);
        }
        CtxIcon::OpenWith => {
            for (dx, dy) in [(-0.4, -0.4), (0.4, -0.4), (-0.4, 0.4), (0.4, 0.4)] {
                let sq = egui::Rect::from_center_size(pos2(c.x + r * dx, c.y + r * dy), Vec2::splat(r * 0.5));
                painter.rect_stroke(sq, CornerRadius::same(1), stroke, StrokeKind::Inside);
            }
        }
        CtxIcon::Tag => {
            let pts = vec![
                pos2(c.x - r * 0.7, c.y - r * 0.2),
                pos2(c.x - r * 0.2, c.y - r * 0.7),
                pos2(c.x + r * 0.7, c.y + r * 0.2),
                pos2(c.x + r * 0.2, c.y + r * 0.7),
                pos2(c.x - r * 0.7, c.y - r * 0.2),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        CtxIcon::Zip | CtxIcon::NewFolder => {
            let b = egui::Rect::from_center_size(c, Vec2::new(r * 1.5, r * 1.2));
            painter.rect_stroke(b, CornerRadius::same(2), stroke, StrokeKind::Inside);
        }
        CtxIcon::Link => {
            painter.line_segment([pos2(c.x - r * 0.5, c.y + r * 0.5), pos2(c.x + r * 0.5, c.y - r * 0.5)], stroke);
        }
        CtxIcon::Info => {
            painter.circle_stroke(c, r * 0.75, stroke);
            painter.line_segment([pos2(c.x, c.y - r * 0.1), pos2(c.x, c.y + r * 0.4)], stroke);
        }
        CtxIcon::Trash => {
            painter.line_segment([pos2(c.x - r * 0.7, c.y - r * 0.5), pos2(c.x + r * 0.7, c.y - r * 0.5)], stroke);
            let b = egui::Rect::from_min_max(pos2(c.x - r * 0.5, c.y - r * 0.4), pos2(c.x + r * 0.5, c.y + r * 0.75));
            painter.rect_stroke(b, CornerRadius::same(2), stroke, StrokeKind::Inside);
        }
    }
}

fn col_divider_handle(ui: &mut egui::Ui, theme: &AppTheme) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(6.0, 22.0), Sense::drag());
    let resp = resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let col = if resp.hovered() || resp.dragged() {
        theme.accent
    } else {
        theme.border
    };
    ui.painter().line_segment(
        [
            pos2(rect.center().x, rect.top() + 4.0),
            pos2(rect.center().x, rect.bottom() - 4.0),
        ],
        egui::Stroke::new(1.0, col),
    );
    resp
}

fn col_divider(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    width: &mut f32,
    dir: f32,
    bounds: std::ops::RangeInclusive<f32>,
) {
    let resp = col_divider_handle(ui, theme);
    if resp.dragged() {
        *width = (*width + resp.drag_delta().x * dir).clamp(*bounds.start(), *bounds.end());
    }
}

fn col_pair_divider(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    widths: &mut [f32; 3],
    left_idx: usize,
    right_idx: usize,
    left_bounds: std::ops::RangeInclusive<f32>,
    right_bounds: std::ops::RangeInclusive<f32>,
) {
    let resp = col_divider_handle(ui, theme);
    if resp.dragged() {
        let lw = widths[left_idx];
        let rw = widths[right_idx];
        let max_inc = (*left_bounds.end() - lw).min(rw - *right_bounds.start()).max(0.0);
        let max_dec = (lw - *left_bounds.start()).min(*right_bounds.end() - rw).max(0.0);
        let delta = resp.drag_delta().x.clamp(-max_dec, max_inc);
        widths[left_idx] = lw + delta;
        widths[right_idx] = rw - delta;
    }
}

fn header_cell(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    label: &str,
    width: f32,
    col: SortColumn,
    sort: SortState,
) -> bool {
    let text = if sort.column == col {
        let arrow = if sort.ascending { " ^" } else { " v" };
        format!("{label}{arrow}")
    } else {
        label.to_owned()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(5), theme.bg_hover);
    }
    let col_color = if sort.column == col {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text, FontId::proportional(12.0), col_color);
    ui.painter().galley(
        pos2(rect.left() + 8.0, rect.center().y - galley.size().y * 0.5),
        galley,
        col_color,
    );
    resp.clicked()
}

fn draw_cell_text(
    ui: &egui::Ui,
    text: &str,
    x: f32,
    max_w: f32,
    center_y: f32,
    color: Color32,
    font: &FontId,
) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), color);
    let clip = egui::Rect::from_min_max(
        pos2(x + 4.0, center_y - 14.0),
        pos2(x + max_w - 2.0, center_y + 14.0),
    );
    ui.painter()
        .with_clip_rect(clip)
        .galley(pos2(x + 8.0, center_y - galley.size().y * 0.5), galley, color);
}
