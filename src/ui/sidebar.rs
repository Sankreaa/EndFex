use crate::fs_ops::DiskInfo;
use crate::i18n::Lang;
use crate::ui::icons::{SidebarIcon, draw_folder_outline, draw_pin_icon, draw_sidebar_icon};
use crate::ui::theme::{AppTheme, pastel};
use eframe::egui::{self, Color32, CornerRadius, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SidebarItem {
    pub label: String,
    pub path: PathBuf,
    pub icon: SidebarIcon,
    pub pinned: bool,
}

pub struct SidebarData {
    pub primary: Vec<SidebarItem>,
    pub pinned: Vec<SidebarItem>,
}

impl SidebarData {
    pub fn detect(onedrive: Option<PathBuf>, lang: Lang) -> Self {
        let mut primary = Vec::new();
        if let Some(home) = dirs::home_dir() {
            primary.push(SidebarItem {
                label: "Home".to_owned(),
                path: home,
                icon: SidebarIcon::Home,
                pinned: false,
            });
        }
        if let Some(od) = onedrive {
            primary.push(SidebarItem {
                label: lang.onedrive_personal().to_owned(),
                path: od,
                icon: SidebarIcon::OneDrive,
                pinned: false,
            });
        }

        let mut pinned = Vec::new();
        let standard = [
            ("Downloads", dirs::download_dir(), SidebarIcon::Downloads),
            ("Documents", dirs::document_dir(), SidebarIcon::Documents),
            ("Pictures", dirs::picture_dir(), SidebarIcon::Pictures),
            ("Music", dirs::audio_dir(), SidebarIcon::Music),
            ("Videos", dirs::video_dir(), SidebarIcon::Videos),
        ];
        for (label, maybe_dir, icon) in standard {
            if let Some(path) = maybe_dir
                && path.is_dir()
            {
                pinned.push(SidebarItem {
                    label: label.to_owned(),
                    path,
                    icon,
                    pinned: true,
                });
            }
        }

        Self { primary, pinned }
    }
}

pub enum SidebarAction {
    Navigate(PathBuf),
    Unpin(PathBuf),
    TogglePinGroup(String),
    SetPinGroup(PathBuf, Option<String>),
    PromptNewPinGroup(PathBuf),
    PromptRenamePinGroup(String),
    UngroupPinGroup(String),
    MovePin(PathBuf, isize),
    FilterTag(String),
    ToggleAutoSortDownloads,
    SortDownloadsNow,
    EditDownloadRules,
    ApplySavedSearch(String),
    RemoveSavedSearch(usize),
    DropInto {
        sources: Vec<PathBuf>,
        target_dir: PathBuf,
    },
}

pub fn tag_color(key: &str) -> Color32 {
    match key {
        "important" => pastel::PINK.stroke,
        "work" => pastel::SKY_BLUE.stroke,
        "review" => pastel::PEACH.stroke,
        "done" => pastel::TEAL.stroke,
        _ => pastel::LAVENDER.stroke,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show_sidebar(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    data: &SidebarData,
    custom_pins: &[PathBuf],
    pin_groups: &BTreeMap<PathBuf, String>,
    collapsed_pin_groups: &BTreeSet<String>,
    disks: &[DiskInfo],
    active_disk: Option<&DiskInfo>,
    current_path: &Path,
    auto_sort_downloads: bool,
    saved_searches: &[(String, String)],
    internal_drag: &mut Option<Vec<PathBuf>>,
) -> Option<SidebarAction> {
    let mut action = None;

    let total_h = ui.available_height();
    let storage_footer_h = if active_disk.is_some() { 50.0 } else { 0.0 };
    let list_h = (total_h - storage_footer_h).max(100.0);

    ui.allocate_ui(Vec2::new(ui.available_width(), list_h), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("sidebar_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                for item in &data.primary {
                    let active = current_path == item.path;
                    let resp = sidebar_row(ui, theme, &item.label, item.icon, item.pinned, active);
                    if let Some(drop) = check_sidebar_drop(ui, theme, &resp, &item.path, internal_drag) {
                        action = Some(drop);
                    } else if resp.clicked() {
                        action = Some(SidebarAction::Navigate(item.path.clone()));
                    }
                }

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                for item in &data.pinned {
                    let active = current_path == item.path;
                    let is_downloads = item.icon == SidebarIcon::Downloads;
                    let resp = sidebar_row(
                        ui,
                        theme,
                        &item.label,
                        item.icon,
                        item.pinned,
                        active,
                    );
                    if is_downloads {
                        resp.context_menu(|ui| {
                            if ui
                                .button(lang.auto_sort_downloads_label(auto_sort_downloads))
                                .clicked()
                            {
                                action = Some(SidebarAction::ToggleAutoSortDownloads);
                                ui.close();
                            }
                            if ui.button(lang.sort_downloads_now()).clicked() {
                                action = Some(SidebarAction::SortDownloadsNow);
                                ui.close();
                            }
                            if ui.button(lang.download_rules_menu()).clicked() {
                                action = Some(SidebarAction::EditDownloadRules);
                                ui.close();
                            }
                        });
                    }
                    if let Some(drop) = check_sidebar_drop(ui, theme, &resp, &item.path, internal_drag) {
                        action = Some(drop);
                    } else if resp.clicked() {
                        action = Some(SidebarAction::Navigate(item.path.clone()));
                    }
                }

                if !custom_pins.is_empty() {
                    ui.add_space(12.0);
                    let root_collapsed = collapsed_pin_groups.contains("__root__");
                    let chev = if root_collapsed { "▸" } else { "▾" };
                    let hdr_text = format!(
                        "{chev} {} ({})",
                        lang.pinned_folders_section(),
                        custom_pins.len()
                    );
                    if sidebar_section_header(ui, theme, &hdr_text).clicked() {
                        action = Some(SidebarAction::TogglePinGroup("__root__".to_owned()));
                    }
                    if !root_collapsed {
                        ui.add_space(2.0);
                        let mut grouped: BTreeMap<String, Vec<&PathBuf>> = BTreeMap::new();
                        for pin in custom_pins {
                            let grp = pin_groups.get(pin).cloned().unwrap_or_default();
                            grouped.entry(grp).or_default().push(pin);
                        }
                        let all_groups: Vec<String> = grouped
                            .keys()
                            .filter(|k| !k.is_empty())
                            .cloned()
                            .collect();

                        for (grp_name, pins) in grouped {
                            let is_named = !grp_name.is_empty();
                            let grp_collapsed = is_named && collapsed_pin_groups.contains(&grp_name);
                            if is_named {
                                let g_chev = if grp_collapsed { "▸" } else { "▾" };
                                let g_lbl = format!("  {g_chev} {grp_name} ({})", pins.len());
                                let g_resp = sidebar_section_header(ui, theme, &g_lbl);
                                if g_resp.clicked() {
                                    action = Some(SidebarAction::TogglePinGroup(grp_name.clone()));
                                }
                                g_resp.context_menu(|ui| {
                                    if ui.button("Rename Group...").clicked() {
                                        action = Some(SidebarAction::PromptRenamePinGroup(
                                            grp_name.clone(),
                                        ));
                                        ui.close();
                                    }
                                    if ui.button("Ungroup All").clicked() {
                                        action =
                                            Some(SidebarAction::UngroupPinGroup(grp_name.clone()));
                                        ui.close();
                                    }
                                });
                            }
                            if !grp_collapsed {
                                for pin in pins {
                                    let label = pin
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .map(str::to_owned)
                                        .unwrap_or_else(|| pin.to_string_lossy().into_owned());
                                    let active = current_path == pin.as_path();
                                    let resp = custom_pin_row(ui, theme, &label, active);
                                    if let Some(drop) =
                                        check_sidebar_drop(ui, theme, &resp, pin, internal_drag)
                                    {
                                        action = Some(drop);
                                    } else if resp.clicked() {
                                        action = Some(SidebarAction::Navigate(pin.clone()));
                                    }
                                    resp.context_menu(|ui| {
                                        ui.menu_button("Group", |ui| {
                                            if ui.button("No Group").clicked() {
                                                action = Some(SidebarAction::SetPinGroup(
                                                    pin.clone(),
                                                    None,
                                                ));
                                                ui.close();
                                            }
                                            for g in &all_groups {
                                                if ui.button(g).clicked() {
                                                    action = Some(SidebarAction::SetPinGroup(
                                                        pin.clone(),
                                                        Some(g.clone()),
                                                    ));
                                                    ui.close();
                                                }
                                            }
                                            ui.separator();
                                            if ui.button("+ New Group...").clicked() {
                                                action = Some(SidebarAction::PromptNewPinGroup(
                                                    pin.clone(),
                                                ));
                                                ui.close();
                                            }
                                        });
                                        if ui.button("Move Up").clicked() {
                                            action = Some(SidebarAction::MovePin(pin.clone(), -1));
                                            ui.close();
                                        }
                                        if ui.button("Move Down").clicked() {
                                            action = Some(SidebarAction::MovePin(pin.clone(), 1));
                                            ui.close();
                                        }
                                        ui.separator();
                                        if ui.button(lang.unpin_from_sidebar()).clicked() {
                                            action = Some(SidebarAction::Unpin(pin.clone()));
                                            ui.close();
                                        }
                                    });
                                }
                            }
                        }
                    }
                }

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(lang.this_pc())
                            .size(11.5)
                            .strong()
                            .color(theme.text_muted),
                    );
                });
                ui.add_space(4.0);

                for disk in disks {
                    let active = current_path == disk.mount_point;
                    let resp = sidebar_row(ui, theme, &disk.name, SidebarIcon::Drive, false, active);
                    if let Some(drop) = check_sidebar_drop(ui, theme, &resp, &disk.mount_point, internal_drag) {
                        action = Some(drop);
                    } else if resp.clicked() {
                        action = Some(SidebarAction::Navigate(disk.mount_point.clone()));
                    }
                }

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(lang.tags_section())
                            .size(11.5)
                            .strong()
                            .color(theme.text_muted),
                    );
                });
                ui.add_space(4.0);

                for key in ["important", "work", "review", "done"] {
                    let row_w = ui.available_width();
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(row_w, 28.0), Sense::click());
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(7), theme.bg_hover);
                    }
                    ui.painter().circle_filled(
                        egui::pos2(rect.left() + 20.0, rect.center().y),
                        4.5,
                        tag_color(key),
                    );
                    let galley = ui.painter().layout_no_wrap(
                        lang.tag_label(key).to_owned(),
                        egui::FontId::proportional(12.5),
                        theme.text_primary,
                    );
                    ui.painter().galley(
                        egui::pos2(rect.left() + 34.0, rect.center().y - galley.size().y * 0.5),
                        galley,
                        theme.text_primary,
                    );
                    if resp.clicked() {
                        action = Some(SidebarAction::FilterTag(key.to_owned()));
                    }
                }

                if !saved_searches.is_empty() {
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("Saved Searches")
                                .size(11.5)
                                .strong()
                                .color(theme.text_muted),
                        );
                    });
                    ui.add_space(4.0);
                    for (idx, (label, query)) in saved_searches.iter().enumerate() {
                        let row_w = ui.available_width();
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 26.0), Sense::click());
                        if resp.hovered() {
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(7), theme.bg_hover);
                        }
                        let galley = ui.painter().layout_no_wrap(
                            format!("?  {label}"),
                            egui::FontId::proportional(12.5),
                            theme.text_primary,
                        );
                        ui.painter().galley(
                            egui::pos2(rect.left() + 14.0, rect.center().y - galley.size().y * 0.5),
                            galley,
                            theme.text_primary,
                        );
                        if resp.clicked() {
                            action = Some(SidebarAction::ApplySavedSearch(query.clone()));
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Remove").clicked() {
                                action = Some(SidebarAction::RemoveSavedSearch(idx));
                                ui.close();
                            }
                        });
                    }
                }
            });
    });

    // Bottom storage usage bar matching the mockup
    if let Some(disk) = active_disk {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.vertical(|ui| {
                let bar_w = (ui.available_width() - 8.0).max(80.0);
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(bar_w, 6.0), Sense::hover());
                ui.painter().rect_filled(
                    bar_rect,
                    CornerRadius::same(3),
                    theme.border,
                );
                let fill_w = (bar_rect.width() * disk.used_ratio()).max(4.0);
                let fill_rect = egui::Rect::from_min_size(
                    bar_rect.min,
                    Vec2::new(fill_w, bar_rect.height()),
                );
                ui.painter()
                    .rect_filled(fill_rect, CornerRadius::same(3), theme.accent);
                ui.add_space(4.0);
                ui.label(
                    RichText::new(disk.usage_summary(lang))
                        .size(11.5)
                        .color(theme.text_secondary),
                );
            });
        });
    }

    action
}

fn sidebar_section_header(ui: &mut egui::Ui, theme: &AppTheme, text: &str) -> egui::Response {
    let row_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, 22.0), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(5), theme.bg_hover);
    }
    let col = if resp.hovered() {
        theme.text_primary
    } else {
        theme.text_muted
    };
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), egui::FontId::proportional(11.5), col);
    ui.painter().galley(
        egui::pos2(rect.left() + 8.0, rect.center().y - g.size().y * 0.5),
        g,
        col,
    );
    resp
}

fn check_sidebar_drop(
    ui: &egui::Ui,
    theme: &AppTheme,
    resp: &egui::Response,
    target_dir: &Path,
    internal_drag: &mut Option<Vec<PathBuf>>,
) -> Option<SidebarAction> {
    let sources = internal_drag.as_ref()?;
    if !ui.rect_contains_pointer(resp.rect) {
        return None;
    }
    ui.painter().rect_stroke(
        resp.rect,
        CornerRadius::same(8),
        Stroke::new(1.5, theme.accent),
        StrokeKind::Inside,
    );
    if ui.input(|i| i.pointer.any_released()) {
        let out = SidebarAction::DropInto {
            sources: sources.clone(),
            target_dir: target_dir.to_path_buf(),
        };
        *internal_drag = None;
        return Some(out);
    }
    None
}

fn custom_pin_row(ui: &mut egui::Ui, theme: &AppTheme, label: &str, active: bool) -> egui::Response {
    let row_w = ui.available_width();
    let row_h = 34.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
    if active {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), theme.bg_selected);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), theme.bg_hover);
    }
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 20.0, rect.center().y),
        Vec2::splat(17.0),
    );
    draw_folder_outline(ui.painter(), icon_rect, theme.folder_outline);
    let text_x = rect.left() + 38.0;
    let max_text_w = (rect.right() - text_x - 10.0).max(20.0);
    let galley = ui.painter().layout(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        theme.text_primary,
        max_text_w,
    );
    ui.painter().galley(
        egui::pos2(text_x, rect.center().y - galley.size().y * 0.5),
        galley,
        theme.text_primary,
    );
    resp
}

fn sidebar_row(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    label: &str,
    icon: SidebarIcon,
    pinned: bool,
    active: bool,
) -> egui::Response {
    let row_w = ui.available_width();
    let row_h = 34.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());

    if active {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), theme.bg_selected);
        if theme.selected_stroke != egui::Color32::TRANSPARENT {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0, theme.selected_stroke),
                StrokeKind::Inside,
            );
        }
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), theme.bg_hover);
    }

    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 20.0, rect.center().y),
        Vec2::splat(17.0),
    );
    draw_sidebar_icon(ui.painter(), icon_rect, icon, theme);

    let text_x = rect.left() + 38.0;
    let right_reserve = if pinned { 24.0 } else { 10.0 };
    let max_text_w = (rect.right() - text_x - right_reserve).max(20.0);
    let galley = ui.painter().layout(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        theme.text_primary,
        max_text_w,
    );
    let text_pos = egui::pos2(text_x, rect.center().y - galley.size().y * 0.5);
    ui.painter().galley(text_pos, galley, theme.text_primary);

    if pinned {
        let pin_rect = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 14.0, rect.center().y),
            Vec2::splat(11.0),
        );
        draw_pin_icon(ui.painter(), pin_rect, theme.text_muted);
    }

    resp
}
