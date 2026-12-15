use crate::fs_ops::{DiskInfo, FileEntry, format_size_gb};
use crate::i18n::Lang;
use crate::ui::icons::{
    SidebarIcon, draw_file_kind_icon, draw_pastel_folder, draw_sidebar_icon,
};
use crate::ui::theme::{AppTheme, PastelTone, pastel};
use eframe::egui::{self, CornerRadius, RichText, Sense, Stroke, StrokeKind, Vec2, pos2};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub enum HomeAction {
    Navigate(PathBuf),
    SelectEntry(usize),
    OpenEntry(PathBuf, bool),
}

struct QuickFolderSpec {
    label: &'static str,
    path: Option<PathBuf>,
    tone: PastelTone,
}

#[allow(clippy::too_many_arguments)]
pub fn show_home_view(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    username: &str,
    home_path: &Path,
    entries: &[FileEntry],
    visible_indices: &[usize],
    selected_indices: &BTreeSet<usize>,
    disks: &[DiskInfo],
) -> Option<HomeAction> {
    let mut action = None;

    egui::ScrollArea::vertical()
        .id_salt("home_dashboard_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(6.0);

            // Header greeting
            ui.label(
                RichText::new(lang.welcome_back(username))
                    .size(22.0)
                    .strong()
                    .color(theme.text_primary),
            );
            let path_display = home_path.to_string_lossy().replace('\\', " / ");
            let unit = match (lang, visible_indices.len()) {
                (Lang::En, 1) => "item",
                (Lang::En, _) => "items",
                (Lang::Id, _) => "item",
            };
            ui.label(
                RichText::new(format!("{path_display} · {} {unit}", visible_indices.len()))
                    .size(12.5)
                    .color(theme.text_secondary),
            );

            ui.add_space(16.0);

            // Quick access section
            ui.label(
                RichText::new(lang.quick_access())
                    .size(13.0)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.add_space(8.0);

            let quick_folders = [
                QuickFolderSpec {
                    label: "Downloads",
                    path: dirs::download_dir(),
                    tone: pastel::TEAL,
                },
                QuickFolderSpec {
                    label: "Documents",
                    path: dirs::document_dir(),
                    tone: pastel::SLATE_BLUE,
                },
                QuickFolderSpec {
                    label: "Desktop",
                    path: dirs::desktop_dir(),
                    tone: pastel::PEACH,
                },
                QuickFolderSpec {
                    label: "Pictures",
                    path: dirs::picture_dir(),
                    tone: pastel::SKY_BLUE,
                },
                QuickFolderSpec {
                    label: "Music",
                    path: dirs::audio_dir(),
                    tone: pastel::PINK,
                },
                QuickFolderSpec {
                    label: "Videos",
                    path: dirs::video_dir(),
                    tone: pastel::LAVENDER,
                },
            ];

            let avail_w = ui.available_width();
            let gap = 10.0;
            let cols = if avail_w >= 720.0 {
                6
            } else if avail_w >= 460.0 {
                3
            } else {
                2
            };
            let card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(110.0);
            let card_h = 84.0;

            for chunk in quick_folders.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for spec in chunk {
                        let Some(path) = &spec.path else {
                            continue;
                        };
                        let sub = entries
                            .iter()
                            .find(|e| e.path == *path)
                            .map(|e| e.size_label.as_str())
                            .unwrap_or_else(|| lang.pinned_label());
                        if quick_card(ui, theme, spec.label, sub, spec.tone, card_w, card_h) {
                            action = Some(HomeAction::Navigate(path.clone()));
                        }
                    }
                });
                ui.add_space(6.0);
            }

            ui.add_space(12.0);

            // Drives section
            ui.label(
                RichText::new(lang.drives_section())
                    .size(13.0)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.add_space(8.0);

            let drive_cols = if avail_w >= 520.0 { 2 } else { 1 };
            let drive_w = ((avail_w - gap * (drive_cols as f32 - 1.0)) / drive_cols as f32).max(200.0);
            let drive_h = 74.0;

            for chunk in disks.chunks(drive_cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (idx, disk) in chunk.iter().enumerate() {
                        let bar_color = if idx % 2 == 0 {
                            pastel::SKY_BLUE.fill
                        } else {
                            pastel::LAVENDER.fill
                        };
                        if drive_card(ui, theme, lang, disk, bar_color, drive_w, drive_h) {
                            action = Some(HomeAction::Navigate(disk.mount_point.clone()));
                        }
                    }
                });
                ui.add_space(6.0);
            }

            ui.add_space(12.0);

            // Recently modified section
            ui.label(
                RichText::new(lang.recently_modified())
                    .size(13.0)
                    .strong()
                    .color(theme.text_primary),
            );
            ui.add_space(6.0);

            let mut recent: Vec<usize> = visible_indices.to_vec();
            recent.sort_by(|&a, &b| entries[b].modified.cmp(&entries[a].modified));
            recent.truncate(12);

            let tones = [
                pastel::TEAL,
                pastel::LAVENDER,
                pastel::SKY_BLUE,
                pastel::PEACH,
                pastel::ROSE_BROWN,
                pastel::PINK,
            ];

            for (row_i, &entry_idx) in recent.iter().enumerate() {
                let entry = &entries[entry_idx];
                let selected = selected_indices.contains(&entry_idx);
                let row_w = ui.available_width();
                let row_h = 34.0;
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());

                if selected {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), theme.bg_selected);
                } else if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(8), theme.bg_hover);
                }

                let icon_rect = egui::Rect::from_center_size(
                    pos2(rect.left() + 20.0, rect.center().y),
                    Vec2::splat(17.0),
                );
                if entry.is_dir {
                    draw_pastel_folder(ui.painter(), icon_rect, tones[row_i % tones.len()]);
                } else {
                    draw_file_kind_icon(ui.painter(), icon_rect, entry.kind, theme, 1.4);
                }

                let name_galley = ui.painter().layout(
                    entry.name.clone(),
                    egui::FontId::proportional(13.0),
                    theme.text_primary,
                    (row_w - 230.0).max(80.0),
                );
                ui.painter().galley(
                    pos2(rect.left() + 40.0, rect.center().y - name_galley.size().y * 0.5),
                    name_galley,
                    theme.text_primary,
                );

                let date_galley = ui.painter().layout_no_wrap(
                    entry.modified_label.clone(),
                    egui::FontId::proportional(12.0),
                    theme.text_secondary,
                );
                ui.painter().galley(
                    pos2(
                        rect.right() - 185.0,
                        rect.center().y - date_galley.size().y * 0.5,
                    ),
                    date_galley,
                    theme.text_secondary,
                );

                let size_galley = ui.painter().layout_no_wrap(
                    entry.size_label.clone(),
                    egui::FontId::proportional(12.0),
                    theme.text_secondary,
                );
                ui.painter().galley(
                    pos2(
                        rect.right() - size_galley.size().x - 14.0,
                        rect.center().y - size_galley.size().y * 0.5,
                    ),
                    size_galley,
                    theme.text_secondary,
                );

                if resp.clicked() {
                    action = Some(HomeAction::SelectEntry(entry_idx));
                }
                if resp.double_clicked() {
                    action = Some(HomeAction::OpenEntry(entry.path.clone(), entry.is_dir));
                }
            }
        });

    action
}

fn quick_card(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    title: &str,
    subtitle: &str,
    tone: PastelTone,
    w: f32,
    h: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let fill = if resp.hovered() {
        theme.bg_hover
    } else {
        theme.bg_surface
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );

    let icon_rect = egui::Rect::from_min_size(pos2(rect.left() + 14.0, rect.top() + 14.0), Vec2::splat(22.0));
    draw_pastel_folder(ui.painter(), icon_rect, tone);

    let title_galley = ui.painter().layout(
        title.to_owned(),
        egui::FontId::proportional(13.0),
        theme.text_primary,
        w - 24.0,
    );
    ui.painter().galley(
        pos2(rect.left() + 14.0, rect.top() + 43.0),
        title_galley,
        theme.text_primary,
    );

    let sub_galley = ui.painter().layout(
        subtitle.to_owned(),
        egui::FontId::proportional(11.5),
        theme.text_secondary,
        w - 24.0,
    );
    ui.painter().galley(
        pos2(rect.left() + 14.0, rect.top() + 61.0),
        sub_galley,
        theme.text_secondary,
    );

    resp.clicked()
}

fn drive_card(
    ui: &mut egui::Ui,
    theme: &AppTheme,
    lang: Lang,
    disk: &DiskInfo,
    bar_color: egui::Color32,
    w: f32,
    h: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let fill = if resp.hovered() {
        theme.bg_hover
    } else {
        theme.bg_surface
    };
    ui.painter().rect_filled(rect, CornerRadius::same(10), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );

    let icon_rect =
        egui::Rect::from_min_size(pos2(rect.left() + 14.0, rect.top() + 13.0), Vec2::splat(16.0));
    draw_sidebar_icon(ui.painter(), icon_rect, SidebarIcon::Drive, theme);

    let name_galley = ui.painter().layout(
        disk.name.clone(),
        egui::FontId::proportional(13.0),
        theme.text_primary,
        w - 48.0,
    );
    ui.painter().galley(
        pos2(rect.left() + 36.0, rect.top() + 12.0),
        name_galley,
        theme.text_primary,
    );

    let bar_rect = egui::Rect::from_min_size(
        pos2(rect.left() + 14.0, rect.top() + 38.0),
        Vec2::new(w - 28.0, 6.0),
    );
    ui.painter()
        .rect_filled(bar_rect, CornerRadius::same(3), theme.border);
    let fill_w = (bar_rect.width() * disk.used_ratio()).max(4.0);
    let fill_rect = egui::Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
    ui.painter()
        .rect_filled(fill_rect, CornerRadius::same(3), bar_color);

    let summary = lang.drive_free_summary(
        &format_size_gb(disk.used_bytes(), lang),
        &format_size_gb(disk.total_bytes, lang),
        &format_size_gb(disk.available_bytes, lang),
    );
    let sum_galley = ui.painter().layout(
        summary,
        egui::FontId::proportional(11.5),
        theme.text_secondary,
        w - 28.0,
    );
    ui.painter().galley(
        pos2(rect.left() + 14.0, rect.top() + 50.0),
        sum_galley,
        theme.text_secondary,
    );

    resp.clicked()
}
