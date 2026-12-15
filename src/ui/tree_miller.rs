use crate::fs_ops::{FileEntry, scan_directory, sort_entries, SortState};
use crate::i18n::Lang;
use crate::ui::icons::draw_file_kind_icon;
use crate::ui::theme::AppTheme;
use eframe::egui::{self, CornerRadius, FontId, RichText, Sense, Stroke, StrokeKind, Vec2, pos2};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub enum TreeMillerAction {
    SelectEntry(usize),
    OpenPath(PathBuf, bool),
    OpenInNewTab(PathBuf),
    OpenTerminal(PathBuf),
    CopyPath(PathBuf),
    Properties(PathBuf),
    Delete(PathBuf),
}

fn cache_tree_children(
    tree_cache: &mut BTreeMap<PathBuf, Vec<FileEntry>>,
    expanded_dirs: &BTreeSet<PathBuf>,
    path: PathBuf,
    children: Vec<FileEntry>,
) {
    if tree_cache.len() >= 32 {
        let evict_key = tree_cache
            .keys()
            .find(|k| !expanded_dirs.contains(*k))
            .cloned()
            .or_else(|| tree_cache.keys().next().cloned());
        if let Some(k) = evict_key {
            tree_cache.remove(&k);
        }
    }
    tree_cache.insert(path, children);
}

fn tree_miller_context_menu(
    resp: &egui::Response,
    lang: Lang,
    entry: &FileEntry,
    action: &mut Option<TreeMillerAction>,
) {
    resp.context_menu(|ui| {
        if ui.button(lang.open()).clicked() {
            *action = Some(TreeMillerAction::OpenPath(entry.path.clone(), entry.is_dir));
            ui.close();
        }
        if entry.is_dir && ui.button(lang.open_in_new_tab()).clicked() {
            *action = Some(TreeMillerAction::OpenInNewTab(entry.path.clone()));
            ui.close();
        }
        let term_dir = if entry.is_dir {
            entry.path.clone()
        } else {
            entry.path.parent().unwrap_or(&entry.path).to_path_buf()
        };
        if ui.button(lang.open_in_terminal()).clicked() {
            *action = Some(TreeMillerAction::OpenTerminal(term_dir));
            ui.close();
        }
        ui.separator();
        if ui.button(lang.copy_path()).clicked() {
            *action = Some(TreeMillerAction::CopyPath(entry.path.clone()));
            ui.close();
        }
        if ui.button(lang.properties_label()).clicked() {
            *action = Some(TreeMillerAction::Properties(entry.path.clone()));
            ui.close();
        }
        ui.separator();
        if ui.button(lang.delete_ctx()).clicked() {
            *action = Some(TreeMillerAction::Delete(entry.path.clone()));
            ui.close();
        }
    });
}

/// Renders an expandable folder tree inside the central view.
#[allow(clippy::too_many_arguments)]
pub fn show_tree_view(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    entries: &[FileEntry],
    visible_indices: &[usize],
    selected_indices: &BTreeSet<usize>,
    expanded_dirs: &mut BTreeSet<PathBuf>,
    tree_cache: &mut BTreeMap<PathBuf, Vec<FileEntry>>,
    sort: SortState,
    show_hidden: bool,
) -> Option<TreeMillerAction> {
    let mut action = None;
    let mut to_expand: Option<PathBuf> = None;
    egui::ScrollArea::vertical()
        .id_salt("tree_view_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for &idx in visible_indices {
                let entry = &entries[idx];
                let selected = selected_indices.contains(&idx);
                draw_tree_node(
                    ui,
                    theme,
                    lang,
                    entry,
                    Some(idx),
                    selected,
                    0,
                    expanded_dirs,
                    tree_cache,
                    &mut to_expand,
                    show_hidden,
                    &mut action,
                );
            }
        });
    if let Some(dir) = to_expand
        && !tree_cache.contains_key(&dir)
        && let Ok(mut children) = scan_directory(&dir, lang)
    {
        sort_entries(&mut children, sort);
        cache_tree_children(tree_cache, expanded_dirs, dir, children);
    }
    action
}

#[allow(clippy::too_many_arguments)]
fn draw_tree_node(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    entry: &FileEntry,
    root_idx: Option<usize>,
    selected: bool,
    depth: usize,
    expanded_dirs: &mut BTreeSet<PathBuf>,
    tree_cache: &BTreeMap<PathBuf, Vec<FileEntry>>,
    to_expand: &mut Option<PathBuf>,
    show_hidden: bool,
    action: &mut Option<TreeMillerAction>,
) {
    if depth > 6 {
        return;
    }
    let row_h = 28.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_h), Sense::click());
    if selected {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), theme.bg_selected);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), theme.bg_hover);
    }

    let indent = depth as f32 * 18.0 + 10.0;
    let is_expanded = entry.is_dir && expanded_dirs.contains(&entry.path);
    if entry.is_dir {
        let chev = if is_expanded { "▾" } else { "▸" };
        ui.painter().text(
            pos2(rect.left() + indent, rect.center().y),
            egui::Align2::LEFT_CENTER,
            chev,
            FontId::proportional(12.0),
            theme.text_secondary,
        );
    }

    let icon_rect = egui::Rect::from_center_size(
        pos2(rect.left() + indent + 20.0, rect.center().y),
        Vec2::splat(16.0),
    );
    draw_file_kind_icon(ui.painter(), icon_rect, entry.kind, theme, 1.3);

    let text_col = if entry.is_broken_symlink {
        theme.danger
    } else if entry.is_hidden {
        theme.text_muted
    } else {
        theme.text_primary
    };
    let name_text = if entry.is_broken_symlink {
        format!("{} [Broken Link]", entry.name)
    } else {
        entry.name.clone()
    };
    let size_w = if !entry.size_label.is_empty() && entry.size_label != "-" {
        let sg = ui.painter().layout_no_wrap(
            entry.size_label.clone(),
            FontId::proportional(11.5),
            theme.text_muted,
        );
        let sw = sg.size().x;
        ui.painter().galley(
            pos2(rect.right() - sw - 12.0, rect.center().y - sg.size().y * 0.5),
            sg,
            theme.text_muted,
        );
        sw + 20.0
    } else {
        12.0
    };

    let name_x = rect.left() + indent + 34.0;
    let max_name_w = (rect.right() - name_x - size_w).max(30.0);
    let mut job = egui::text::LayoutJob::simple_singleline(
        name_text,
        FontId::proportional(12.5),
        text_col,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_name_w);
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        pos2(name_x, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );

    if resp.clicked() {
        if entry.is_dir {
            if is_expanded {
                expanded_dirs.remove(&entry.path);
            } else {
                expanded_dirs.insert(entry.path.clone());
                *to_expand = Some(entry.path.clone());
            }
        }
        if let Some(i) = root_idx {
            *action = Some(TreeMillerAction::SelectEntry(i));
        }
    }
    if resp.double_clicked() {
        *action = Some(TreeMillerAction::OpenPath(entry.path.clone(), entry.is_dir));
    }
    tree_miller_context_menu(&resp, lang, entry, action);

    if is_expanded
        && let Some(children) = tree_cache.get(&entry.path)
    {
        for child in children {
            if !show_hidden && child.is_hidden {
                continue;
            }
            draw_tree_node(
                ui,
                theme,
                lang,
                child,
                None,
                false,
                depth + 1,
                expanded_dirs,
                tree_cache,
                to_expand,
                show_hidden,
                action,
            );
        }
    }
}

/// Renders a 3-column Miller Columns browser (Parent | Current | Selected Child/Preview).
#[allow(clippy::too_many_arguments)]
pub fn show_miller_view(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    current_path: &Path,
    entries: &[FileEntry],
    visible_indices: &[usize],
    primary_idx: Option<usize>,
    tree_cache: &mut BTreeMap<PathBuf, Vec<FileEntry>>,
    sort: SortState,
    show_hidden: bool,
) -> Option<TreeMillerAction> {
    let mut action = None;
    let total_w = ui.available_width();
    let gap = 8.0;
    let col_w = ((total_w - gap * 2.0 - 4.0) / 3.0).max(120.0);
    let col_h = (ui.available_height() - 4.0).max(100.0);

    // Ensure parent & selected child are cached once
    let parent_dir = current_path.parent().map(Path::to_path_buf);
    let empty_expanded = BTreeSet::new();
    if let Some(p) = &parent_dir
        && !tree_cache.contains_key(p)
        && let Ok(mut list) = scan_directory(p, lang)
    {
        sort_entries(&mut list, sort);
        cache_tree_children(tree_cache, &empty_expanded, p.clone(), list);
    }

    let selected_entry = primary_idx.and_then(|i| entries.get(i));
    if let Some(sel) = selected_entry
        && sel.is_dir
        && !tree_cache.contains_key(&sel.path)
        && let Ok(mut list) = scan_directory(&sel.path, lang)
    {
        sort_entries(&mut list, sort);
        cache_tree_children(tree_cache, &empty_expanded, sel.path.clone(), list);
    }

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        // Column 1: Parent directory
        miller_column_frame(ui, theme, col_w, col_h, "miller_col_1", |ui| {
            if let Some(p) = &parent_dir {
                if let Some(list) = tree_cache.get(p) {
                    for item in list {
                        if !show_hidden && item.is_hidden {
                            continue;
                        }
                        let active = item.path == current_path;
                        let resp = miller_row(ui, theme, item, active);
                        if resp.clicked() && item.is_dir {
                            action = Some(TreeMillerAction::OpenPath(item.path.clone(), true));
                        } else if resp.double_clicked() {
                            action = Some(TreeMillerAction::OpenPath(item.path.clone(), item.is_dir));
                        }
                        tree_miller_context_menu(&resp, lang, item, &mut action);
                    }
                }
            } else {
                ui.add_space(12.0);
                ui.label(RichText::new("Root").color(theme.text_muted));
            }
        });

        // Column 2: Current directory
        miller_column_frame(ui, theme, col_w, col_h, "miller_col_2", |ui| {
            for &idx in visible_indices {
                let item = &entries[idx];
                let active = primary_idx == Some(idx);
                let resp = miller_row(ui, theme, item, active);
                if resp.clicked() {
                    action = Some(TreeMillerAction::SelectEntry(idx));
                }
                if resp.double_clicked() {
                    action = Some(TreeMillerAction::OpenPath(item.path.clone(), item.is_dir));
                }
                tree_miller_context_menu(&resp, lang, item, &mut action);
            }
        });

        // Column 3: Selected folder's children or file summary
        miller_column_frame(ui, theme, col_w, col_h, "miller_col_3", |ui| {
            if let Some(sel) = selected_entry {
                if sel.is_dir {
                    if let Some(children) = tree_cache.get(&sel.path) {
                        for child in children {
                            if !show_hidden && child.is_hidden {
                                continue;
                            }
                            let resp = miller_row(ui, theme, child, false);
                            if resp.double_clicked() {
                                action = Some(TreeMillerAction::OpenPath(
                                    child.path.clone(),
                                    child.is_dir,
                                ));
                            }
                            tree_miller_context_menu(&resp, lang, child, &mut action);
                        }
                    }
                } else {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(&sel.name)
                            .strong()
                            .size(14.0)
                            .color(theme.text_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new(sel.kind.label(lang)).color(theme.text_secondary));
                    ui.label(RichText::new(&sel.size_label).color(theme.text_secondary));
                    ui.label(RichText::new(&sel.modified_label).color(theme.text_secondary));
                }
            } else {
                ui.add_space(16.0);
                ui.label(RichText::new(lang.select_hint()).color(theme.text_muted));
            }
        });
    });

    action
}

fn miller_column_frame(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    w: f32,
    h: f32,
    salt: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.allocate_ui_with_layout(
        Vec2::new(w, h),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            egui::Frame::new()
                .stroke(Stroke::new(1.0, theme.border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width((w - 14.0).max(80.0));
                    ui.set_height((h - 14.0).max(60.0));
                    egui::ScrollArea::vertical()
                        .id_salt(salt)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            add_contents(ui);
                        });
                });
        },
    );
}

fn miller_row(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    item: &FileEntry,
    active: bool,
) -> egui::Response {
    let row_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 28.0), Sense::click());
    if active {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), theme.bg_selected);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), theme.bg_hover);
    }
    let icon_rect = egui::Rect::from_center_size(
        pos2(rect.left() + 14.0, rect.center().y),
        Vec2::splat(15.0),
    );
    draw_file_kind_icon(ui.painter(), icon_rect, item.kind, theme, 1.3);

    let col = if item.is_broken_symlink {
        theme.danger
    } else {
        theme.text_primary
    };
    let max_w = (row_w - 46.0).max(20.0);
    let mut job = egui::text::LayoutJob::simple_singleline(
        item.name.clone(),
        FontId::proportional(12.5),
        col,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w);
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        pos2(rect.left() + 28.0, rect.center().y - galley.size().y * 0.5),
        galley,
        col,
    );
    if item.is_dir {
        ui.painter().text(
            pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "›",
            FontId::proportional(13.0),
            theme.text_muted,
        );
    }
    let _ = StrokeKind::Inside;
    resp
}
